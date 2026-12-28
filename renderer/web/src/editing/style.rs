//! How a text looks by the commands: Blink's EditingStyle, and ApplyStyleCommand for what a text has by the elements around it. An element or a
//! declaration that says otherwise goes, what is beside the text keeps its look by one of its own, and then the text has an element of the
//! old kind or, with `styleWithCSS`, a `span`.
//!
//! Residual. Not covered: `direction` and `unicode-bidi`. The next diff builds: SplitAncestorsWithUnicodeBidi, for the commands that set the way
//! of a text. Absence shows as: those commands not being there.

use crate::editing::commands::Command;
use crate::editing::draft::{Draft, Id, Meet, Show, Spot, is_space};
use crate::editing::edits::Kind;
use renderer_base::Text;
use renderer_css::block::{self, Of};
use renderer_css::color;
use renderer_css::value_text;

/// A property that a command sets for a text.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Prop {
    Weight,
    Slant,
    /// The lines through and below it, with a space between.
    Lines,
    /// Whether it stands higher or lower.
    Script,
    Color,
    Ground,
    Family,
    Size,
}

pub const PROPS: [(Prop, &str); 8] = [
    (Prop::Weight, "font-weight"),
    (Prop::Slant, "font-style"),
    (Prop::Lines, "text-decoration-line"),
    (Prop::Script, "vertical-align"),
    (Prop::Color, "color"),
    (Prop::Ground, "background-color"),
    (Prop::Family, "font-family"),
    (Prop::Size, "font-size"),
];

/// What goes with a text that is moved, in the order that it is written in: Blink's kStaticEditingProperties without what `white-space` is.
pub const TEXT_PROPS: [&str; 21] = [
    "background-color",
    "color",
    "font-family",
    "font-size",
    "font-style",
    "font-variant-ligatures",
    "font-variant-caps",
    "font-weight",
    "letter-spacing",
    "orphans",
    "text-align",
    "text-decoration-line",
    "text-indent",
    "text-transform",
    "widows",
    "word-spacing",
    "-webkit-text-fill-color",
    "-webkit-text-stroke-color",
    "-webkit-text-stroke-width",
    "caret-color",
    "vertical-align",
];

/// What a `size` from 1 on stands for, by its word and in pixels.
const SIZES: [(&str, f64); 7] = [
    ("x-small", 10.0),
    ("small", 13.0),
    ("medium", 16.0),
    ("large", 18.0),
    ("x-large", 24.0),
    ("xx-large", 32.0),
    ("xxx-large", 48.0),
];

/// What a text looks like by some properties.
pub type Styles = Vec<(Prop, String)>;

/// The elements that Chrome keeps the kind of in what is typed in their place, with what of a text is by them.
const KINDS: [(&str, Prop, &str); 9] = [
    ("strong", Prop::Weight, "bold"),
    ("b", Prop::Weight, "bold"),
    ("em", Prop::Slant, "italic"),
    ("i", Prop::Slant, "italic"),
    ("u", Prop::Lines, "underline"),
    ("s", Prop::Lines, "line-through"),
    ("strike", Prop::Lines, "line-through"),
    ("sub", Prop::Script, "sub"),
    ("sup", Prop::Script, "super"),
];

/// For each of those values the place in the list of the element that a text has it from.
pub type Kinds = Vec<usize>;

impl Prop {
    pub fn name(self) -> &'static str {
        PROPS[self as usize].1
    }

    /// Whether two values look alike.
    fn is_same(self, one: &str, other: &str) -> bool {
        match self {
            Prop::Weight => is_bold(one) == is_bold(other),
            Prop::Slant => is_slanted(one) == is_slanted(other),
            Prop::Lines => {
                lines(one).all(|line| lines(other).any(|of| of == line))
                    && lines(other).all(|line| lines(one).any(|of| of == line))
            }
            Prop::Color | Prop::Ground => match (channels(one), channels(other)) {
                (Some(one), Some(other)) => one == other,
                _ => one == other,
            },
            Prop::Size => match (pixels(one), pixels(other)) {
                (Some(one), Some(other)) => (one - other).abs() < 0.01,
                _ => one == other,
            },
            Prop::Family => {
                let bare = |text: &str| text.replace(['"', '\''], "").to_lowercase();
                bare(one) == bare(other)
            }
            Prop::Script => one == other,
        }
    }
}

fn is_bold(value: &str) -> bool {
    matches!(value, "bold" | "bolder") || value.parse().is_ok_and(|weight: f64| weight >= 600.0)
}

fn is_slanted(value: &str) -> bool {
    value.starts_with("italic") || value.starts_with("oblique")
}

pub fn lines(value: &str) -> impl Iterator<Item = &str> {
    value
        .split(' ')
        .filter(|line| !matches!(*line, "none" | ""))
}

/// The channels of a colour as the CSSOM writes it.
pub fn channels(value: &str) -> Option<[u8; 4]> {
    if value == "transparent" {
        return Some([0; 4]);
    }
    let inside = value.strip_suffix(')').and_then(|value| {
        value
            .strip_prefix("rgb(")
            .or_else(|| value.strip_prefix("rgba("))
    });
    let Some(inside) = inside else {
        return color::known(value);
    };
    let all: Vec<f64> = inside
        .split([',', ' ', '/'])
        .filter_map(|part| part.parse().ok())
        .collect();
    let alpha = all.get(3).map_or(255.0, |alpha| alpha * 255.0);
    let [r, g, b] = all.get(..3)?.try_into().ok()?;
    Some([r, g, b, alpha].map(|channel: f64| channel.round() as u8))
}

fn pixels(value: &str) -> Option<f64> {
    let named = SIZES.iter().find(|size| size.0 == value).map(|size| size.1);
    named.or_else(|| value.strip_suffix("px")?.parse().ok())
}

/// HTMLFontElement::CssValueFromFontSizeNumber: the word for a `size`, which may be a step from 3.
pub fn size_of(text: &str) -> Option<&'static str> {
    let text = text.trim();
    let by: i32 = text.trim_start_matches('+').parse().ok()?;
    let size = match text.starts_with(['+', '-']) {
        true => 3 + by,
        false => by,
    };
    Some(SIZES[size.clamp(1, 7) as usize - 1].0)
}

pub fn value_of(styles: &Styles, prop: Prop) -> Option<&str> {
    let found = styles.iter().find(|of| of.0 == prop);
    found.map(|of| &of.1[..])
}

/// What the first styles say, and the others over them.
pub fn merged(mut styles: Styles, others: Styles) -> Styles {
    for (prop, value) in others {
        styles.retain(|of| of.0 != prop);
        styles.push((prop, value));
    }
    styles
}

/// The text of declarations.
fn declared(styles: &Styles) -> String {
    let each = styles
        .iter()
        .map(|(prop, value)| format!("{}: {value};", prop.name()));
    each.collect::<Vec<_>>().join(" ")
}

impl Draft<'_> {
    /// What an element says by its name and by the attributes of a `font`.
    fn implied(&self, id: Id) -> Styles {
        const NAMES: [(&[&str], Prop, &str); 6] = [
            (&["b", "strong"], Prop::Weight, "bold"),
            (&["i", "em"], Prop::Slant, "italic"),
            (&["u"], Prop::Lines, "underline"),
            (&["s", "strike"], Prop::Lines, "line-through"),
            (&["sub"], Prop::Script, "sub"),
            (&["sup"], Prop::Script, "super"),
        ];
        let named = NAMES.iter().filter(|of| self.is(id, of.0));
        let mut all: Styles = named.map(|of| (of.1, of.2.to_owned())).collect();
        if self.is(id, &["font"]) {
            let said = |name| self.attribute(id, name);
            all.extend(said("color").map(|color| (Prop::Color, color)));
            all.extend(said("face").map(|face| (Prop::Family, face)));
            let size = said("size").and_then(|size| size_of(&size));
            all.extend(size.map(|size| (Prop::Size, size.to_owned())));
        }
        all
    }

    fn block_of(&self, id: Id) -> block::Block {
        let said = self.attribute(id, "style").unwrap_or_default();
        block::read(self.states.store, &Text::from(&said[..]), false)
    }

    /// What its own `style` says of how its spaces are kept.
    pub(super) fn says_spaces(&self, id: Id) -> Option<String> {
        let said = self.attribute(id, "style")?;
        if !said.to_ascii_lowercase().contains("white-space") {
            return None;
        }
        let name: Vec<u16> = "white-space-collapse".encode_utf16().collect();
        let of = Of::named(self.states.store, &name)?;
        let text = self.block_of(id).text(self.states.store, of);
        (!text.is_empty()).then(|| String::from_utf16_lossy(&text))
    }

    /// What its own `style` says of these properties.
    fn declares(&self, id: Id) -> Styles {
        if self
            .attribute(id, "style")
            .is_none_or(|said| said.is_empty())
        {
            return Vec::new();
        }
        let block = self.block_of(id);
        let store = self.states.store;
        let text = |name: &str| {
            let of = Of::named(store, &name.encode_utf16().collect::<Vec<_>>())?;
            let text = String::from_utf16_lossy(&block.text(store, of));
            (!text.is_empty()).then_some(text)
        };
        let all = PROPS.iter();
        all.filter_map(|(prop, name)| Some((*prop, text(name)?)))
            .collect()
    }

    /// What an element says by its `style`, or else by its name, of the look of the texts in it.
    pub fn says_of_text(&self, id: Id) -> Vec<(&'static str, String)> {
        let own = self.declares(id).into_iter();
        let own = own.filter(|of| of.0 != Prop::Script).collect();
        let said = merged(self.implied(id), own).into_iter();
        let mut all: Vec<_> = said.map(|(prop, value)| (prop.name(), value)).collect();
        if self
            .attribute(id, "style")
            .is_some_and(|says| !says.is_empty())
        {
            let (block, store) = (self.block_of(id), self.states.store);
            let text = |name: &'static str| {
                let of = Of::named(store, &name.encode_utf16().collect::<Vec<_>>())?;
                let text = String::from_utf16_lossy(&block.text(store, of));
                (!text.is_empty()).then_some((name, text))
            };
            let others = TEXT_PROPS
                .into_iter()
                .filter(|name| all.iter().all(|of| of.0 != *name));
            let others: Vec<_> = others.filter_map(text).collect();
            all.extend(others);
            // What was not in the page yet has no style that says how its spaces are kept.
            let spaces = Of::named(store, &"white-space".encode_utf16().collect::<Vec<_>>());
            let spaces = spaces.map(|of| String::from_utf16_lossy(&block.text(store, of)));
            let spaces = spaces.filter(|text| !text.is_empty() && self.origin(id).is_none());
            all.extend(spaces.map(|text| ("white-space", text)));
        }
        all
    }

    /// Whether a text that goes from one block to another has a value there only by saying so.
    pub fn is_new_to(&self, name: &str, value: &str, [from, to]: [Id; 2]) -> bool {
        if let Some((prop, _)) = PROPS.iter().find(|of| of.1 == name) {
            return !prop.is_same(value, &self.effective(to, *prop));
        }
        if name == "white-space" {
            let to = [
                self.computed_as(to, "white-space-collapse"),
                self.computed_as(to, "text-wrap-mode"),
            ];
            let is_plain = to.iter().flatten().eq(["collapse", "wrap"]);
            return !(is_plain && value == "normal");
        }
        self.computed_as(from, name) != self.computed_as(to, name)
    }

    /// Whether an element that came in has a value of a property without saying so, from what is around it.
    fn is_had(&self, id: Id, name: &str, value: &str) -> bool {
        // What the text of a copy says for Chrome's own `text-decoration`.
        if name.starts_with("text-decoration-") && value == "initial" {
            return true;
        }
        let is_of_text =
            TEXT_PROPS.contains(&name) || matches!(name, "text-wrap-mode" | "white-space-collapse");
        if !is_of_text || name == Prop::Script.name() || self.is_said_by_name(id, name) {
            return false;
        }
        let parent = self.parent(id).expect("it is below the host");
        if let Some((prop, _)) = PROPS.iter().find(|of| of.1 == name) {
            return prop.is_same(value, &self.effective(parent, *prop));
        }
        let mut at = Some(parent);
        while let Some(around) = at {
            if self.origin(around).is_some() {
                return self
                    .computed_as(around, name)
                    .is_some_and(|own| own == value);
            }
            let of = Of::named(self.states.store, &name.encode_utf16().collect::<Vec<_>>());
            let own = self
                .block_of(around)
                .text(self.states.store, of.expect("it was read"));
            if !own.is_empty() {
                return String::from_utf16_lossy(&own) == value;
            }
            at = self.parent(around);
        }
        false
    }

    /// Whether the browser's own sheet says something of a property for an element of this name.
    fn is_said_by_name(&self, id: Id, name: &str) -> bool {
        const FONT: &[&str] = &[
            "font-family",
            "font-size",
            "white-space-collapse",
            "text-wrap-mode",
        ];
        const NAMES: [(&[&str], &[&str]); 12] = [
            (&["b", "strong"], &["font-weight"]),
            (&["th"], &["font-weight", "text-align"]),
            (
                &["h1", "h2", "h3", "h4", "h5", "h6"],
                &["font-weight", "font-size"],
            ),
            (
                &["i", "em", "cite", "dfn", "var", "address"],
                &["font-style"],
            ),
            (
                &["code", "kbd", "samp", "tt", "pre", "listing", "xmp"],
                FONT,
            ),
            (&["small", "big", "sub", "sup"], &["font-size"]),
            (&["mark"], &["color", "background-color"]),
            (&["center", "caption"], &["text-align"]),
            (&["a"], &["color", "text-decoration-line"]),
            (
                &["u", "ins", "s", "strike", "del"],
                &["text-decoration-line"],
            ),
            (
                &["table"],
                &[
                    "font-weight",
                    "font-size",
                    "font-style",
                    "font-variant-ligatures",
                    "font-variant-caps",
                    "color",
                    "text-align",
                ],
            ),
            (&["button", "input", "select", "textarea"], &TEXT_PROPS),
        ];
        let mut all = NAMES.iter().filter(|of| self.is(id, of.0));
        all.any(|of| of.1.contains(&name))
    }

    fn computed_as(&self, id: Id, name: &str) -> Option<String> {
        let style = self.computed(Id::Own(self.origin(id)?))?;
        let value = style.named(name);
        let text = value_text::write(self.states.store, value.values(), value.items());
        Some(String::from_utf16_lossy(&text))
    }

    /// The property goes from the `style` of an element.
    fn undeclares(&mut self, id: Id, props: &[Prop]) {
        let mut block = self.block_of(id);
        let store = self.states.store;
        for prop in props {
            let name = match prop {
                Prop::Lines => "text-decoration",
                prop => prop.name(),
            };
            if let Some(of) = Of::named(store, &name.encode_utf16().collect::<Vec<_>>()) {
                block.remove(of);
            }
        }
        let text = String::from_utf16_lossy(&block.css_text(store));
        self.says(id, "style", Some(text));
    }

    /// Its `style` is written as the CSSOM writes one, as that of what goes through markup is.
    pub fn rewrites(&mut self, id: Id) {
        if self
            .attribute(id, "style")
            .is_some_and(|said| !said.is_empty())
        {
            let text = String::from_utf16_lossy(&self.block_of(id).css_text(self.states.store));
            self.says(id, "style", Some(text));
        }
    }

    /// The declarations of an element behind those that a text in it had from around it, of which its own win, and it has a ground of its own.
    pub fn over(&self, style: &str, own: &str) -> String {
        let store = self.states.store;
        let read = |text: &str| block::read(store, &Text::from(text), false);
        let (mut around, own) = (read(style), read(own));
        if let Some(ground) = Of::named(
            store,
            &"background-color".encode_utf16().collect::<Vec<_>>(),
        ) {
            around.remove(ground);
        }
        for of in &own.declarations {
            around.remove(of.of);
        }
        let texts = [around, own].map(|block| String::from_utf16_lossy(&block.css_text(store)));
        texts.join(" ").trim().to_owned()
    }

    fn adds(&mut self, id: Id, styles: &Styles) {
        let old = self.attribute(id, "style").filter(|old| !old.is_empty());
        let new = declared(styles);
        let new = match old {
            Some(_) => {
                let old = String::from_utf16_lossy(&self.block_of(id).css_text(self.states.store));
                format!("{old} {new}")
            }
            None => new,
        };
        self.says(id, "style", Some(new));
    }

    fn computed_text(&self, id: Id, prop: Prop) -> Option<String> {
        let style = self.computed(Id::Own(self.origin(id)?))?;
        let value = style.named(prop.name());
        let text = value_text::write(self.states.store, value.values(), value.items());
        Some(String::from_utf16_lossy(&text))
    }

    /// What a text has of a property where it stands: by the elements around it as they are now, and by the sheets as they were.
    pub fn effective(&self, id: Id, prop: Prop) -> String {
        let mut at = Some(id);
        if !self.is_element(id) {
            at = self.parent(id);
        }
        let mut found: Vec<String> = Vec::new();
        while let Some(id) = at {
            let said = self.declares(id);
            let own = value_of(&said, prop).map(str::to_owned);
            let implied = self.implied(id);
            let own = own.or_else(|| value_of(&implied, prop).map(str::to_owned));
            let is_edge = id == self.host;
            let is_told = self.is_restyled(id) || own.is_some();
            let of_sheets = || {
                let own = self.computed_text(id, prop)?;
                let around = self.states.parent(self.origin(id)?).map(Id::Own);
                let around = around.and_then(|around| self.computed_text(around, prop));
                (is_edge || around.is_none_or(|around| around != own)).then_some(own)
            };
            let own = match is_told {
                true if is_edge => own.or_else(of_sheets),
                true => own,
                false => of_sheets(),
            };
            match prop {
                Prop::Lines => {
                    let new = own
                        .as_deref()
                        .map_or(Vec::new(), |own| lines(own).collect());
                    for line in new {
                        if !found.iter().any(|of| of == line) {
                            found.push(line.to_owned());
                        }
                    }
                }
                // Not inherited: what holds the text says it.
                Prop::Script => return own.unwrap_or_else(|| "baseline".to_owned()),
                Prop::Ground => {
                    if let Some(own) = own.filter(|own| channels(own).is_none_or(|of| of[3] > 0)) {
                        return own;
                    }
                }
                _ => {
                    if let Some(own) = own {
                        return own;
                    }
                }
            }
            if is_edge {
                break;
            }
            at = self.parent(id);
        }
        match prop {
            Prop::Lines if found.is_empty() => "none".to_owned(),
            Prop::Lines => found.join(" "),
            Prop::Ground => "rgba(0, 0, 0, 0)".to_owned(),
            _ => String::new(),
        }
    }

    /// Whether it has no attribute but perhaps an empty `style`.
    fn is_unstyled(&self, id: Id) -> bool {
        self.attribute_names(id).iter().all(|name| {
            name == "style"
                && self
                    .attribute(id, "style")
                    .is_none_or(|said| said.is_empty())
        })
    }

    fn are_alike(&self, a: Id, b: Id) -> bool {
        self.is_same_kind(a, b) && !self.is_block(a)
    }

    /// AreIdenticalElements: one name and the same attributes.
    pub fn is_same_kind(&self, a: Id, b: Id) -> bool {
        let is_one = self.is_element(a) && self.is_element(b) && self.name(a) == self.name(b);
        let all = |id: Id| {
            let mut names = self.attribute_names(id);
            names.sort();
            names
        };
        let names = all(a);
        is_one
            && names == all(b)
            && names
                .iter()
                .all(|name| self.attribute(a, name) == self.attribute(b, name))
    }

    /// MergeIdenticalElements: what is in the first goes before what is in the second, and the first goes.
    fn joins(&mut self, first: Id, second: Id, places: &mut [&mut Spot]) {
        let before = self.first(second);
        for place in places.iter_mut() {
            if let Spot::Gap(parent, next) = place
                && *parent == first
            {
                **place = Spot::Gap(second, next.or(before));
            }
        }
        for kid in self.kids(first) {
            self.remove(kid, &mut []);
            self.insert(kid, Spot::Gap(second, before));
        }
        self.remove(first, places);
    }
}

/// How much of what an element says goes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Removes {
    /// What says something else.
    Others,
    /// Whatever says anything of it.
    All,
}

impl Command<'_> {
    /// Whether an element says of one of the properties what the styles do not: ShouldRemoveInlineStyleFromElement.
    fn is_against(&self, styles: &Styles, id: Id) -> bool {
        let draft = &self.draft;
        let is_other = |(prop, value): &(Prop, String)| {
            value_of(styles, *prop).is_some_and(|new| !has(*prop, new, value))
        };
        self.goes_whole(id)
            || draft.implied(id).iter().any(is_other)
            || draft
                .declares(id)
                .iter()
                .any(|(prop, _)| value_of(styles, *prop).is_some())
    }

    /// IsStyledInlineElementToRemove.
    fn goes_whole(&self, id: Id) -> bool {
        id != self.draft.host && self.draft.is(id, self.removes)
    }

    /// RemoveInlineStyleFromElement. What it said of the properties.
    fn undresses(
        &mut self,
        styles: &Styles,
        id: Id,
        how: Removes,
        places: &mut [&mut Spot],
    ) -> Styles {
        let mut taken = Styles::new();
        if self.goes_whole(id)
            && self
                .draft
                .parent(id)
                .is_some_and(|id| self.draft.is_edited(id))
        {
            taken = merged(self.draft.implied(id), self.draft.declares(id));
            self.draft.unwrap(id, places);
            return taken;
        }
        let is_free = self
            .draft
            .parent(id)
            .is_some_and(|id| self.draft.is_edited(id));
        if id == self.draft.host || !is_free {
            return taken;
        }
        let goes = |(prop, value): &(Prop, String)| {
            value_of(styles, *prop)
                .is_some_and(|new| how == Removes::All || !has(*prop, new, value))
        };
        let implied = self.draft.implied(id);
        let gone: Styles = implied.into_iter().filter(goes).collect();
        if !gone.is_empty() {
            taken.extend(gone.iter().cloned());
            if !self.draft.is(id, &["font"]) {
                match self.draft.is_unstyled(id) {
                    true => self.draft.unwrap(id, places),
                    false => {
                        self.as_span(id, places);
                    }
                }
                return taken;
            }
            for (prop, _) in &gone {
                let name = match prop {
                    Prop::Color => "color",
                    Prop::Family => "face",
                    _ => "size",
                };
                self.draft.says(id, name, None);
            }
            if self.draft.is_unstyled(id) {
                self.draft.unwrap(id, places);
                return taken;
            }
        }
        let said = self.draft.declares(id);
        let said: Styles = said
            .into_iter()
            .filter(|(prop, _)| value_of(styles, *prop).is_some())
            .collect();
        if !said.is_empty() {
            let props: Vec<Prop> = said.iter().map(|of| of.0).collect();
            self.draft.undeclares(id, &props);
            taken = merged(taken, said);
            if self.draft.is(id, &["span"]) && self.draft.is_unstyled(id) {
                self.draft.unwrap(id, places);
            }
        }
        taken
    }

    /// PushDownInlineStyleAroundNode: what is around a node says no more what is against the styles, and what is beside it says that itself.
    fn pushes_down(&mut self, styles: &Styles, target: Id, places: &mut [&mut Spot]) {
        let path = self.draft.path(target);
        let mut highest = None;
        for id in path {
            if self.draft.is_element(id) && self.is_against(styles, id) {
                highest = Some(id);
            }
            if self.draft.is_cell(id) {
                break;
            }
        }
        let mut at = highest;
        let mut around: Vec<Id> = Vec::new();
        while let Some(id) = at.filter(|id| *id != target) {
            let kids = self.draft.kids(id);
            let is_whole = self.goes_whole(id);
            if is_whole {
                around.push(id);
            }
            let filtered = match self.draft.is_block(id) {
                true => without_ground(styles),
                false => styles.clone(),
            };
            let taken = self.undresses(&filtered, id, Removes::Others, places);
            at = None;
            for kid in kids {
                let holds = self.draft.is_in(target, kid);
                if !holds {
                    for of in &around {
                        let copy = self.draft.copy(*of);
                        self.draft.says(copy, "style", None);
                        self.wraps([kid, kid], copy, places);
                    }
                }
                if kid != target && !is_whole {
                    self.dresses(kid, &taken);
                }
                if self.draft.is_in(target, kid) {
                    at = Some(kid);
                }
            }
        }
    }

    /// ApplyInlineStyleToPushDown.
    fn dresses(&mut self, id: Id, styles: &Styles) {
        if styles.is_empty() || !self.draft.is_text(id) && self.draft.show(id) == Show::Nothing {
            return;
        }
        let own = self.draft.declares(id);
        let new = merged(styles.clone(), own);
        if self.draft.is_element(id) && (self.draft.first(id).is_some() || self.draft.is_block(id))
        {
            let props: Vec<Prop> = new.iter().map(|of| of.0).collect();
            if self.draft.attribute(id, "style").is_some() {
                self.draft.undeclares(id, &props);
            }
            return self.draft.adds(id, &new);
        }
        let is_blank = self.draft.is_text(id)
            && self.draft.spaces(id).0
            && self.draft.text(id).iter().all(|unit| is_space(*unit));
        if !is_blank {
            let new = self.lacks(&new, id);
            self.surrounds([id, id], (&new, &[]), &mut []);
        }
    }

    /// StyleChange: what of the styles a node does not have yet.
    fn lacks(&self, styles: &Styles, id: Id) -> Styles {
        let mut lacking = Styles::new();
        for (prop, value) in styles {
            let now = self.draft.effective(id, *prop);
            if *prop == Prop::Lines {
                let new: Vec<&str> = lines(value)
                    .filter(|line| !lines(&now).any(|of| of == *line))
                    .collect();
                if !new.is_empty() {
                    lacking.push((*prop, new.join(" ")));
                }
            } else if !prop.is_same(value, &now) {
                lacking.push((*prop, value.clone()));
            }
        }
        lacking
    }

    /// ApplyInlineStyleChange.
    fn surrounds(
        &mut self,
        [first, last]: [Id; 2],
        (styles, kinds): (&Styles, &[usize]),
        places: &mut [&mut Spot],
    ) {
        if styles.is_empty() && self.link.is_none() {
            return;
        }
        let [mut from, mut to] = [first, last];
        let (mut font, mut holder) = (None, None);
        while from == to && self.draft.is_element(from) {
            if self.draft.is(from, &["font"]) {
                font = Some(from);
            }
            let is_span = self.draft.is(from, &["span"]);
            let has_span = holder.is_some_and(|holder| self.draft.is(holder, &["span"]));
            let kids = [self.draft.first(from), self.draft.last(from)];
            if is_span || !has_span && kids[0].is_some() {
                holder = Some(from);
            }
            let [Some(first), Some(last)] = kids else {
                break;
            };
            (from, to) = (first, last);
        }
        let by_css = self.by_css;
        let mut css = Styles::new();
        let mut fonts: Vec<(&str, String)> = Vec::new();
        let mut names: Vec<&'static str> = Vec::new();
        for (prop, value) in styles {
            match prop {
                Prop::Script if kinds.iter().any(|of| KINDS[*of].2 == value) => {
                    names.push(if value == "sub" { "sub" } else { "sup" });
                }
                _ if by_css => css.push((*prop, value.clone())),
                Prop::Weight if is_bold(value) => names.push("b"),
                Prop::Slant if is_slanted(value) => names.push("i"),
                Prop::Lines => {
                    let each = lines(value).map(|line| match line {
                        "underline" => "u",
                        _ => "strike",
                    });
                    names.extend(each);
                }
                Prop::Script if value == "sub" => names.push("sub"),
                Prop::Script if value == "super" => names.push("sup"),
                Prop::Color => match channels(value) {
                    Some([r, g, b, 255]) => {
                        fonts.push(("color", format!("#{r:02x}{g:02x}{b:02x}")))
                    }
                    _ => css.push((*prop, value.clone())),
                },
                Prop::Family => fonts.push(("face", value.clone())),
                Prop::Size => match SIZES.iter().position(|size| size.0 == value) {
                    Some(at) => fonts.push(("size", (at + 1).to_string())),
                    None => css.push((*prop, value.clone())),
                },
                _ => css.push((*prop, value.clone())),
            }
        }
        if !fonts.is_empty() {
            let of = match font {
                Some(font) => font,
                None => self.draft.element("font"),
            };
            for (name, value) in fonts {
                self.draft.says(of, name, Some(value));
            }
            if font.is_none() {
                self.wraps([from, to], of, places);
            }
        }
        if !css.is_empty() {
            match holder {
                Some(holder) => self.draft.adds(holder, &css),
                None => {
                    let span = self.draft.element("span");
                    self.draft.says(span, "style", Some(declared(&css)));
                    self.wraps([from, to], span, places);
                }
            }
        }
        names.sort_by_key(|name| {
            ["b", "i", "u", "strike", "sub", "sup"]
                .iter()
                .position(|of| of == name)
        });
        for name in names {
            let of = KINDS.iter().find(|of| of.0 == name).expect("it is one");
            let own = kinds.iter().map(|of| KINDS[*of]);
            let own = own.into_iter().find(|own| own.2 == of.2);
            let new = self.draft.element(own.map_or(name, |own| own.0));
            self.wraps([from, to], new, places);
        }
        if let Some(address) = self.link.clone() {
            let new = self.draft.element("a");
            self.draft.says(new, "href", Some(address));
            self.wraps([from, to], new, places);
        }
    }

    /// SurroundNodeRangeWithElement: with an equal one beside it, it is one.
    pub fn wraps(&mut self, [from, to]: [Id; 2], new: Id, places: &mut [&mut Spot]) {
        // What stood at either end of the range is in it.
        let (first, last) = (self.draft.before(from), self.draft.behind(to));
        for place in places.iter_mut() {
            if **place == first {
                **place = Spot::Gap(new, Some(from));
            } else if **place == last {
                **place = Spot::Gap(new, None);
            }
        }
        self.draft.insert(new, self.draft.before(from));
        let mut at = Some(from);
        while let Some(id) = at {
            at = self.draft.next(id).filter(|_| id != to);
            self.draft.remove(id, &mut []);
            self.draft.insert(id, Spot::Gap(new, None));
        }
        let mut new = new;
        if let Some(next) = self.draft.next(new)
            && self.draft.are_alike(new, next)
            && self.draft.is_edited(next)
        {
            self.draft.joins(new, next, places);
            new = next;
        }
        if let Some(previous) = self.draft.previous(new)
            && self.draft.are_alike(previous, new)
            && self.draft.is_edited(previous)
        {
            self.draft.joins(previous, new, places);
        }
    }

    /// The node that a place is at, for a walk that begins there, and the one before which a walk ends that goes up to it.
    fn anchors(&self, [start, end]: [Spot; 2]) -> [Option<Id>; 2] {
        let from = match start {
            Spot::Text(id, unit) if unit >= self.draft.length(id) && unit > 0 => {
                self.draft_after(id, true)
            }
            Spot::Text(id, _) => Some(id),
            Spot::Gap(id, None) => self.draft_after(id, false),
            Spot::Gap(_, next) => next,
        };
        let past = match end {
            Spot::Text(id, unit) if unit >= self.draft.length(id) => self.draft_after(id, false),
            Spot::Text(id, _) => Some(id),
            Spot::Gap(id, None) => self.draft_after(id, false),
            Spot::Gap(_, next) => next,
        };
        [from, past]
    }

    /// The next node in the order of the tree, in this one or behind it.
    pub fn draft_after(&self, id: Id, goes_in: bool) -> Option<Id> {
        let inside = self.draft.first(id).filter(|_| goes_in);
        inside.or_else(|| self.after(id))
    }

    /// Splits the text at an end of the range, and with it the element around it that says otherwise.
    fn cuts(&mut self, at: Spot, styles: &Styles) -> Option<(Id, Id, u32)> {
        let Spot::Text(id, unit) = at else {
            return None;
        };
        let draft = &self.draft;
        let is_inside = (0..unit).any(|at| draft.is_seen(id, at))
            && (unit..draft.length(id)).any(|at| draft.is_seen(id, at));
        if !is_inside {
            return None;
        }
        let parent = draft.parent(id).expect("a text is in something");
        let is_against =
            parent != draft.host && !draft.is_block(parent) && self.is_against(styles, parent);
        let head = self.draft.split_text(id, unit, &mut []);
        if is_against {
            self.draft.split_element(parent, Some(id));
        }
        Some((head, id, unit))
    }

    /// ApplyStyleCommand::ApplyInlineStyle over a range of the draft. Where that is then.
    pub fn styles(&mut self, styles: &Styles, range: [Spot; 2]) -> [Spot; 2] {
        let [mut start, mut end] = self.unstyled(styles, range);
        self.styles_nodes(styles, &mut start, &mut end);
        [start, end]
    }

    /// The first half of it: nothing says anything else there.
    fn unstyled(&mut self, styles: &Styles, [start, end]: [Spot; 2]) -> [Spot; 2] {
        let mut start = self.draft.downstream(start);
        let mut end = self.draft.upstream(end);
        if let (Spot::Text(_, 0), Some((Meet::Atom(id, false), _))) =
            (end, self.draft.goes_back(end))
        {
            end = self.draft.behind(id);
        }
        let cut_start = self.cuts(start, styles);
        if let Some((_, tail, unit)) = cut_start {
            start = Spot::Text(tail, 0);
            if let Spot::Text(id, at) = end
                && id == tail
            {
                end = Spot::Text(id, at - unit);
            }
        }
        let cut_end = self.cuts(end, styles);
        if let Some((head, tail, unit)) = cut_end {
            if let Spot::Text(id, at) = start
                && id == tail
            {
                start = Spot::Text(head, at);
            }
            end = Spot::Text(head, unit);
        }
        self.unstyles(styles, &mut start, &mut end);
        if cut_start.is_some() {
            self.joins_before(&mut start, &mut end);
        }
        if cut_end.is_some() {
            self.joins_behind(&mut start, &mut end);
        }
        [start, end]
    }

    /// RemoveInlineStyle.
    fn unstyles(&mut self, styles: &Styles, start: &mut Spot, end: &mut Spot) {
        let from = match self.draft.downstream(*start) {
            Spot::Text(id, unit) if unit == self.draft.length(id) => {
                self.next(*start).map(|at| self.draft.downstream(at))
            }
            at => Some(at),
        };
        let to = match self.draft.upstream(*end) {
            at @ Spot::Text(_, 0) => self.previous(at).map(|at| self.draft.upstream(at)),
            at => Some(at),
        };
        let node = |of: &Self, at: Spot| match at {
            Spot::Text(id, _) => id,
            Spot::Gap(id, None) => id,
            Spot::Gap(_, Some(next)) => {
                let _ = of;
                next
            }
        };
        if let Some(from) = from {
            let id = node(self, from);
            self.pushes_down(styles, id, &mut [start, end]);
        }
        if let Some(to) = to {
            let to = match to {
                Spot::Gap(id, next) => {
                    let before = match next {
                        Some(next) => self.draft.previous(next),
                        None => self.draft.last(id),
                    };
                    before.unwrap_or(id)
                }
                Spot::Text(id, _) => id,
            };
            if self.draft.is_there(to) {
                self.pushes_down(styles, to, &mut [start, end]);
            }
        }
        let mut first = self.draft.upstream(*start);
        // From the outermost element that begins there.
        while let Spot::Gap(id, next) = first
            && next == self.draft.first(id)
            && id != self.draft.host
        {
            first = self.draft.before(id);
        }
        let [mut at, past] = self.anchors([first, *end]);
        if let Spot::Text(id, unit) = first
            && unit > 0
            && unit < self.draft.length(id)
        {
            at = Some(id);
        }
        while let Some(id) = at {
            if Some(id) == past {
                break;
            }
            let goes_in = !matches!(self.draft.show(id), Show::Atom(_) | Show::Nothing);
            let next = self.draft_after(id, goes_in);
            if self.draft.is_element(id) && self.holds_whole(id, *start, *end) {
                let filtered = match self.draft.is_block(id) {
                    true => without_ground(styles),
                    false => styles.clone(),
                };
                self.undresses(&filtered, id, Removes::Others, &mut [start, end]);
            }
            at = next;
        }
    }

    /// ElementFullySelected.
    fn holds_whole(&self, id: Id, start: Spot, end: Spot) -> bool {
        let draft = &self.draft;
        let (first, last) = (draft.start_of(id), draft.end_of(id));
        let begins = !draft.is_before(first, start) || draft.is_same(first, start);
        let ends = !draft.is_before(end, draft.upstream(last)) || draft.is_same(last, end);
        begins && ends
    }

    /// MergeStartWithPreviousIfIdentical.
    fn joins_before(&mut self, start: &mut Spot, end: &mut Spot) {
        let Spot::Text(id, 0) = *start else {
            return;
        };
        let parent = self.draft.parent(id).expect("a text is in something");
        if self.draft.previous(id).is_none()
            && parent != self.draft.host
            && let Some(previous) = self.draft.previous(parent)
            && self.draft.are_alike(previous, parent)
        {
            self.draft.joins(previous, parent, &mut [start, end]);
        }
    }

    fn joins_behind(&mut self, start: &mut Spot, end: &mut Spot) {
        let Spot::Text(id, unit) = *end else {
            return;
        };
        let parent = self.draft.parent(id).expect("a text is in something");
        if unit == self.draft.length(id)
            && self.draft.next(id).is_none()
            && parent != self.draft.host
            && let Some(next) = self.draft.next(parent)
            && self.draft.are_alike(parent, next)
        {
            self.draft.joins(parent, next, &mut [start, end]);
        }
    }

    /// ApplyInlineStyleToNodeRange.
    fn styles_nodes(&mut self, styles: &Styles, start: &mut Spot, end: &mut Spot) {
        let [mut at, past] = self.anchors([*start, *end]);
        while let Some(id) = at
            && let Some(parent) = self.draft.parent(id)
            && id != self.draft.host
            && parent != self.draft.host
            && self.holds_whole(parent, *start, *end)
        {
            at = Some(parent);
        }
        let holds_past = |of: &Self, id: Id| past.is_some_and(|past| of.draft.is_in(past, id));
        let is_open = |of: &Self, id: Id| {
            of.draft.is_edited(id)
                && !matches!(of.draft.show(id), Show::Atom(_) if of.draft.first(id).is_some())
        };
        let mut runs: Vec<[Id; 2]> = Vec::new();
        while let Some(id) = at {
            if Some(id) == past {
                break;
            }
            let is_shown = self.draft.is_text(id) || self.draft.show(id) != Show::Nothing;
            let is_block = self.draft.is_block(id);
            let is_apart = !self.draft.is_text(id) && !self.draft.is_element(id)
                || is_block
                || !is_shown
                || self.draft.first(id).is_some() && (holds_past(self, id) || !is_open(self, id));
            if is_apart {
                let goes_in = is_shown && is_open(self, id);
                at = self.draft_after(id, goes_in);
                continue;
            }
            let mut last = id;
            while let Some(next) = self.draft.next(last)
                && Some(next) != past
                && !holds_past(self, next)
                && !self.draft.is_block(next)
                && is_open(self, next)
            {
                last = next;
            }
            at = self.draft_after(last, false);
            if self.wants(styles, [id, last]) {
                runs.push([id, last]);
            }
        }
        for [first, last] in runs {
            let (mut first, mut last) = (first, last);
            let parent = self.draft.parent(first).expect("it is in the host");
            let (before, behind) = (self.draft.previous(first), self.draft.next(last));
            let mut inside = Vec::new();
            let mut next = Some(first);
            while let Some(id) = next {
                self.gathers(id, &mut inside);
                next = self.draft.next(id).filter(|_| id != last);
            }
            for id in inside {
                if self.draft.is_there(id) {
                    self.undresses(styles, id, Removes::All, &mut [start, end]);
                }
            }
            if !self.draft.is_there(first) {
                let next = match before {
                    Some(before) => self.draft.next(before),
                    None => self.draft.first(parent),
                };
                first = next.expect("what was in it is there");
            }
            if !self.draft.is_there(last) {
                let previous = match behind {
                    Some(behind) => self.draft.previous(behind),
                    None => self.draft.last(parent),
                };
                last = previous.expect("what was in it is there");
            }
            let mut lacking = self.lacks(styles, first);
            // MaybeApplyOriginalSubOrSupTag: the size is that element's own.
            if let Some(script) = self.kinds.iter().find(|of| KINDS[**of].1 == Prop::Script) {
                lacking.retain(|of| !matches!(of.0, Prop::Script | Prop::Size));
                lacking.push((Prop::Script, KINDS[*script].2.to_owned()));
            }
            let kinds = self.kinds.clone();
            self.surrounds([first, last], (&lacking, &kinds), &mut [start, end]);
        }
    }

    fn gathers(&self, id: Id, into: &mut Vec<Id>) {
        let mut at = Some(id);
        while let Some(of) = at {
            if self.draft.is_element(of) {
                into.push(of);
            }
            at = self
                .draft_after(of, true)
                .filter(|next| *next != id && self.draft.is_in(*next, id));
        }
    }

    /// ShouldApplyInlineStyleToRun.
    fn wants(&self, styles: &Styles, [first, last]: [Id; 2]) -> bool {
        let past = self.draft_after(last, false);
        let mut at = Some(first);
        while let Some(id) = at.filter(|id| Some(*id) != past) {
            let is_linked = self.link.is_none() || {
                let path = self.draft.path(id);
                path.iter().any(|id| self.draft.is(*id, &["a"]))
            };
            if self.draft.first(id).is_none() && !(self.has_all(styles, id) && is_linked) {
                return true;
            }
            at = self.draft_after(id, true);
        }
        false
    }

    fn has_all(&self, styles: &Styles, id: Id) -> bool {
        styles
            .iter()
            .all(|(prop, value)| has(*prop, &self.draft.effective(id, *prop), value))
            && styles.iter().all(|(prop, value)| {
                *prop == Prop::Lines || prop.is_same(value, &self.draft.effective(id, *prop))
            })
    }

    /// ExecuteToggleStyle: the first value where not all that is selected has it, and else the second.
    pub fn toggles(&mut self, prop: Prop, [on, off]: [&str; 2]) {
        let new = match self.state(prop, on) {
            Some(true) => off,
            _ => on,
        };
        self.applies(vec![(prop, new.to_owned())]);
    }

    /// ExecuteToggleStyleInList: by where the selection begins.
    pub fn toggles_line(&mut self, line: &str) {
        let now = self.at_start(Prop::Lines);
        let mut all: Vec<&str> = lines(&now).filter(|of| *of != line).collect();
        if !lines(&now).any(|of| of == line) {
            all.push(line);
        }
        let new = match all.is_empty() {
            true => "none".to_owned(),
            false => all.join(" "),
        };
        self.applies(vec![(Prop::Lines, new)]);
    }

    /// ExecuteApplyStyle, with a value that is none for a text that says nothing.
    pub fn sets(&mut self, prop: Prop, given: &[u16]) -> bool {
        let said = String::from_utf16_lossy(given);
        let said = match prop {
            Prop::Size => match size_of(&said) {
                Some(size) => size.to_owned(),
                None => return false,
            },
            _ => said,
        };
        let store = self.draft.states.store;
        let block = block::read(
            store,
            &Text::from(&format!("{}: {said}", prop.name())[..]),
            true,
        );
        let name: Vec<u16> = prop.name().encode_utf16().collect();
        let of = Of::named(store, &name).expect("a property that there is");
        let value = String::from_utf16_lossy(&block.text(store, of));
        if !value.is_empty() {
            self.applies(vec![(prop, value)]);
        }
        true
    }

    /// RemoveFormatCommand: what is selected looks as the host does.
    pub fn remove_format(&mut self) {
        const NAMES: &[&str] = &[
            "acronym", "b", "bdo", "big", "cite", "code", "dfn", "em", "font", "i", "ins", "kbd",
            "nobr", "q", "s", "samp", "small", "strike", "strong", "sub", "sup", "tt", "u", "var",
        ];
        if self.is_caret() {
            return;
        }
        let host = self.draft.host;
        let plain = PROPS
            .iter()
            .map(|(prop, _)| (*prop, self.draft.effective(host, *prop)));
        let plain: Styles = plain.collect();
        self.removes = NAMES;
        self.at = self.unstyled(&plain, self.at);
        self.removes = &[];
    }

    /// CreateLinkCommand.
    pub fn create_link(&mut self, given: &[u16]) -> bool {
        if given.is_empty() {
            return false;
        }
        let address = String::from_utf16_lossy(given);
        if self.is_caret() {
            let link = self.draft.element("a");
            let at = self.draft.canonical(self.at[0]).unwrap_or(self.at[0]);
            self.draft.insert(link, at);
            self.draft.says(link, "href", Some(address));
            let inside = self.draft.make(crate::editing::draft::New::Text);
            self.draft.insert(inside, Spot::Gap(link, None));
            self.draft.replace(inside, 0, 0, given, &mut []);
            self.at = [
                Spot::Text(inside, 0),
                Spot::Text(inside, given.len() as u32),
            ];
            return true;
        }
        self.removes = &["a"];
        self.link = Some(address);
        self.at = self.styles(&Styles::new(), self.at);
        true
    }

    /// UnlinkCommand.
    pub fn unlink(&mut self) -> bool {
        if self.is_caret() {
            return false;
        }
        self.removes = &["a"];
        self.at = self.unstyled(&Styles::new(), self.at);
        true
    }

    /// EditingStyle::SelectionHasStyle: whether all that is selected has it, or some of it, or none.
    pub fn state(&self, prop: Prop, value: &str) -> Option<bool> {
        let is_one = |now: &str| match prop {
            Prop::Lines => lines(now).any(|line| line == value),
            _ => prop.is_same(now, value),
        };
        if self.is_caret() {
            return Some(is_one(&self.at_start(prop)));
        }
        let start = self.draft.downstream(self.at[0]);
        let end = self.draft.upstream(self.at[1]);
        let [mut at, past] = self.anchors([start, end]);
        let mut found: Option<bool> = None;
        while let Some(id) = at.filter(|id| {
            Some(*id) != past || matches!(end, Spot::Text(of, unit) if of == *id && unit > 0)
        }) {
            let is_one_text = self.draft.is_text(id)
                && (0..self.draft.length(id)).any(|unit| self.draft.is_seen(id, unit));
            if is_one_text {
                let now = is_one(&self.draft.effective(id, prop));
                if found.is_some_and(|found| found != now) {
                    return None;
                }
                found = Some(now);
            }
            if Some(id) == past {
                break;
            }
            at = self.draft_after(id, true);
        }
        Some(found.unwrap_or_else(|| is_one(&self.at_start(prop))))
    }

    /// EditingStyleUtilities::CreateStyleAtSelectionStart: what a property is where the selection begins, or for what is typed there.
    pub fn at_start(&self, prop: Prop) -> String {
        if self.is_caret()
            && let Some(value) = value_of(&self.typing, prop)
        {
            return value.to_owned();
        }
        let at = match self.is_caret() {
            true => self.draft.canonical(self.at[0]).unwrap_or(self.at[0]),
            false => self.draft.downstream(self.at[0]),
        };
        let id = match (at, self.draft.goes_on(at)) {
            (Spot::Text(id, unit), _) if self.is_caret() || unit < self.draft.length(id) => id,
            (_, Some((Meet::Unit(id, _) | Meet::Atom(id, _) | Meet::Break(id, _), _))) => id,
            _ => self.draft.holder(at),
        };
        self.draft.effective(id, prop)
    }

    /// `queryCommandState`, whether it differs in what is selected, and `queryCommandValue`.
    pub fn asked(&self, kind: Kind) -> (bool, bool, String) {
        let of = match kind {
            Kind::Bold => (Prop::Weight, "bold"),
            Kind::Italic => (Prop::Slant, "italic"),
            Kind::Underline => (Prop::Lines, "underline"),
            Kind::StrikeThrough => (Prop::Lines, "line-through"),
            Kind::Subscript => (Prop::Script, "sub"),
            Kind::Superscript => (Prop::Script, "super"),
            Kind::ForeColor => return (false, false, self.at_start(Prop::Color)),
            Kind::BackColor => return (false, false, self.at_start(Prop::Ground)),
            Kind::FontName => return (false, false, self.at_start(Prop::Family)),
            Kind::FontSize => {
                let now = pixels(&self.at_start(Prop::Size)).unwrap_or_default();
                let size = SIZES.iter().rposition(|size| size.1 <= now).unwrap_or(0) + 1;
                return (false, false, size.to_string());
            }
            _ => return (false, false, String::new()),
        };
        let state = self.state(of.0, of.1);
        let is_on = state == Some(true);
        (is_on, state.is_none(), is_on.to_string())
    }

    /// RemoveStyleFromRulesAndContext: what an element that came in says and what is around it has already goes, and a `span` that says nothing then.
    /// None where it was that. An element that says other than what it stands for is a `span`, which is what is there then.
    pub(super) fn sheds(&mut self, id: Id, places: &mut [&mut Spot]) -> Option<Id> {
        let said = self.draft.declares(id);
        let is_against = |(prop, value): &(Prop, String)| {
            value_of(&said, *prop).is_some_and(|own| !has(*prop, own, value))
        };
        let is_font = self.draft.is(id, &["font"]);
        let mut id = id;
        if !is_font && self.draft.implied(id).iter().any(is_against) {
            id = self.as_span(id, places);
        }
        let block = self.draft.block_of(id);
        let mut kept = block.clone();
        let is_wrap = self.draft.is(id, &["span"]) && self.draft.attribute_names(id).len() == 1;
        let names = block.declarations.iter().map(|of| of.of);
        let text_of = |of: Of| {
            let text = block.text(self.draft.states.store, of);
            String::from_utf16_lossy(&text)
        };
        // RemoveEquivalentPropertiesPreservingShorthands: a shorthand goes whole.
        const SPACES: [&str; 2] = ["white-space-collapse", "text-wrap-mode"];
        let spaces = names.clone().filter_map(|of| match of {
            Of::Property(property) if SPACES.contains(&property.name()) => {
                Some((property.name(), of))
            }
            _ => None,
        });
        let is_other = |(name, of): (&str, Of)| !self.draft.is_had(id, name, &text_of(of));
        let keeps_spaces = spaces.clone().count() == 2 && spaces.into_iter().any(is_other);
        for of in names {
            let Of::Property(property) = of else { continue };
            if keeps_spaces && SPACES.contains(&property.name()) {
                continue;
            }
            let text = text_of(of);
            let is_of_wrap = matches!(
                (property.name(), &text[..]),
                ("display", "inline") | ("float", "none")
            );
            if self.draft.is_had(id, property.name(), &text) || is_wrap && is_of_wrap {
                kept.remove(of);
            }
        }
        if kept.declarations.len() != block.declarations.len() {
            let text = String::from_utf16_lossy(&kept.css_text(self.draft.states.store));
            self.draft.says(id, "style", Some(text));
        }
        if !kept.declarations.is_empty() {
            return Some(id);
        }
        self.draft.says(id, "style", None);
        let is_wrap = self.draft.is(id, &["span", "font"]) && self.draft.is_plain(id);
        if is_wrap {
            self.draft.unwrap(id, places);
        }
        (!is_wrap).then_some(id)
    }

    /// ReplaceElementWithSpanPreservingChildrenAndAttributes.
    fn as_span(&mut self, id: Id, places: &mut [&mut Spot]) -> Id {
        let span = self.draft.element("span");
        for name in self.draft.attribute_names(id) {
            let value = self.draft.attribute(id, &name);
            self.draft.says(span, &name, value);
        }
        self.draft.insert(span, self.draft.before(id));
        for place in places.iter_mut() {
            if let Spot::Gap(parent, next) = **place
                && parent == id
            {
                **place = Spot::Gap(span, next);
            }
        }
        for kid in self.draft.kids(id) {
            self.draft.remove(kid, &mut []);
            self.draft.insert(kid, Spot::Gap(span, None));
        }
        self.draft.remove(id, places);
        span
    }

    /// Editor::ComputeAndSetTypingStyle, or ApplyStyle for what is selected.
    pub fn applies(&mut self, styles: Styles) {
        if self.is_caret() {
            let all = merged(std::mem::take(&mut self.typing), styles);
            self.typing = self.unlike(all, self.at[0]);
            return;
        }
        self.at = self.styles(&styles, self.at);
    }

    /// PrepareToApplyAt: the styles that a text at a place does not have by itself.
    pub fn unlike(&self, styles: Styles, at: Spot) -> Styles {
        let at = self.draft.canonical(at).unwrap_or(at);
        let id = self.draft.holder(at);
        let is_other =
            |(prop, value): &(Prop, String)| !prop.is_same(value, &self.draft.effective(id, *prop));
        styles.into_iter().filter(is_other).collect()
    }

    /// RecordHtmlEquivalentTagsForTypingStyle: the nearest element around a place for each of the values.
    pub(super) fn kinds_at(&self, at: Spot) -> Kinds {
        let mut found = Kinds::new();
        for id in self.draft.path(self.draft.holder(at)) {
            let of = KINDS.iter().position(|of| self.draft.is(id, &[of.0]));
            if let Some(of) = of
                && !found.iter().any(|own| KINDS[*own].2 == KINDS[of].2)
            {
                found.push(of);
            }
        }
        found
    }

    /// SaveTypingStyleState: what a text looks like that is typed in place of what is at a place, without that which it has by a link around it
    /// (RemoveStyleAddedByElement), and whether it stands higher or lower only by `kinds_at`.
    pub(super) fn look_of_typed(&self, at: Spot) -> Styles {
        let id = self.draft.holder(at);
        let link = self.around(at, |draft, id| {
            draft.is(id, &["a"]) && draft.attribute(id, "href").is_some()
        });
        let link = link.and_then(|link| Some((link, self.draft.parent(link)?)));
        let is_of_link = |(prop, value): &(Prop, String)| {
            link.is_some_and(|(link, beyond)| {
                let own = self.draft.effective(link, *prop);
                prop.is_same(value, &own)
                    && !prop.is_same(&own, &self.draft.effective(beyond, *prop))
            })
        };
        let each = PROPS.iter().filter(|(prop, _)| *prop != Prop::Script);
        let each = each.map(|(prop, _)| (*prop, self.draft.effective(id, *prop)));
        let mut all: Styles = each.filter(|of| !is_of_link(of)).collect();
        // ReplaceFontSizeByKeywordIfPossible: the medium size of `monospace` is another in pixels.
        let is_mono = value_of(&all, Prop::Family) == Some("monospace");
        for (prop, value) in &mut all {
            match prop {
                Prop::Size if is_mono && value == "13px" => "medium".clone_into(value),
                Prop::Weight if value == "bold" => "700".clone_into(value),
                _ => {}
            }
        }
        all
    }

    /// All that a text at a place looks like.
    pub fn look(&self, at: Spot) -> Styles {
        let id = self.draft.holder(at);
        // RemoveStyleAddedByElement: the look of a link is not that of what is typed.
        let link = self.around(at, |draft, id| {
            draft.is(id, &["a"]) && draft.attribute(id, "href").is_some()
        });
        let beyond = link.and_then(|link| self.draft.parent(link)).unwrap_or(id);
        let each = PROPS.iter().map(|(prop, _)| {
            let is_of_link = matches!(prop, Prop::Color | Prop::Lines);
            let id = if is_of_link { beyond } else { id };
            (*prop, self.draft.effective(id, *prop))
        });
        each.collect()
    }
}

/// Whether what an element says of a property is among the new value.
fn has(prop: Prop, new: &str, said: &str) -> bool {
    match prop {
        Prop::Lines => lines(said).all(|line| lines(new).any(|of| of == line)),
        _ => prop.is_same(new, said),
    }
}

fn without_ground(styles: &Styles) -> Styles {
    let kept = styles.iter().filter(|of| of.0 != Prop::Ground);
    kept.cloned().collect()
}
