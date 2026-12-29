//! The style of an element from the declarations that matched it and the style around: css-cascade-5 §4 Value Processing from the
//! cascaded values to the computed ones.
//!
//! Residual. Not covered: a rest within one element's style, whose steps are as many as its declarations and the units that are
//! put into them. The next diff builds: a machine that holds the element's cascade. Absence shows as: a step that takes far longer than
//! its work where a rule sets ten thousand custom properties.

use crate::block::Of;
use crate::cascade::{self, Cascade, Declared, Origin, Winner, is_logical, logical};
use crate::compute::{Computing, Context, Environment, FACE, Face, NORMAL_LINE, Shares, color_of};
use crate::containers::Size;
use crate::custom::Customs;
use crate::declaration::{DeclarationReader, Initials, Set};
use crate::forms::formed;
use crate::grammar::Grammar;
use crate::interpolate::{self, Way};
use crate::keywords::kw;
use crate::letter;
use crate::numeric::Unit;
use crate::parser::Text as Read;
use crate::properties::{LONGHANDS, Property, longhand};
use crate::registered::Registered;
use crate::style::{COUNT, Computed, Facts, Row, Rows, Style, is_inherited, places};
use crate::token::Source;
use crate::tokenizer::Tokens;
use crate::unit::Unit as CodeUnit;
use crate::value::{Item, Value, Values};
use crate::variables::{Cut, Known, Own, Put, Putting, Sources, Variables, whole};
use crate::zoom::Copy;
use renderer_base::hash::Seeded;
use renderer_base::{Text, Work};
use renderer_content::store::{Name, Store};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};
use std::task::Poll;
use url::Base;

/// The places of the longhands that others ask for.
struct Ids {
    color: u16,
    color_scheme: u16,
    direction: u16,
    writing_mode: u16,
    font_family: u16,
    font_size: u16,
    font_weight: u16,
    line_height: u16,
    math_depth: u16,
    math_style: u16,
    face: [u16; 5],
    zoom: u16,
    /// Of each whether it is of the background or of the borders.
    look: Vec<bool>,
    boxes: Boxes,
}

/// Those that `Making::adjust` asks for.
struct Boxes {
    display: u16,
    position: u16,
    float: u16,
    overlay: u16,
    /// `-webkit-box-orient` and `-webkit-line-clamp`.
    old_direction: u16,
    line_clamp: u16,
    overflow: [u16; 2],
    /// The style and the width of each side.
    borders: [(u16, u16); 4],
    /// What a check box has none of.
    marks: Vec<u16>,
    appearance: u16,
    content: u16,
    justify_items: u16,
    text_align: u16,
    lines: u16,
    in_effect: u16,
}

fn ids() -> &'static Ids {
    static IDS: OnceLock<Ids> = OnceLock::new();
    IDS.get_or_init(|| Ids {
        color: longhand("color"),
        color_scheme: longhand("color-scheme"),
        direction: longhand("direction"),
        writing_mode: longhand("writing-mode"),
        font_family: longhand("font-family"),
        font_size: longhand("font-size"),
        font_weight: longhand("font-weight"),
        line_height: longhand("line-height"),
        math_depth: longhand("math-depth"),
        math_style: longhand("math-style"),
        face: FACE.map(longhand),
        zoom: longhand("zoom"),
        look: {
            let is_look = |name: &str| {
                let is_border = name.starts_with("border-");
                name.starts_with("background-")
                    || is_border && !matches!(name, "border-collapse" | "border-spacing")
            };
            LONGHANDS.iter().map(|one| is_look(one.name)).collect()
        },
        boxes: Boxes {
            display: longhand("display"),
            position: longhand("position"),
            float: longhand("float"),
            overlay: longhand("overlay"),
            old_direction: longhand("-webkit-box-orient"),
            line_clamp: longhand("-webkit-line-clamp"),
            overflow: [longhand("overflow-x"), longhand("overflow-y")],
            borders: ["top", "right", "bottom", "left"].map(|side| {
                let of = |what: &str| longhand(&format!("border-{side}-{what}"));
                (of("style"), of("width"))
            }),
            marks: (0..LONGHANDS.len() as u16)
                .filter(|at| {
                    let name = LONGHANDS[usize::from(*at)].name;
                    name.starts_with("border-")
                        && !name.contains("radius")
                        && !is_logical(*at)
                        && !matches!(name, "border-collapse" | "border-spacing" | "border-shape")
                        || name.starts_with("padding-") && !is_logical(*at)
                })
                .collect(),
            appearance: longhand("appearance"),
            content: longhand("content"),
            justify_items: longhand("justify-items"),
            text_align: longhand("text-align"),
            lines: longhand("text-decoration-line"),
            in_effect: longhand("-webkit-text-decorations-in-effect"),
        },
    })
}

/// Whether no other computed value of an element goes by that of the longhand, nor what else its style says of it.
pub(crate) fn is_apart(at: u16) -> bool {
    static ALL: OnceLock<HashSet<u16>> = OnceLock::new();
    const NAMES: [&str; 28] = [
        "opacity",
        "transform",
        "translate",
        "rotate",
        "scale",
        "filter",
        "backdrop-filter",
        "clip-path",
        "offset-distance",
        "background-color",
        "box-shadow",
        "fill",
        "stroke",
        "stroke-dashoffset",
        "top",
        "right",
        "bottom",
        "left",
        "width",
        "height",
        "min-width",
        "min-height",
        "max-width",
        "max-height",
        "margin-top",
        "margin-right",
        "margin-bottom",
        "margin-left",
    ];
    let all = ALL.get_or_init(|| NAMES.into_iter().map(longhand).collect());
    all.contains(&at)
}

/// The custom properties that are registered.
pub type Registry = HashMap<Name, Registered, Seeded>;

/// A text read as a property's value, and none where it is no such.
type Parsed = Option<Arc<(Values, Vec<Set>)>>;

/// What of an element its style is made by, beside its declarations.
pub struct On<'a> {
    /// The style of the element around, none for a root.
    pub around: Option<&'a Style>,
    /// That of the root, if it is another.
    pub root: Option<&'a Style>,
    /// The text of an attribute of it.
    pub attribute: &'a dyn Fn(Name) -> Option<Text>,
    /// Its place among its siblings from 1, and how many they are.
    pub place: &'a dyn Fn() -> (u32, u32),
    /// The sizes of the containers around it.
    pub containers: &'a dyn Fn() -> Size,
    pub kind: Kind,
    /// What transitions declare are the values that the element had, which stay as they are.
    pub is_past: bool,
    /// `Style::is_styled` where something moves over the style that says it: Chrome 159 draws a control by what the page set, and not by what moves.
    pub is_styled: Option<bool>,
}

/// An element that is there: its style, that of the root of its tree and the sizes of the containers around it.
pub(crate) struct Near<'a> {
    pub style: &'a Style,
    pub root: Option<Arc<Style>>,
    pub sizes: Size,
}

/// What an element is, where that changes a value whatever is declared.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub enum Kind {
    #[default]
    Plain,
    /// An `svg` in a page, a box that lines of the text around do not go through.
    Svg,
    /// A check box or a radio button, which has no border and no padding of its own while it looks as the system's.
    Mark,
    /// Another control of a form, which is no part of a table and lays out what is in it by itself, whatever `display` says.
    Control,
    /// One with a label that an attribute says: while it looks as the system's, `line-height` does nothing for it, as in Chrome 159.
    Labeled,
    /// A drop-down box, for which it does nothing unless `appearance` is `none`.
    Menu,
    /// The same of a `button`, whose own box may be left out.
    Button,
    /// A `legend`, which is a block wherever it is, as in Chrome 159.
    Legend,
    /// A `table`, whose text does not go where the blocks around it are sent, as in Chrome 159.
    Table,
    /// What shows something else than what is in it, or ends a line.
    Replaced,
    /// `::before` or `::after`, for which `content: normal` is `none` (css-content-3 §2).
    Generated,
    /// `::backdrop`, which is in the top layer.
    Backdrop,
    /// An element in a drawing, which is laid out in the drawing's own pixels.
    Drawn,
    /// `::first-letter`, which not all properties apply to: see `letter`.
    Letter,
}

/// A value that a longhand has, and where it stands.
#[derive(Clone)]
enum Given {
    Declared(Winner),
    /// Behind it the number of the `Declared` whose text it was.
    Parsed(Arc<(Values, Vec<Set>)>, Value, u32),
}

/// The styles that there are, and what is kept to make others.
pub struct Styles {
    environment: Environment,
    registered: Arc<Registry>,
    rows: Rows,
    initial: Arc<Style>,
    cascade: Cascade,
    cuts: HashMap<Text, Option<Arc<Cut>>, Seeded>,
    parsed: HashMap<(u16, Text), Parsed, Seeded>,
}

impl Styles {
    pub fn new(store: &Store, environment: Environment, registered: Arc<Registry>) -> Styles {
        let mut rows = Rows::default();
        let initial = initial(store, &environment, &mut rows);
        Styles {
            environment,
            registered,
            rows,
            initial: Arc::new(initial),
            cascade: Cascade::default(),
            cuts: HashMap::default(),
            parsed: HashMap::default(),
        }
    }

    pub fn environment(&self) -> &Environment {
        &self.environment
    }

    /// css-conditional-5 §6.1: a length in pixels as the element's own style has it.
    pub(crate) fn length(&self, near: &Near<'_>, value: f64, unit: Unit) -> Option<f64> {
        let root = near.root.as_deref().unwrap_or(near.style);
        let context = Context {
            size: pixels(near.style, ids().font_size),
            line: line(near.style),
            root_size: pixels(root, ids().font_size),
            root_line: line(root),
            font: &|| self.environment.fonts.shares(face(near.style)),
            root_font: &|| self.environment.fonts.shares(face(root)),
            containers: &|| near.sizes,
            vertical: word_of(near.style.get(ids().writing_mode)) != "horizontal-tb",
            ..Context::outside(&self.environment)
        };
        context.length(value, unit)
    }

    /// The custom properties that a text names.
    pub(crate) fn names(&mut self, store: &Store, text: &Text) -> Vec<Name> {
        let cut = self.cut(store, text);
        cut.map_or(Vec::new(), |cut| cut.names().collect())
    }

    /// Whether it is a custom property that has any value, so that no two have a way.
    pub(crate) fn is_any(&self, of: Of) -> bool {
        match of {
            Of::Property(_) => false,
            Of::Custom(name) => {
                let of = self.registered.get(&name);
                of.is_none_or(|of| of.syntax.is_any())
            }
        }
    }

    /// The computed value of a longhand or of a custom property, if it has one.
    pub(crate) fn value(&self, style: &Style, of: Of) -> Option<Computed> {
        match of {
            Of::Property(property) => Some(style.get(property.0).clone()),
            Of::Custom(name) => {
                let text = self.variable(&style.variables, &style.alone, name)?;
                Some(of_text((*text).clone()))
            }
        }
    }

    /// The same for a custom property, or none where it has no way between them.
    pub(crate) fn mixed(
        &self,
        store: &Store,
        name: Name,
        ends: [&Computed; 2],
        way: Way,
        current: &Computed,
    ) -> Option<Computed> {
        let of = self.registered.get(&name)?;
        let mixed = of.syntax.between(store, ends.map(text_of), way, current);
        mixed.map(of_text)
    }

    /// Two computed values of a longhand or a custom property put together, or the one that is meant where they cannot be.
    pub(crate) fn between(
        &self,
        store: &Store,
        of: Of,
        [from, to]: [&Computed; 2],
        way: Way,
        current: &Computed,
    ) -> Computed {
        match (of, way) {
            (Of::Property(property), Way::Share(share)) => {
                interpolate::animated(property.0, from, to, share, current)
            }
            (Of::Property(property), way) => {
                let accumulates = matches!(way, Way::Accumulate);
                interpolate::combined(property.0, from, to, accumulates, current)
            }
            (Of::Custom(name), way) => {
                match (self.mixed(store, name, [from, to], way, current), way) {
                    (Some(mixed), _) => mixed,
                    (None, Way::Share(share)) if share < 0.5 => from.clone(),
                    _ => to.clone(),
                }
            }
        }
    }

    /// §6.2 Style Container Features: whether the custom property of the element has this value, or any but its initial one.
    pub(crate) fn has_custom(
        &self,
        store: &Store,
        near: &Near<'_>,
        name: Name,
        value: Option<&Text>,
    ) -> bool {
        let own = self.variable(&near.style.variables, &near.style.alone, name);
        let of = self.registered.get(&name);
        let Some(value) = value else {
            return own.is_some() && own != of.and_then(|of| of.initial.clone());
        };
        let context = Context {
            size: pixels(near.style, ids().font_size),
            line: line(near.style),
            font: &|| self.environment.fonts.shares(face(near.style)),
            dark: near.style.is_dark,
            ..Context::outside(&self.environment)
        };
        let value = match of {
            Some(of) => of.syntax.computed(store, &context, value),
            None => Some(value.clone()),
        };
        own.as_deref() == value.as_ref()
    }

    /// The style of an element with these declarations over all that made it, each of a longhand that `is_apart`.
    pub(crate) fn over(
        &mut self,
        store: &Store,
        on: &On<'_>,
        style: &Style,
        all: &[Declared<'_>],
    ) -> Style {
        let mut cascade = std::mem::take(&mut self.cascade);
        cascade.run(all);
        let own = (&*style.variables, &*style.alone);
        let given = self.given(store, on, (all, &cascade), &cascade.set, own);
        let initial = self.initial.clone();
        let around = (on.around.unwrap_or(&initial), (&*initial, on.root));
        let mut making = Making::new(&self.environment, all, around.0, around.1, on);
        making.rows = std::array::from_fn(|row| Err(&style.rows[row]));
        making.has_font = true;
        making.context = Context {
            size: pixels(style, ids().font_size),
            line: line(style),
            dark: style.is_dark,
            zoom: style.zoom,
            vertical: word_of(style.get(ids().writing_mode)) != "horizontal-tb",
            ..making.context
        };
        let mut new = style.clone();
        for (longhand, one) in &given {
            debug_assert!(is_apart(*longhand), "another value may go by this one");
            making.set(*longhand, one);
        }
        for (row, made) in making.rows.into_iter().enumerate() {
            if let Ok(made) = made {
                new.rows[row] = self.rows.put(row, made);
            }
        }
        self.cascade = cascade;
        new
    }

    pub fn initial(&self) -> &Arc<Style> {
        &self.initial
    }

    /// The style of an element that has these declarations.
    pub fn make(&mut self, store: &Store, on: &On<'_>, all: &[Declared<'_>]) -> Style {
        let mut cascade = std::mem::take(&mut self.cascade);
        cascade.run(all);
        let style = self.computed(store, on, all, &mut cascade);
        self.cascade = cascade;
        style
    }

    fn computed(
        &mut self,
        store: &Store,
        on: &On<'_>,
        all: &[Declared<'_>],
        cascade: &mut Cascade,
    ) -> Style {
        let (around, root) = (on.around, on.root);
        let initial = self.initial.clone();
        let parent = around.unwrap_or(&initial);
        let ids = ids();
        let mut fonts = Fonts {
            size: pixels(parent, ids.font_size),
            line: line(parent),
            face: face(parent),
            is_dark: parent.is_dark,
            is_known: [false; 2],
            in_cycle: HashSet::default(),
        };
        // Longhands that are in a cycle with what they name.
        let mut invalid: Vec<u16> = Vec::new();
        let takes = Cell::new(false);
        let (variables, alone) = loop {
            let (variables, alone, waits) =
                self.variables(store, on, (parent, &takes), (all, cascade), &fonts);
            if waits.is_empty() {
                break (variables, alone);
            }
            // css-properties-values-api-1 §2.4: the font size is first, unless what it names waits for it, and then the line height.
            let is_line = fonts.is_known[0];
            let mut own = FIRST.map(|of| of(ids)).to_vec();
            own.push(ids.font_size);
            if is_line {
                own.push(ids.line_height);
            }
            let last = *own.last().expect("it has some");
            let mut given = self.given(store, on, (all, cascade), &own, (&variables, &alone));
            let mut open = self.named(store, all, cascade.winner(last));
            while let Some(name) = open.pop() {
                if !waits.contains(&name) || !fonts.in_cycle.insert(name) {
                    continue;
                }
                invalid.push(last);
                let own = cascade.custom.iter().find(|(own, _)| *own == name);
                open.extend(self.named(store, all, own.map(|(_, winner)| *winner)));
            }
            given.retain(|(own, _)| !invalid.contains(own));
            let mut making = Making::new(&self.environment, all, parent, (&initial, root), on);
            making.fonts(&mut given, on.kind);
            (fonts.size, fonts.line) = (making.context.size, making.context.line);
            fonts.face = making.face();
            fonts.is_dark = making.context.dark;
            fonts.is_known = [true, is_line];
        };
        let mut given = self.given(
            store,
            on,
            (all, cascade),
            &cascade.set,
            (&variables, &alone),
        );
        let applies = |own: u16| on.kind != Kind::Letter || letter::applies(own);
        given.retain(|(own, _)| !invalid.contains(own) && applies(*own));
        let mut making = Making::new(&self.environment, all, parent, (&initial, root), on);
        making.fonts(&mut given, on.kind);
        making.has_font = true;
        if root.is_none() {
            (making.context.root_size, making.context.root_line) =
                (making.context.size, making.context.line);
        }
        let mut style = Style {
            rows: std::array::from_fn(|row| parent.rows[row].clone()),
            variables,
            alone,
            size_keyword: making.size_keyword,
            is_sized: making.is_sized,
            blockifies: false,
            was_inline: false,
            is_clamped: false,
            is_styled: false,
            takes: false,
            is_dark: making.context.dark,
            zoom: making.context.zoom,
            scale: self.environment.scale,
            own: None,
            copy: Copy::default(),
            facts: Facts::default(),
        };
        // Of a flow-relative longhand and its physical one the stronger stays.
        if given.iter().any(|(longhand, _)| is_logical(*longhand)) {
            let flow = {
                let (mode, direction) = (making.get(ids.writing_mode), making.get(ids.direction));
                flow(mode, direction)
            };
            let strength = |at: u16| cascade.winner(at).map(|winner| winner.strength);
            for (logical, physical) in logical(flow) {
                let Some(at) = given.iter().position(|(own, _)| own == logical) else {
                    continue;
                };
                match given.iter().position(|(own, _)| own == physical) {
                    Some(other) if strength(*physical) < strength(*logical) => {
                        debug_assert_ne!(at, other);
                        given.swap_remove(at);
                    }
                    Some(other) => {
                        given[other].1 = given[at].1.clone();
                        given.swap_remove(at);
                    }
                    None => given[at].0 = *physical,
                }
            }
            making.context.vertical = flow.vertical;
        }
        let sets = |(longhand, one): &(u16, Given)| {
            let of = match one {
                Given::Declared(winner) => winner.of,
                Given::Parsed(_, _, of) => *of,
            };
            all[of as usize].origin == Origin::Author && ids.look[usize::from(*longhand)]
        };
        style.is_styled = on.is_styled.unwrap_or_else(|| given.iter().any(sets));
        style.takes = takes.get()
            || given.iter().any(|(longhand, one)| {
                let is_told = matches!(making.items(one).1, [Item::Keyword(kw::INHERIT)]);
                is_told && !LONGHANDS[usize::from(*longhand)].inherited
            });
        for (longhand, one) in &given {
            making.set(*longhand, one);
        }
        let is_past = |at: u16| {
            let winner = cascade.winner(at);
            winner.is_some_and(|won| all[won.of as usize].origin == Origin::Transition)
        };
        let past = given.iter().map(|(longhand, _)| *longhand);
        let past = past.filter(|at| on.is_past && is_past(*at));
        let past: Vec<(u16, Computed)> = past.map(|at| (at, making.get(at).clone())).collect();
        let kind = match on.kind {
            Kind::Labeled if style.is_styled => Kind::Control,
            kind => kind,
        };
        making.adjust(around.is_none(), kind);
        for (longhand, value) in past {
            making.put(longhand, value);
        }
        style.blockifies = making.blockifies;
        style.was_inline = making.was_inline;
        style.is_clamped = making.is_clamped;
        for (row, made) in making.rows.into_iter().enumerate() {
            style.rows[row] = match made {
                Ok(made) => self.rows.put(row, made),
                Err(as_it_was) => as_it_was.clone(),
            };
        }
        style
    }

    /// What each of the longhands has once all is put in.
    fn given(
        &mut self,
        store: &Store,
        on: &On<'_>,
        (all, cascade): (&[Declared<'_>], &Cascade),
        longhands: &[u16],
        variables: (&Variables, &Variables),
    ) -> Vec<(u16, Given)> {
        let mut given: Vec<(u16, Given)> = Vec::with_capacity(longhands.len());
        for longhand in longhands {
            let mut winner = cascade.winner(*longhand);
            let one = loop {
                let Some(won) = winner else { break None };
                let of = &all[won.of as usize];
                let (property, text) = match *of.values.get(won.value) {
                    [Item::Tokens(text)] => (*longhand, text),
                    [Item::Shorthand(shorthand, text)] => (shorthand, text),
                    _ => break Some(Given::Declared(won)),
                };
                let text = &of.values.texts[text as usize];
                let given = (property, *longhand, won.of);
                let one = self.put_in(store, on, given, text, variables);
                // What it comes to may be that it is reverted.
                match &one {
                    Given::Parsed(parsed, value, _)
                        if let Some(reverted) = of.reverted(parsed.0.get(*value)) =>
                    {
                        winner =
                            cascade.below(all, Of::Property(Property(*longhand)), won, reverted);
                    }
                    _ => break Some(one),
                }
            };
            given.extend(one.map(|one| (*longhand, one)));
        }
        given
    }

    /// The custom properties that the text of a declaration names.
    fn named(&mut self, store: &Store, all: &[Declared<'_>], winner: Option<Winner>) -> Vec<Name> {
        let Some(winner) = winner else {
            return Vec::new();
        };
        let values = all[winner.of as usize].values;
        let [Item::Tokens(text) | Item::Shorthand(_, text)] = *values.get(winner.value) else {
            return Vec::new();
        };
        let cut = self.cut(store, &values.texts[text as usize]);
        cut.map_or(Vec::new(), |cut| cut.names().collect())
    }

    /// The custom properties, those that are inherited and the others: see `custom`.
    fn variables(
        &mut self,
        store: &Store,
        on: &On<'_>,
        (parent, takes): (&Style, &Cell<bool>),
        (all, cascade): (&[Declared<'_>], &Cascade),
        fonts: &Fonts,
    ) -> (Arc<Variables>, Arc<Variables>, HashSet<Name, Seeded>) {
        let around = &parent.variables;
        if cascade.custom.is_empty() {
            return (around.clone(), Arc::default(), HashSet::default());
        }
        let registered = self.registered.clone();
        let environment = self.environment.clone();
        let context = Context {
            size: fonts.size,
            line: fonts.line,
            font: &|| environment.fonts.shares(fonts.face.clone()),
            dark: fonts.is_dark,
            containers: on.containers,
            ..Context::outside(&environment)
        };
        let customs = Customs {
            store,
            all,
            cascade,
            parent,
            registered: &registered,
            attribute: on.attribute,
            context: &context,
            is_known: fonts.is_known,
            in_cycle: &fonts.in_cycle,
            takes,
        };
        let (own, waits) = customs.found(&mut |text| self.cut(store, text));
        let is_alone = |name: &Name| registered.get(name).is_some_and(|of| !of.inherits);
        let (alone, own): (Own, Own) = own.into_iter().partition(|(name, _)| is_alone(name));
        (
            Variables::with(around, own),
            Variables::with(&Arc::default(), alone),
            waits,
        )
    }

    fn variable(&self, all: &Variables, alone: &Variables, name: Name) -> Option<Arc<Text>> {
        variable(&self.registered, all, alone, name)
    }

    fn cut(&mut self, store: &Store, text: &Text) -> Option<Arc<Cut>> {
        if let Some(cut) = self.cuts.get(text) {
            return cut.clone();
        }
        let cut = Cut::of(store, text).map(Arc::new);
        self.cuts.insert(text.clone(), cut.clone());
        cut
    }

    /// What a longhand has of the text that the property was given, once all is put in: `unset` where that is nothing of the property's, which
    /// is css-variables-1 §3.1 Invalid Variables.
    fn put_in(
        &mut self,
        store: &Store,
        on: &On<'_>,
        (property, longhand, of): (u16, u16, u32),
        text: &Text,
        (variables, alone): (&Variables, &Variables),
    ) -> Given {
        let text = self.cut(store, text).and_then(|cut| {
            let from = Sources {
                variable: &|name| Known::Value(self.variable(variables, alone, name)),
                attribute: on.attribute,
            };
            match cut.step(store, &from, &mut Putting::default(), false) {
                Put::Done(text) => text,
                Put::Asks(_) => unreachable!("all are known"),
            }
        });
        let parsed = text.and_then(|text| self.parsed(store, property, text));
        let parsed = parsed.or_else(|| self.parsed(store, property, Text::from("unset")));
        let parsed = parsed.expect("each property has the CSS-wide keywords");
        let own = parsed.1.iter().find(|(own, _)| *own == longhand);
        let value = own.expect("what a property has for a longhand is said").1;
        Given::Parsed(parsed, value, of)
    }

    /// What a text is as the value of a property, if it is one.
    fn parsed(&mut self, store: &Store, property: u16, text: Text) -> Parsed {
        let key = (property, text);
        if let Some(parsed) = self.parsed.get(&key) {
            return parsed.clone();
        }
        let quirks = self.environment.quirks;
        let parsed = match &key.1 {
            Text::Latin1(units) => read(store, Property(property), &units[..], quirks),
            Text::Units(units) => read(store, Property(property), &units[..], quirks),
        };
        self.parsed.insert(key, parsed.clone());
        parsed
    }
}

/// The text of a custom property as a value, and back.
pub(crate) fn of_text(text: Text) -> Computed {
    let mut values = Values::default();
    let text = values.text(text);
    values.items = vec![Item::Tokens(text)];
    Computed::of(values)
}

fn text_of(value: &Computed) -> &Text {
    match value.items() {
        [Item::Tokens(text)] => &value.values().texts[*text as usize],
        _ => unreachable!("a custom property has a text"),
    }
}

/// The value of a custom property on an element with these, the second of them those that are not inherited.
pub fn variable(
    registered: &Registry,
    all: &Variables,
    alone: &Variables,
    name: Name,
) -> Option<Arc<Text>> {
    let of = registered.get(&name);
    let value = match of {
        Some(of) if !of.inherits => alone.get(name),
        _ => all.get(name),
    };
    value.cloned().or_else(|| of?.initial.clone())
}

fn read<U: CodeUnit>(store: &Store, property: Property, units: &[U], quirks: bool) -> Parsed {
    let mut tokens = Tokens::default();
    let mut work = Work::new(u32::MAX);
    let all = tokens.step(units, &mut work);
    assert!(all, "a text of 2^32 units");
    let text = Read {
        source: Source { units },
        tokens: &tokens.list,
    };
    let span = whole(text);
    if span.is_empty() {
        return None;
    }
    let mut values = Values::default();
    let mut reader = DeclarationReader::new(property, span);
    loop {
        let read = reader.step(text, store, quirks, &mut values, &mut Work::new(u32::MAX));
        if let Poll::Ready(sets) = read {
            return sets.map(|sets| Arc::new((values, sets)));
        }
    }
}

fn pixels(style: &Style, longhand: u16) -> f64 {
    style.get(longhand).number().map_or(0.0, |(value, _)| value)
}

fn line(style: &Style) -> f64 {
    let size = pixels(style, ids().font_size);
    match style.get(ids().line_height).number() {
        Some((value, Unit::Px)) => value,
        Some((value, _)) => value * size,
        None => size * NORMAL_LINE,
    }
}

fn word_of(value: &Computed) -> &'static str {
    match value.items() {
        [Item::Keyword(word)] => Grammar::get().keywords.name(*word),
        _ => "",
    }
}

fn flow(mode: &Computed, direction: &Computed) -> cascade::Flow {
    let mode = word_of(mode);
    cascade::Flow {
        vertical: mode != "horizontal-tb",
        leftward: matches!(mode, "vertical-rl" | "sideways-rl"),
        backward: (word_of(direction) == "rtl") != (mode == "sideways-lr"),
    }
}

/// css-fonts-4 §2.5.1 Absolute Size Keywords, from `xx-small` to `xxx-large`, as Chrome 159 has them for a `medium` of 16 and of 13
/// pixels.
pub(crate) const SIZES: [&str; 8] = [
    "xx-small",
    "x-small",
    "small",
    "medium",
    "large",
    "x-large",
    "xx-large",
    "xxx-large",
];
const SIZES_OF_16: [f64; 8] = [9.0, 10.0, 13.0, 16.0, 18.0, 24.0, 32.0, 48.0];
const SIZES_OF_13: [f64; 8] = [9.0, 10.0, 12.0, 13.0, 16.0, 20.0, 26.0, 39.0];

/// No pixels.
const ZERO: Item = Item::Numeric(Unit::Px, 0, 0);

/// css-display-3 §2.1 "inline-level".
fn is_inline(display: &str) -> bool {
    let is_word = display.starts_with("inline") || display.starts_with("ruby");
    is_word || display == "-webkit-inline-box"
}

/// css-display-3 §2.7: the block-level box that takes the place of the other one, if it does.
fn blockified_as(display: &str) -> Option<&'static str> {
    Some(match display {
        "inline" | "inline-block" => "block",
        "inline-flex" => "flex",
        "inline-grid" => "grid",
        "inline-table" => "table",
        "-webkit-inline-box" => "-webkit-box",
        "ruby" | "ruby-text" => "block",
        "table-row-group" | "table-header-group" | "table-footer-group" | "table-row"
        | "table-cell" | "table-column-group" | "table-column" | "table-caption" => "block",
        _ => return None,
    })
}

/// A style being put together: each row is that of the element around or the initial one until a value of it is set.
struct Making<'a> {
    all: &'a [Declared<'a>],
    parent: &'a Style,
    initial: &'a Style,
    environment: &'a Environment,
    rows: [Result<Row, &'a Arc<Row>>; COUNT],
    size_keyword: u8,
    is_sized: bool,
    blockifies: bool,
    was_inline: bool,
    is_clamped: bool,
    context: Context<'a>,
    /// None for that of the root itself.
    root: Option<&'a Style>,
    /// The font is the element's own.
    has_font: bool,
}

/// What makes the size of a font beside `font-size`.
const FIRST: [fn(&Ids) -> u16; 5] = [
    |ids| ids.color_scheme,
    |ids| ids.direction,
    |ids| ids.writing_mode,
    |ids| ids.font_family,
    |ids| ids.font_weight,
];

/// The values by which the first font of a style is chosen.
fn face(style: &Style) -> Face {
    ids().face.each_ref().map(|at| style.get(*at).clone())
}

/// The font that values of custom properties go by, as far as it is known.
struct Fonts {
    size: f64,
    line: f64,
    face: Face,
    /// The element has the dark colours, which is known with the size.
    is_dark: bool,
    /// The two are the element's own.
    is_known: [bool; 2],
    /// These name something that waits for what is made of them: css-variables-1 §2.3 Resolving Dependency Cycles.
    in_cycle: HashSet<Name, Seeded>,
}

impl<'a> Making<'a> {
    /// The style around, until something is set.
    fn new(
        environment: &'a Environment,
        all: &'a [Declared<'a>],
        parent: &'a Style,
        (initial, root): (&'a Style, Option<&'a Style>),
        on: &On<'a>,
    ) -> Making<'a> {
        let ids = ids();
        Making {
            all,
            parent,
            initial,
            environment,
            rows: std::array::from_fn(|row| {
                Err(match is_inherited(row) {
                    true => &parent.rows[row],
                    false => &initial.rows[row],
                })
            }),
            root,
            has_font: false,
            size_keyword: parent.size_keyword,
            is_sized: parent.is_sized,
            blockifies: false,
            was_inline: false,
            is_clamped: false,
            context: Context {
                environment,
                size: pixels(parent, ids.font_size),
                line: line(parent),
                root_size: pixels(root.unwrap_or(initial), ids.font_size),
                root_line: line(root.unwrap_or(initial)),
                font: &Shares::default,
                root_font: &Shares::default,
                dark: false,
                zoom: match on.kind {
                    Kind::Drawn => 1.0,
                    _ => parent.zoom,
                },
                place: on.place,
                containers: on.containers,
                vertical: false,
                whole: None,
            },
        }
    }
}

impl Making<'_> {
    /// Takes what is given for the font and the height of its lines, and sets it.
    fn fonts(&mut self, given: &mut Vec<(u16, Given)>, kind: Kind) {
        let ids = ids();
        let first = FIRST.map(|of| of(ids));
        let mut take = |longhand: u16| {
            let at = given.iter().position(|(own, _)| *own == longhand)?;
            Some(given.swap_remove(at).1)
        };
        let sized = first.map(|id| (id, take(id)));
        let (size, height) = (take(ids.font_size), take(ids.line_height));
        let zoom = take(ids.zoom);
        for (id, one) in sized {
            if let Some(one) = one {
                self.set(id, &one);
            }
        }
        // css-values-4 §6.1 has its lengths by the element's own font. Chrome 159 has them by the parent's, as here.
        if let Some(zoom) = zoom {
            self.set(ids.zoom, &zoom);
            let own = self.get(ids.zoom).number();
            let own = own.filter(|_| kind != Kind::Drawn);
            // In single floats as Chrome 159 has it, by which some lengths are a part of a pixel less.
            let own = own.map_or(1.0, |(own, _)| own as f32);
            self.context.zoom = f64::from(self.context.zoom as f32 * own);
        }
        self.context.dark = self.environment.schemes.is_dark(self.get(ids.color_scheme));
        if std::ptr::eq(self.parent, self.initial) {
            self.put(ids.color, self.initial_of(ids.color));
        }
        self.size(size.as_ref());
        if let Some(height) = height {
            self.line_height(&height);
        }
        self.context.line = match self.get(ids.line_height).number() {
            Some((value, Unit::Px)) => value,
            Some((value, _)) => value * self.context.size,
            None => self.context.size * NORMAL_LINE,
        };
    }

    fn face(&self) -> Face {
        ids().face.each_ref().map(|at| self.get(*at).clone())
    }

    /// The element's own font once that is set, and that of its parent before.
    fn shares(&self) -> Shares {
        let own = match self.has_font {
            true => self.face(),
            false => face(self.parent),
        };
        self.environment.fonts.shares(own)
    }

    fn root_shares(&self) -> Shares {
        let root = match self.root {
            Some(root) => face(root),
            None if self.has_font => self.face(),
            None => face(self.initial),
        };
        self.environment.fonts.shares(root)
    }

    fn get(&self, longhand: u16) -> &Computed {
        let (row, place) = places()[usize::from(longhand)];
        let place = usize::from(place);
        match &self.rows[usize::from(row)] {
            Ok(own) => &own[place],
            Err(other) => &other[place],
        }
    }

    fn put(&mut self, longhand: u16, value: Computed) {
        if *self.get(longhand) == value {
            return;
        }
        let (row, place) = places()[usize::from(longhand)];
        let row = &mut self.rows[usize::from(row)];
        if let Err(other) = row {
            *row = Ok(Row::clone(other));
        }
        if let Ok(own) = row {
            own.set(usize::from(place), value);
        }
    }

    /// The values that the items are of, and the items.
    fn items<'b>(&'b self, given: &'b Given) -> (&'b Values, &'b [Item]) {
        match given {
            Given::Declared(winner) => {
                let values = self.all[winner.of as usize].values;
                (values, values.get(winner.value))
            }
            Given::Parsed(parsed, value, _) => (&parsed.0, parsed.0.get(*value)),
        }
    }

    /// css-cascade-5 §7.3: the value that a CSS-wide keyword stands for. `inherit` is the initial value of css-content-3 §1 `content`, as measured
    /// in Chrome 159.
    fn defaulted(&self, longhand: u16, items: &[Item]) -> Option<Computed> {
        let word = match items {
            [Item::Keyword(word)] if *word < kw::DEFAULT => *word,
            _ => return None,
        };
        let inherits = LONGHANDS[usize::from(longhand)].inherited;
        let from = match word {
            kw::INHERIT if longhand != ids().boxes.content => self.parent,
            kw::INHERIT | kw::INITIAL => return Some(self.initial_of(longhand)),
            _ if inherits => self.parent,
            _ => return Some(self.initial_of(longhand)),
        };
        Some(from.get(longhand).clone())
    }

    /// The computed value of the initial one, which is `CanvasText` for `color`.
    fn initial_of(&self, longhand: u16) -> Computed {
        let word = Grammar::get().keywords.find("canvastext");
        let text = word.and_then(|word| color_of(word, self.context.dark));
        match text.filter(|_| longhand == ids().color) {
            Some(text) => {
                let items = vec![Item::Color(text)];
                Computed::of(Values {
                    items,
                    ..Values::default()
                })
            }
            None => self.initial.get(longhand).clone(),
        }
    }

    fn set(&mut self, longhand: u16, given: &Given) {
        let (from, items) = self.items(given);
        let value = match self.defaulted(longhand, items) {
            Some(value) => value,
            None => {
                let of = match given {
                    Given::Declared(winner) => winner.of,
                    Given::Parsed(_, _, of) => *of,
                };
                self.compute(longhand, from, items, self.all[of as usize].base)
            }
        };
        self.put(longhand, value);
    }

    fn compute(
        &self,
        longhand: u16,
        from: &Values,
        items: &[Item],
        base: Option<&Base>,
    ) -> Computed {
        let context = Context {
            font: &|| self.shares(),
            root_font: &|| self.root_shares(),
            ..self.context
        };
        let mut computing = Computing {
            context: &context,
            from,
            to: Values::default(),
            // css-color-4 §9.2: in `color` it is the colour around.
            current: (longhand == ids().color).then(|| self.parent.get(longhand)),
            is_invalid: false,
            base,
        };
        let items = computing.items(longhand, items);
        if computing.is_invalid {
            return self.initial_of(longhand);
        }
        let mut values = computing.to;
        values.items = items;
        let ids = ids();
        if longhand == ids.math_depth
            && let Some(depth) = self.depth(&values)
        {
            values.items = vec![depth];
        }
        if longhand == ids.font_weight
            && let [Item::Keyword(word)] = values.items[..]
        {
            let around = self
                .parent
                .get(longhand)
                .number()
                .map_or(400.0, |(value, _)| value);
            // css-fonts-4 §2.2.1 Relative Weights.
            let weight = match Grammar::get().keywords.name(word) {
                "normal" => 400.0,
                "bold" => 700.0,
                "bolder" if around < 350.0 => 400.0,
                "bolder" if around < 550.0 => 700.0,
                "bolder" => around.max(900.0),
                _ if around < 100.0 => around,
                _ if around < 550.0 => 100.0,
                _ if around < 750.0 => 400.0,
                _ => 700.0,
            };
            values.items = vec![values.numeric(weight, Unit::Number)];
        }
        Computed::of(formed(
            LONGHANDS[usize::from(longhand)].name,
            values,
            (self.context.size, self.context.zoom),
        ))
    }

    /// mathml-core §4.4: a depth that is one by that of the element around.
    fn depth(&self, values: &Values) -> Option<Item> {
        let around = self.parent.get(ids().math_depth).number();
        let around = around.map_or(0.0, |(depth, _)| depth);
        let more = match values.items[..] {
            [Item::Keyword(word)] if Grammar::get().keywords.name(word) == "auto-add" => {
                let compact = word_of(self.parent.get(ids().math_style)) == "compact";
                f64::from(u8::from(compact))
            }
            [Item::Function(..), item] => values.number(item)?.0,
            _ => return None,
        };
        Some(Item::Numeric(Unit::Integer, 0, (around + more) as i32))
    }

    /// Whether the family is `monospace` alone, for which browsers have a smaller size.
    fn is_fixed(value: &Computed) -> bool {
        word_of(value) == "monospace"
    }

    fn word(&self, longhand: u16) -> &'static str {
        word_of(self.get(longhand))
    }

    fn put_word(&mut self, longhand: u16, word: &str) {
        let word = Grammar::get().keywords.find(word);
        let word = word.expect("it is in a syntax");
        self.put(longhand, Computed::One(Item::Keyword(word)));
    }

    /// What a computed value is by others of the element, once all have theirs.
    fn adjust(&mut self, is_root: bool, kind: Kind) {
        let ids = &ids().boxes;
        // css-position-4 §3.1: what is in the top layer is out of the flow, and has a box.
        if kind == Kind::Backdrop || self.word(ids.overlay) == "auto" {
            if matches!(self.word(ids.position), "static" | "relative") {
                self.put_word(ids.position, "absolute");
            }
            if self.word(ids.display) == "contents" {
                self.put_word(ids.display, "block");
            }
        }
        // css-display-3 Appendix B: Effects of display: contents on Unusual Elements, and what Chrome 159 makes of a control.
        let is_control = matches!(
            kind,
            Kind::Mark | Kind::Control | Kind::Labeled | Kind::Menu | Kind::Button
        );
        match self.word(ids.display) {
            "contents"
                if !matches!(
                    kind,
                    Kind::Plain | Kind::Generated | Kind::Button | Kind::Legend | Kind::Table
                ) =>
            {
                self.put_word(ids.display, "none");
            }
            "inline" | "inline-table" if is_control => self.put_word(ids.display, "inline-block"),
            "table" | "list-item" if is_control => self.put_word(ids.display, "block"),
            word if is_control && word.starts_with("table-") => {
                self.put_word(ids.display, "inline-block");
            }
            _ => {}
        }
        if kind == Kind::Table && self.word(ids.text_align).starts_with("-webkit-") {
            self.put_word(ids.text_align, "start");
        }
        // css-display-3 §2.7 Automatic Box Type Transformations, and css-position-3 §2.
        let away = matches!(self.word(ids.position), "absolute" | "fixed");
        if away {
            self.put_word(ids.float, "none");
        }
        let is_block = is_root || kind == Kind::Legend;
        let blockified =
            is_block || away || self.parent.blockifies || self.word(ids.float) != "none";
        // css-display-3 §2.8 The Root Element's Principal Box: the root has one.
        if is_root && self.word(ids.display) == "contents" {
            self.put_word(ids.display, "block");
        }
        let display = self.word(ids.display);
        if blockified && let Some(block) = blockified_as(display) {
            self.was_inline = is_inline(display);
            self.put_word(ids.display, block);
        }
        // css-overflow-4 §5.4: as in Chrome 159 a box of the old kind that goes down and has its lines counted is a block.
        let is_old = matches!(self.word(ids.display), "-webkit-box" | "-webkit-inline-box");
        if is_old
            && matches!(self.word(ids.old_direction), "vertical" | "block-axis")
            && self.word(ids.line_clamp) != "none"
        {
            let is_line = self.word(ids.display) == "-webkit-inline-box";
            let block = if is_line { "inline-block" } else { "flow-root" };
            self.put_word(ids.display, block);
            self.is_clamped = true;
        }
        // Chrome 159 leaves what is in one of the old kind as it is.
        self.blockifies = match display {
            // It lays out what is in it by itself.
            _ if is_control && kind != Kind::Button => false,
            "flex" | "inline-flex" | "grid" | "inline-grid" => true,
            "contents" => self.parent.blockifies,
            _ => false,
        };
        // css-overflow-3 §3.1: one that does not scroll does so where the other one does. As in Chrome 159 `clip` stays.
        let [x, y] = ids.overflow;
        let [across, down] = [x, y].map(|at| self.word(at));
        for (at, own, other) in [(x, across, down), (y, down, across)] {
            if own == "visible" && !matches!(other, "visible" | "clip") {
                self.put_word(at, "auto");
            }
        }
        // css-backgrounds-3 §3.3: no line has no width.
        for (style, width) in ids.borders {
            if matches!(self.word(style), "none" | "hidden") {
                self.put(width, Computed::One(ZERO));
            }
        }
        if kind == Kind::Generated && self.word(ids.content) == "normal" {
            self.put_word(ids.content, "none");
        }
        let has_look = self.word(ids.appearance) != "none";
        if has_look && matches!(kind, Kind::Labeled | Kind::Menu) {
            let line = self::ids().line_height;
            self.put(line, self.initial.get(line).clone());
        }
        if kind == Kind::Mark && has_look {
            for longhand in &ids.marks {
                self.put(*longhand, self.initial.get(*longhand).clone());
            }
            for (_, width) in ids.borders {
                self.put(width, Computed::One(ZERO));
            }
        }
        // css-align-3 §7.1: `legacy` alone is what the element around says with it.
        if self.word(ids.justify_items) == "legacy" {
            let around = self.parent.get(ids.justify_items).clone();
            let legacy = Grammar::get().keywords.find("legacy").map(Item::Keyword);
            if around.items().len() > 1 && around.items().iter().any(|item| Some(*item) == legacy) {
                self.put(ids.justify_items, around);
            } else {
                self.put_word(ids.justify_items, "normal");
            }
        }
        self.decorations(kind == Kind::Svg || blockified && !self.parent.blockifies);
        if self.word(ids.text_align) == "-internal-center" {
            let around = self.parent.get(ids.text_align).clone();
            match word_of(&around) {
                "start" => self.put_word(ids.text_align, "center"),
                _ => self.put(ids.text_align, around),
            }
        }
        if self.word(ids.text_align) == "match-parent" {
            let word = self.parent.get(ids.text_align).clone();
            let rtl = word_of(self.parent.get(self::ids().direction)) == "rtl";
            match (word_of(&word), rtl) {
                ("start", false) | ("end", true) => self.put_word(ids.text_align, "left"),
                ("start", true) | ("end", false) => self.put_word(ids.text_align, "right"),
                _ => self.put(ids.text_align, word),
            }
        }
    }

    /// css-text-decor-4 §2: the lines that are drawn on the element's text, its own behind those from around, which none of a box of
    /// its own has.
    fn decorations(&mut self, apart: bool) {
        let ids = &ids().boxes;
        let own = self.get(ids.lines).clone();
        let display = self.word(ids.display);
        let apart = apart
            || matches!(
                display,
                "inline-block"
                    | "inline-table"
                    | "inline-flex"
                    | "inline-grid"
                    | "-webkit-inline-box"
            );
        let mut all = Vec::new();
        if !apart {
            all.extend(self.parent.get(ids.in_effect).items());
        }
        all.extend(own.items());
        let words = [
            "underline",
            "overline",
            "line-through",
            "blink",
            "spelling-error",
            "grammar-error",
        ];
        let words = words.map(|word| Grammar::get().keywords.find(word).map(Item::Keyword));
        let has = words
            .into_iter()
            .flatten()
            .filter(|word| all.contains(word));
        let mut values = Values {
            items: has.collect(),
            ..Values::default()
        };
        if values.items.is_empty() {
            values.items.push(Item::Keyword(kw::NONE));
        }
        self.put(ids.in_effect, Computed::of(values));
    }

    /// css-fonts-4 §2.5, with the smaller size that Chrome 159 gives `monospace` alone unless a length says what the size is.
    fn size(&mut self, given: Option<&Given>) {
        let ids = ids();
        let around = pixels(self.parent, ids.font_size);
        let as_around = (around, self.parent.size_keyword, self.parent.is_sized);
        let (mut size, keyword, is_sized) = match given.map(|given| self.items(given)) {
            None | Some((_, [Item::Keyword(kw::INHERIT | kw::UNSET)])) => as_around,
            Some((_, [Item::Keyword(word)])) => {
                let word = Grammar::get().keywords.name(*word);
                let word = if word == "initial" { "medium" } else { word };
                let plain = word.trim_start_matches("-webkit-");
                match SIZES.iter().position(|size| plain == *size) {
                    Some(at) => (SIZES_OF_16[at], at as u8 + 1, false),
                    None if word == "larger" => (around * 1.2, 0, self.parent.is_sized),
                    None if word == "smaller" => (around / 1.2, 0, self.parent.is_sized),
                    None => as_around,
                }
            }
            Some((from, items)) => {
                let context = Context {
                    whole: Some(around),
                    size: around,
                    line: line(self.parent),
                    font: &|| self.environment.fonts.shares(face(self.parent)),
                    root_font: &|| self.root_shares(),
                    ..self.context
                };
                let mut computing = Computing {
                    context: &context,
                    from,
                    to: Values::default(),
                    current: None,
                    is_invalid: false,
                    base: None,
                };
                let relative = matches!(
                    items,
                    [Item::Numeric(
                        Unit::Em | Unit::Ex | Unit::Ch | Unit::Percent,
                        ..
                    )]
                );
                let items = computing.items(ids.font_size, items);
                let size = items.first().and_then(|item| computing.to.number(*item));
                let size = size.map_or(around, |(value, _)| value.max(0.0));
                (size, 0, self.parent.is_sized || !relative)
            }
        };
        let fixed = Making::is_fixed(self.get(ids.font_family));
        let was = Making::is_fixed(self.parent.get(ids.font_family));
        let [medium, small] = self.environment.sizes;
        if keyword > 0 {
            let at = usize::from(keyword) - 1;
            size = if fixed {
                SIZES_OF_13[at]
            } else {
                SIZES_OF_16[at]
            };
        } else if fixed != was && !is_sized {
            size *= if fixed {
                small / medium
            } else {
                medium / small
            };
        }
        (self.size_keyword, self.is_sized) = (keyword, is_sized);
        self.context.size = size;
        let mut values = Values::default();
        values.items = vec![values.numeric(size, Unit::Px)];
        self.put(ids.font_size, Computed::of(values));
    }

    fn line_height(&mut self, given: &Given) {
        let ids = ids();
        let (from, items) = self.items(given);
        let value = self.defaulted(ids.line_height, items).unwrap_or_else(|| {
            let context = Context {
                whole: Some(self.context.size),
                line: line(self.parent),
                font: &|| self.environment.fonts.shares(self.face()),
                root_font: &|| self.root_shares(),
                ..self.context
            };
            let mut computing = Computing {
                context: &context,
                from,
                to: Values::default(),
                current: None,
                is_invalid: false,
                base: None,
            };
            let items = computing.items(ids.line_height, items);
            let mut values = computing.to;
            values.items = items;
            Computed::of(values)
        });
        self.put(ids.line_height, value);
    }
}

/// The computed values of the initial ones.
fn initial(store: &Store, environment: &Environment, rows: &mut Rows) -> Style {
    let initials = Initials::get(store);
    let context = Context::outside(environment);
    let mut all: [Vec<Computed>; COUNT] = std::array::from_fn(|_| Vec::new());
    for (at, one) in LONGHANDS.iter().enumerate() {
        let mut computing = Computing {
            context: &context,
            from: &initials.values,
            to: Values::default(),
            current: None,
            is_invalid: false,
            base: None,
        };
        let mut items = computing.items(at as u16, initials.items(at as u16));
        let mut values = computing.to;
        match one.name {
            "font-size" => items = vec![values.numeric(context.size, Unit::Px)],
            "font-weight" => items = vec![values.numeric(400.0, Unit::Number)],
            _ => {}
        }
        values.items = items;
        // The initial value of this one has a name that no other has.
        let values = match one.name {
            "app-region" => values,
            name => formed(name, values, (context.size, context.zoom)),
        };
        all[usize::from(places()[at].0)].push(Computed::of(values));
    }
    let mut row = 0;
    Style {
        rows: all.map(|values| {
            row += 1;
            rows.put(row - 1, values.into())
        }),
        variables: Arc::default(),
        alone: Arc::default(),
        size_keyword: 4,
        is_sized: false,
        blockifies: false,
        was_inline: false,
        is_clamped: false,
        is_styled: false,
        takes: false,
        is_dark: false,
        zoom: environment.zoom,
        scale: environment.scale,
        own: None,
        copy: Copy::default(),
        facts: Facts::default(),
    }
}
