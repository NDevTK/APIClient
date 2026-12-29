//! A style sheet as a content: what its text says, and nothing of the document that uses it. Its rules stand in one row in the order of
//! the text, each before what it holds.
//!
//! Residual. Not covered: the descriptors but for those of `@property`, which stand here as places in the text. The next diff builds: the
//! fonts' descriptors with the fonts. Absence shows as: a `@font-face` without a `src` is kept.

use crate::block::{Declaration, Of, ValueReader};
use crate::counter_style::CounterStyle;
use crate::keywords;
use crate::media::Media;
use crate::media::container::Queries;
use crate::parser::{Begun, Contents, Declared, Grammar, Parser, Span, Text};
use crate::registered::{Registered, Syntax};
use crate::selector::{ListId, Namespaces, Selectors, Simple};
use crate::selector_parser::{Reading, Relative, SelectorParser};
use crate::supports;
use crate::token::{Kind, Source, Token, flag};
use crate::tokenizer::Tokens;
use crate::unit::Unit;
use crate::value::Values;
use renderer_base::Work;
use renderer_content::store::{Name, Store};
use std::ops::Range;
use std::sync::Arc;
use std::task::Poll;

/// Places in the sheet's text.
pub type Place = Range<u32>;

#[derive(Debug, Default)]
pub struct Sheet {
    pub rules: Vec<Rule>,
    /// Those of properties, a longhand each but for `all`, with their values in `values`.
    pub declarations: Vec<Declaration>,
    pub values: Values,
    pub descriptors: Vec<Descriptor>,
    pub media: Vec<Media>,
    pub containers: Vec<Queries>,
    pub imports: Vec<Import>,
    pub faces: Vec<FontFace>,
    pub registered: Vec<Registered>,
    /// css-counter-styles-3 §3 The @counter-style Rule: the index of each, its name, and what it says.
    pub counters: Vec<(u32, String, Arc<CounterStyle>)>,
    pub selectors: Selectors,
    /// The names of layers, a part each (css-cascade-5 §6.4.2 Declaring Cascade Layers).
    pub layers: Vec<Box<[Name]>>,
    /// The places of keyframes, from 0 to 1.
    pub offsets: Vec<f64>,
}

/// css-cascade-5 §2 Importing Style Sheets: what a rule says that names another sheet.
#[derive(Clone, Debug)]
pub struct Import {
    /// The index of the rule.
    pub rule: u32,
    pub address: renderer_base::Text,
    /// Where its rules stand in a layer, that one, or none for one without a name.
    pub layer: Option<Option<Box<[Name]>>>,
    /// Whether the condition of its `supports()` holds, if it has one.
    pub is_supported: bool,
    pub media: Media,
}

/// css-fonts-4 §4.1 The @font-face rule: what it says, each as it stands in the text.
#[derive(Clone, Debug)]
pub struct FontFace {
    /// The index of the rule.
    pub rule: u32,
    pub descriptors: Vec<(Name, renderer_base::Text)>,
}

#[derive(Clone, Debug)]
pub struct Rule {
    pub kind: RuleKind,
    /// The index of the rule it stands in, or `u32::MAX`.
    pub around: u32,
    /// The index behind the last rule in it.
    pub behind: u32,
    /// Its own, by their indexes in `declarations` and in `descriptors`.
    pub declarations: Place,
    pub descriptors: Place,
    /// One of its declarations is important.
    pub important: bool,
    /// All of it, and what stands in its block. Declarations that are a rule are told where they begin alone.
    pub place: Place,
    pub block: Place,
    /// It is closed, and with it all that is in it, where another one may end with the text.
    pub is_closed: bool,
}

/// The rules that Chrome 159 has. What it does not know is left out of the row.
#[derive(Clone, PartialEq, Debug)]
pub enum RuleKind {
    /// A style rule, or a nested declarations rule (css-nesting-1 §5), which has the list of the rule around.
    Style(ListId),
    NestedDeclarations(ListId),
    Import(Place),
    Namespace,
    /// By its index in `media`.
    Media(u32),
    /// The text of its condition, and whether that holds, which it does for every document.
    Supports(Place, bool),
    /// By its index in `containers`.
    Container(u32),
    /// Its name, or none.
    Layer(Option<u32>),
    /// `@layer a, b;`: its names.
    LayerNames(Place),
    /// css-cascade-6 §3.5 Scoping Styles: the @scope rule: where scopes begin and end.
    Scope(Option<ListId>, Option<ListId>),
    StartingStyle,
    Keyframes(Name),
    /// Its offsets.
    Keyframe(Place),
    FontFace,
    /// Its families.
    FontFeatureValues(Place),
    /// `@styleset` and its like.
    FontFeatures(Name),
    FontPaletteValues(Name),
    CounterStyle(Name),
    /// Its name, and by its index in `registered` what it says; none where it says too little, for which there is no rule.
    Property(Name, Option<u32>),
    PositionTry(Name),
    ViewTransition,
    /// Its page selectors.
    Page(Place),
    /// Those of its declarations that stand behind a margin box.
    PageDeclarations,
    /// A margin box of a page.
    Margin(Name),
    /// Its name and parameters.
    Function(Place),
    FunctionDeclarations,
}

/// What a rule says that has no style, and where its value stands in the text.
#[derive(Clone, Debug)]
pub struct Descriptor {
    pub name: Name,
    pub value: Place,
}

/// What a block's contents are read in.
#[derive(Clone, Copy, Debug)]
pub struct In {
    /// The rule whose block it is, or `u32::MAX`.
    rule: u32,
    /// The list of the style rule around.
    style: Option<ListId>,
    holds: Holds,
}

/// What can stand in a block.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Holds {
    /// The sheet itself.
    Sheet,
    /// Style rules, and declarations in a style rule or a scope.
    Rules,
    Keyframes,
    /// Declarations of properties or descriptors.
    Declarations,
    Page,
    FontFeatures,
    /// The body of a function: declarations, and conditional rules with such.
    Function,
}

/// A sheet being read: a plain value.
#[derive(Debug)]
pub struct Reader {
    tokens: Tokens,
    parser: Parser<In>,
    maker: Maker,
    tokenized: bool,
}

impl Reader {
    /// That of the browser's own counter styles.
    pub(crate) fn of_counters() -> Reader {
        let mut new = Reader::new(false);
        new.maker.is_browsers = true;
        new
    }

    /// `quirks`: it is a sheet of a document in quirks mode.
    pub fn new(quirks: bool) -> Reader {
        let context = In {
            rule: u32::MAX,
            style: None,
            holds: Holds::Sheet,
        };
        Reader {
            tokens: Tokens::default(),
            parser: Parser::new(context, Contents::Rules),
            maker: Maker {
                quirks,
                ..Maker::default()
            },
            tokenized: false,
        }
    }

    /// Goes on with the text, the same at each step. Ready once all of it is read.
    pub fn step<U: Unit>(&mut self, units: &[U], store: &Store, work: &mut Work) -> Poll<Sheet> {
        if !self.tokenized {
            self.tokenized = self.tokens.step(units, work);
            if !self.tokenized {
                return Poll::Pending;
            }
        }
        let text = Text {
            source: Source { units },
            tokens: &self.tokens.list,
        };
        let mut making = Making {
            store,
            maker: &mut self.maker,
        };
        if !self.parser.step(text, &mut making, work) {
            return Poll::Pending;
        }
        register(store, text, &mut self.maker.sheet);
        Poll::Ready(std::mem::take(&mut self.maker.sheet))
    }
}

/// Reads what those rules say whose descriptors are used: `@font-face`, `@counter-style` and `@property`. Of css-properties-values-api-1 §3
/// "The @property Rule" one without a syntax or without `inherits` says nothing, and so does one whose initial value is not of its syntax or
/// needs an element.
fn register<U: Unit>(store: &Store, text: Text<'_, U>, sheet: &mut Sheet) {
    let Sheet {
        rules,
        registered,
        descriptors,
        faces,
        counters,
        ..
    } = sheet;
    for (number, rule) in rules.iter_mut().enumerate() {
        if rule.kind == RuleKind::FontFace {
            let own = rule.descriptors.start as usize..rule.descriptors.end as usize;
            let text = |of: &Descriptor| {
                let units = &text.source.units[of.value.start as usize..of.value.end as usize];
                (of.name, U::text(units))
            };
            faces.push(FontFace {
                rule: number as u32,
                descriptors: descriptors[own].iter().map(text).collect(),
            });
        }
        if let RuleKind::CounterStyle(name) = rule.kind {
            let own = rule.descriptors.start as usize..rule.descriptors.end as usize;
            let text = |of: &Descriptor| {
                let units = &text.source.units[of.value.start as usize..of.value.end as usize];
                (of.name, U::text(units))
            };
            let own: Vec<_> = descriptors[own].iter().map(text).collect();
            if let Some(style) = CounterStyle::read(store, &own) {
                let name = store.text(name).to_string();
                counters.push((number as u32, name, Arc::new(style)));
            }
        }
        let RuleKind::Property(name, says) = &mut rule.kind else {
            continue;
        };
        let own = rule.descriptors.start as usize..rule.descriptors.end as usize;
        let descriptor = |name: &str| {
            let name = store.name(name);
            let of = descriptors[own.clone()]
                .iter()
                .rev()
                .find(|d| d.name == name)?;
            let units = &text.source.units[of.value.start as usize..of.value.end as usize];
            Some(U::text(units))
        };
        let read = || {
            let syntax = descriptor("syntax")?.to_string();
            let quoted = syntax
                .strip_prefix(['"', '\''])?
                .strip_suffix(['"', '\''])?;
            let syntax = Syntax::read(quoted)?;
            let inherits = match descriptor("inherits")?.to_string().as_str() {
                "true" => true,
                "false" => false,
                _ => return None,
            };
            let initial = descriptor("initial-value");
            Registered::new(store, (*name, syntax, inherits), initial).ok()
        };
        if let Some(read) = read() {
            registered.push(read);
            *says = Some(registered.len() as u32 - 1);
        }
    }
}

impl Sheet {
    /// One that registers a property and says nothing else, as a script does.
    pub fn of_property(of: Registered) -> Sheet {
        let rule = Rule {
            kind: RuleKind::Property(of.name, Some(0)),
            around: u32::MAX,
            behind: 1,
            declarations: 0..0,
            descriptors: 0..0,
            important: false,
            place: 0..0,
            block: 0..0,
            is_closed: true,
        };
        Sheet {
            rules: vec![rule],
            registered: vec![of],
            ..Sheet::default()
        }
    }
}

#[derive(Debug, Default)]
struct Maker {
    sheet: Sheet,
    quirks: bool,
    /// It is the browser's own, which defines the counter styles that no other sheet can.
    is_browsers: bool,
    namespaces: Namespaces,
    stage: Stage,
    /// The selectors that a prelude is being read as.
    selectors: Option<SelectorParser>,
    /// The start of a scope that is being read, once it is.
    scope: Option<ListId>,
    /// The value that a declaration is being read as.
    value: Option<ValueReader>,
    /// Where the item begins that is being read.
    start: u32,
}

struct Making<'a> {
    store: &'a Store,
    maker: &'a mut Maker,
}

impl Maker {
    /// Adds a rule and gives what its block's contents are read in.
    fn begin(&mut self, kind: RuleKind, context: In, holds: Holds) -> In {
        let style = match kind {
            RuleKind::Style(list) => Some(list),
            _ => context.style,
        };
        let sheet = &mut self.sheet;
        let rule = sheet.rules.len() as u32;
        let next = sheet.declarations.len() as u32;
        let described = sheet.descriptors.len() as u32;
        sheet.rules.push(Rule {
            kind,
            around: context.rule,
            behind: rule + 1,
            declarations: next..next,
            descriptors: described..described,
            important: false,
            place: self.start..self.start,
            block: self.start..self.start,
            is_closed: true,
        });
        self.scope = None;
        In { rule, style, holds }
    }

    /// A list of `&` alone, for declarations in a scope that is in no style rule.
    fn scope_itself(&mut self) -> ListId {
        let selectors = &mut self.sheet.selectors;
        let start = selectors.parts.len() as u32;
        selectors.parts.push(Simple::NestingRoot);
        selectors.put_list(start..start + 1)
    }
}

fn relative(nesting: Option<ListId>) -> Relative {
    if nesting.is_some() {
        Relative::Nested
    } else {
        Relative::No
    }
}

/// css-cascade-5 §2 Importing Style Sheets and css-namespaces-3 §2: what may still follow in a sheet. Imports stand together, behind
/// `@layer` statements alone, and namespaces behind them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Debug)]
enum Stage {
    #[default]
    Begins,
    Imports,
    Namespaces,
    Rules,
}

/// Where the tokens of a span stand in the text.
fn place<U: Unit>(text: Text<'_, U>, span: &Span) -> Place {
    let tokens = &text.tokens[span.start as usize..span.end as usize];
    match tokens {
        [] => 0..0,
        [first, .., last] => first.start..last.end,
        [one] => one.start..one.end,
    }
}

impl Making<'_> {
    fn name<U: Unit>(&self, text: Text<'_, U>, at: u32) -> Name {
        self.store
            .intern(text.source.name_text(text.tokens[at as usize]))
    }

    /// The span as a list of selectors.
    fn list<U: Unit>(
        &mut self,
        text: Text<'_, U>,
        span: Span,
        nesting: Option<ListId>,
        relative: Relative,
        pseudo_elements: bool,
        work: &mut Work,
    ) -> Poll<Option<ListId>> {
        let selectors = &mut self.maker.sheet.selectors;
        let new = || SelectorParser::new(span, relative, pseudo_elements, selectors);
        let mut parser = self.maker.selectors.take().unwrap_or_else(new);
        let reading = Reading {
            store: self.store,
            namespaces: &self.maker.namespaces,
            quirks: self.maker.quirks,
            nesting,
        };
        let read = parser.step(text, reading, &mut self.maker.sheet.selectors, work);
        if read.is_pending() {
            self.maker.selectors = Some(parser);
        }
        read
    }

    /// css-cascade-6 §3.5: `[(<scope-start>)]? [to (<scope-end>)]?`.
    fn scope<U: Unit>(
        &mut self,
        text: Text<'_, U>,
        prelude: &Span,
        nesting: Option<ListId>,
        work: &mut Work,
    ) -> Poll<Option<RuleKind>> {
        let open = |at: u32| {
            let token = text
                .get(at)
                .filter(|t| at < prelude.end && t.kind == Kind::OpenRound);
            token.map(|t| at + 1..t.link.min(text.end()))
        };
        let start = open(prelude.start);
        let mut at = start
            .as_ref()
            .map_or(prelude.start, |s| text.skip_spaces(s.end + 1));
        if let Some(start) = start
            && self.maker.scope.is_none()
        {
            match self.list(text, start, nesting, relative(nesting), false, work) {
                Poll::Pending => return Poll::Pending,
                Poll::Ready(None) => return Poll::Ready(None),
                Poll::Ready(list) => self.maker.scope = list,
            }
        }
        let from = self.maker.scope;
        if at >= prelude.end {
            return Poll::Ready(Some(RuleKind::Scope(from, None)));
        }
        let to = text.tokens[at as usize];
        at = text.skip_spaces(at + 1);
        let end = open(at).filter(|end| end.end + 1 >= prelude.end);
        let Some(end) = end.filter(|_| to.kind == Kind::Ident && text.source.is(to, "to")) else {
            self.maker.scope = None;
            return Poll::Ready(None);
        };
        // §3.5.1: within the end `&` and `:scope` are the scope's root, and so is what one that begins with a combinator stands on.
        self.list(text, end, None, Relative::Scope, false, work)
            .map(|list| list.map(|list| RuleKind::Scope(from, Some(list))))
    }

    /// css-cascade-5 §6.4.2: names with dots between their parts, and commas between them.
    fn layer_names<U: Unit>(&mut self, text: Text<'_, U>, prelude: &Span) -> Option<Place> {
        let start = self.maker.sheet.layers.len();
        let mut at = prelude.start;
        let ident = |at: u32| at < prelude.end && text.tokens[at as usize].kind == Kind::Ident;
        let read = loop {
            let mut parts = Vec::new();
            while ident(at) {
                parts.push(self.name(text, at));
                let dot = at + 1 < prelude.end
                    && text.source.is_delim(text.tokens[at as usize + 1], b'.');
                at += 1 + u32::from(dot);
                if !dot {
                    break;
                }
                if !ident(at) {
                    parts.clear();
                    break;
                }
            }
            if parts.is_empty() {
                break false;
            }
            self.maker.sheet.layers.push(parts.into());
            at = text.skip_spaces(at);
            if at >= prelude.end {
                break true;
            }
            if text.tokens[at as usize].kind != Kind::Comma {
                break false;
            }
            at = text.skip_spaces(at + 1);
        };
        if !read {
            self.maker.sheet.layers.truncate(start);
            return None;
        }
        Some(start as u32..self.maker.sheet.layers.len() as u32)
    }

    /// What an import says that is about to become a rule.
    fn import<U: Unit>(&mut self, text: Text<'_, U>, prelude: &Span) {
        let first = text.tokens[prelude.start as usize];
        let inside = |at: u32| at + 1..text.tokens[at as usize].link.min(prelude.end);
        let address = match first.kind {
            Kind::Function => {
                let at = text.skip_spaces(prelude.start + 1);
                text.get(at).filter(|t| t.kind == Kind::String)
            }
            _ => Some(first),
        };
        let units = address.map(|token| text.source.text(token));
        let (mut layer, mut supports) = (None, None);
        let mut at = text.skip_spaces(text.behind(prelude.start));
        while let Some(token) = text.get(at).filter(|_| at < prelude.end) {
            let is = |name: &str| text.source.is(token, name);
            match token.kind {
                Kind::Ident if is("layer") && layer.is_none() => layer = Some(None),
                Kind::Function if is("layer") && layer.is_none() => {
                    let names = self.layer_names(text, &text.trimmed(inside(at)));
                    let layers = &mut self.maker.sheet.layers;
                    let mut names =
                        names.map_or(Vec::new(), |names| layers.split_off(names.start as usize));
                    // Something else than one name is a media query that holds for nothing.
                    let Some(name) = names.pop().filter(|_| names.is_empty()) else {
                        break;
                    };
                    layer = Some(Some(name));
                }
                Kind::Function if is("supports") && supports.is_none() => {
                    let span = text.trimmed(inside(at));
                    supports = Some(supports::imported(self.store, text, span));
                }
                _ => break,
            }
            at = text.skip_spaces(text.behind(at));
        }
        let rest = at.min(prelude.end)..prelude.end;
        self.maker.sheet.imports.push(Import {
            rule: self.maker.sheet.rules.len() as u32,
            address: renderer_base::Text::from_units(&units.unwrap_or_default()),
            layer,
            is_supported: supports.unwrap_or(true),
            media: Media::read(self.store, text, rest),
        });
    }

    /// css-animations-1 §3: `<keyframe-selector>#`.
    fn offsets<U: Unit>(&mut self, text: Text<'_, U>, prelude: &Span) -> Option<Place> {
        let start = self.maker.sheet.offsets.len();
        let mut at = prelude.start;
        loop {
            let token = text.get(at).filter(|_| at < prelude.end);
            let offset = token.and_then(|t| match t.kind {
                Kind::Percentage => Some(text.source.number(t) / 100.0),
                Kind::Ident if text.source.is(t, "from") => Some(0.0),
                Kind::Ident if text.source.is(t, "to") => Some(1.0),
                _ => None,
            });
            let Some(offset) = offset else {
                break;
            };
            // Chrome 159 leaves one outside of the range, and `-0%`, out of the list, where css-animations-1 §3 ignores its keyframe.
            if (0.0..=1.0).contains(&offset) && offset.is_sign_positive() {
                self.maker.sheet.offsets.push(offset);
            }
            at = text.skip_spaces(at + 1);
            if at >= prelude.end {
                let end = self.maker.sheet.offsets.len();
                return (end > start).then_some(start as u32..end as u32);
            }
            if text.tokens[at as usize].kind != Kind::Comma {
                break;
            }
            at = text.skip_spaces(at + 1);
        }
        self.maker.sheet.offsets.truncate(start);
        None
    }

    /// css-namespaces-3 §2.1: `<namespace-prefix>? [ <string> | <url> ]`.
    fn namespace<U: Unit>(&mut self, text: Text<'_, U>, prelude: &Span) -> Option<()> {
        let mut at = prelude.start;
        let ident = |at: u32| at < prelude.end && text.tokens[at as usize].kind == Kind::Ident;
        let prefix = ident(at).then(|| self.name(text, at));
        if prefix.is_some() {
            at = text.skip_spaces(at + 1);
        }
        let mut token = text.get(at).filter(|_| at < prelude.end)?;
        let mut end = text.behind(at);
        if token.kind == Kind::Function && text.source.is(token, "url") {
            let inside = text.trimmed(at + 1..token.link.min(text.end()));
            token = text.get(inside.start).filter(|_| inside.len() == 1)?;
            end = end.max(inside.end);
        }
        if !matches!(token.kind, Kind::String | Kind::Url) || end < prelude.end {
            return None;
        }
        let uri = renderer_base::Text::from_units(&text.source.text(token));
        let uri = self.store.intern(uri);
        match prefix {
            Some(prefix) => self.maker.namespaces.prefixes.push((prefix, uri)),
            None => self.maker.namespaces.default = Some(uri),
        }
        Some(())
    }
}

impl<U: Unit> Grammar<U> for Making<'_> {
    type Context = In;

    fn declaration(
        &mut self,
        text: Text<'_, U>,
        context: In,
        declared: Declared,
        behind_rule: bool,
        work: &mut Work,
    ) -> Poll<bool> {
        let styles = matches!(context.holds, Holds::Rules);
        if styles && context.style.is_none() && !self.is_scope(context) {
            return Poll::Ready(false);
        }
        let named = text.source.name(text.tokens[declared.name as usize]);
        let of = Of::named(self.store, &named).filter(|_| self.has_properties(context));
        if styles && of.is_none() {
            return Poll::Ready(false);
        }
        let mut sets = Vec::new();
        if let Some(of) = of {
            // css-animations-1 §3: one in a keyframe is not important.
            if declared.important && self.is_keyframe(context) {
                return Poll::Ready(false);
            }
            let quirks = self.maker.quirks;
            let Maker { sheet, value, .. } = &mut *self.maker;
            let new = || ValueReader::new(of, declared.value.clone());
            let reader = value.get_or_insert_with(new);
            let read = reader.step(text, self.store, quirks, &mut sheet.values, work);
            let Poll::Ready(read) = read else {
                return Poll::Pending;
            };
            *value = None;
            let Some(read) = read else {
                return Poll::Ready(false);
            };
            sets = read;
        }
        // Of what holds rules only a style rule and a page have declarations of their own, and those behind a rule are a rule.
        let rules = &self.maker.sheet.rules;
        let (last, around) = (rules.len() as u32 - 1, &rules[context.rule as usize].kind);
        let own = matches!(around, RuleKind::Style(_) | RuleKind::Page(_));
        if behind_rule || !own && last == context.rule {
            let kind = match context.holds {
                Holds::Rules => {
                    let list = context.style.unwrap_or_else(|| self.maker.scope_itself());
                    Some(RuleKind::NestedDeclarations(list))
                }
                Holds::Page => Some(RuleKind::PageDeclarations),
                Holds::Function => Some(RuleKind::FunctionDeclarations),
                _ => None,
            };
            if let Some(kind) = kind {
                self.maker.start = text.tokens[declared.name as usize].start;
                self.maker.begin(kind, context, Holds::Declarations);
            }
        }
        let sheet = &mut self.maker.sheet;
        let rule = sheet.rules.last_mut().expect("a rule");
        debug_assert_eq!(
            (rule.declarations.end, rule.descriptors.end),
            (
                sheet.declarations.len() as u32,
                sheet.descriptors.len() as u32
            ),
            "what a rule declares stands in a row"
        );
        if of.is_none() {
            let lower = named.iter().map(|unit| crate::unit::lower(*unit));
            let name = renderer_base::Text::from_units(&lower.collect::<Vec<_>>());
            sheet.descriptors.push(Descriptor {
                name: self.store.intern(name),
                value: place(text, &declared.value),
            });
        }
        let important = declared.important;
        let declarations = sets.into_iter().map(|(of, value)| Declaration {
            of,
            value,
            important,
        });
        sheet.declarations.extend(declarations);
        rule.important |= important;
        rule.declarations.end = sheet.declarations.len() as u32;
        rule.descriptors.end = sheet.descriptors.len() as u32;
        Poll::Ready(true)
    }

    fn rule(
        &mut self,
        text: Text<'_, U>,
        context: In,
        prelude: Span,
        work: &mut Work,
    ) -> Poll<Begun<In>> {
        if let Some(first) = text.get(prelude.start) {
            self.maker.start = first.start;
        }
        match context.holds {
            Holds::Sheet | Holds::Rules => {
                let nested = context.style;
                let list = self.list(text, prelude, nested, relative(nested), true, work);
                list.map(|list| {
                    let list = list?;
                    self.maker.stage = Stage::Rules;
                    let context = self
                        .maker
                        .begin(RuleKind::Style(list), context, Holds::Rules);
                    Some((context, Contents::Mixed))
                })
            }
            Holds::Keyframes => Poll::Ready(self.offsets(text, &prelude).map(|offsets| {
                let kind = RuleKind::Keyframe(offsets);
                let context = self.maker.begin(kind, context, Holds::Declarations);
                (context, Contents::Declarations)
            })),
            _ => Poll::Ready(None),
        }
    }

    fn at_rule(
        &mut self,
        text: Text<'_, U>,
        context: In,
        name: u32,
        prelude: Span,
        block: bool,
        work: &mut Work,
    ) -> Poll<Begun<In>> {
        let token = text.tokens[name as usize];
        self.maker.start = token.start;
        let known = text.source.name(token);
        let known: String = char::decode_utf16(known)
            .map(|c| c.map_or(char::REPLACEMENT_CHARACTER, |c| c.to_ascii_lowercase()))
            .collect();
        let at = place(text, &prelude);

        // The one ident or string that is the prelude.
        let one = || {
            let token = text.get(prelude.start).filter(|_| prelude.len() == 1)?;
            match token.kind {
                Kind::Ident => Some(self.name(text, prelude.start)),
                Kind::String if known.ends_with("keyframes") => {
                    let text = renderer_base::Text::from_units(&text.source.text(token));
                    // Chrome 159 takes none without a letter.
                    (!text.is_empty()).then(|| self.store.intern(text))
                }
                _ => None,
            }
        };
        let dashed = || one().filter(|_| text.is_custom(text.tokens[prelude.start as usize]));
        let ident = || one().filter(|_| !is_reserved(text, prelude.start));
        let groups = matches!(context.holds, Holds::Sheet | Holds::Rules | Holds::Function);
        let global = groups && context.style.is_none() && context.holds != Holds::Function;
        let rules = if context.holds == Holds::Function {
            Holds::Function
        } else {
            Holds::Rules
        };
        let kind = match known.as_str() {
            "charset" => return Poll::Ready(None),
            "import"
                if !block
                    && context.holds == Holds::Sheet
                    && self.maker.stage <= Stage::Imports =>
            {
                let of = text.get(prelude.start).filter(|_| !prelude.is_empty());
                let url = |t: Token| {
                    matches!(t.kind, Kind::String | Kind::Url)
                        || t.kind == Kind::Function && text.source.is(t, "url")
                };
                of.is_some_and(url).then(|| {
                    self.maker.stage = Stage::Imports;
                    self.import(text, &prelude);
                    (RuleKind::Import(at), Holds::Rules)
                })
            }
            "namespace"
                if !block
                    && context.holds == Holds::Sheet
                    && self.maker.stage <= Stage::Namespaces =>
            {
                self.namespace(text, &prelude).map(|()| {
                    self.maker.stage = Stage::Namespaces;
                    (RuleKind::Namespace, Holds::Rules)
                })
            }
            "layer" if !block && global => {
                let names = self.layer_names(text, &prelude);
                names.map(|names| {
                    if self.maker.stage != Stage::Begins {
                        self.maker.stage = Stage::Rules;
                    }
                    (RuleKind::LayerNames(names), Holds::Rules)
                })
            }
            _ if !block => None,
            "media" if groups => {
                let media = Media::read(self.store, text, prelude.clone());
                self.maker.sheet.media.push(media);
                let last = self.maker.sheet.media.len() as u32 - 1;
                Some((RuleKind::Media(last), rules))
            }
            "supports" if groups => supports::condition(self.store, text, prelude.clone())
                .map(|holds| (RuleKind::Supports(at, holds), rules)),
            "container" if groups => {
                Queries::read(self.store, text, prelude.clone()).map(|queries| {
                    self.maker.sheet.containers.push(queries);
                    let last = self.maker.sheet.containers.len() as u32 - 1;
                    (RuleKind::Container(last), rules)
                })
            }
            "layer" if groups && context.holds != Holds::Function => {
                if prelude.is_empty() {
                    Some((RuleKind::Layer(None), rules))
                } else {
                    let names = self.layer_names(text, &prelude);
                    let one = names.filter(|names| {
                        let one = names.len() == 1;
                        if !one {
                            self.maker.sheet.layers.truncate(names.start as usize);
                        }
                        one
                    });
                    one.map(|names| (RuleKind::Layer(Some(names.start)), rules))
                }
            }
            "scope" if groups && context.holds != Holds::Function => {
                match self.scope(text, &prelude, context.style, work) {
                    Poll::Pending => return Poll::Pending,
                    Poll::Ready(kind) => {
                        // css-cascade-6 §3.5.2: in a scope `&` is its root, whatever style rule is around.
                        let begun = kind.map(|kind| {
                            let context = In {
                                style: None,
                                ..context
                            };
                            let context = self.maker.begin(kind, context, Holds::Rules);
                            (context, Contents::Mixed)
                        });
                        if begun.is_some() {
                            self.maker.stage = Stage::Rules;
                        }
                        return Poll::Ready(begun);
                    }
                }
            }
            "starting-style"
                if groups && prelude.is_empty() && context.holds != Holds::Function =>
            {
                Some((RuleKind::StartingStyle, rules))
            }
            "keyframes" | "-webkit-keyframes" if global => {
                ident().map(|name| (RuleKind::Keyframes(name), Holds::Keyframes))
            }
            "font-face" if global && prelude.is_empty() => {
                Some((RuleKind::FontFace, Holds::Declarations))
            }
            "font-feature-values" if global && !prelude.is_empty() => {
                Some((RuleKind::FontFeatureValues(at), Holds::FontFeatures))
            }
            "font-palette-values" if global => {
                dashed().map(|name| (RuleKind::FontPaletteValues(name), Holds::Declarations))
            }
            "counter-style" if global => {
                let predefined = |w: &&str| text.source.is(text.tokens[prelude.start as usize], w);
                let may = || self.maker.is_browsers || !PREDEFINED.iter().any(predefined);
                let name = ident().filter(|_| may());
                name.map(|name| (RuleKind::CounterStyle(name), Holds::Declarations))
            }
            "property" if global => {
                dashed().map(|name| (RuleKind::Property(name, None), Holds::Declarations))
            }
            "position-try" if global => {
                dashed().map(|name| (RuleKind::PositionTry(name), Holds::Declarations))
            }
            "view-transition" if global && prelude.is_empty() => {
                Some((RuleKind::ViewTransition, Holds::Declarations))
            }
            "page" if global => {
                is_page(text, &prelude).then_some((RuleKind::Page(at), Holds::Page))
            }
            "function" if global => {
                is_function(text, &prelude).then_some((RuleKind::Function(at), Holds::Function))
            }
            _ if context.holds == Holds::Page
                && prelude.is_empty()
                && MARGINS.contains(&known.as_str()) =>
            {
                let name = self.store.name(&known);
                Some((RuleKind::Margin(name), Holds::Declarations))
            }
            _ if context.holds == Holds::FontFeatures
                && prelude.is_empty()
                && FEATURES.contains(&known.as_str()) =>
            {
                let name = self.store.name(&known);
                Some((RuleKind::FontFeatures(name), Holds::Declarations))
            }
            _ => None,
        };
        let Some((kind, holds)) = kind else {
            return Poll::Ready(None);
        };
        if block {
            self.maker.stage = Stage::Rules;
        }
        let context = self.maker.begin(kind, context, holds);
        if !block {
            let close = text.get(text.skip_spaces(prelude.end));
            let whole = text.source.units.len() as u32;
            let rule = self.maker.sheet.rules.last_mut().expect("it was begun");
            rule.place.end = close.map_or(whole, |token| token.end);
            (rule.block, rule.is_closed) = (rule.place.end..rule.place.end, close.is_some());
            // What it says, it says itself.
            return Poll::Ready(Some((context, Contents::Declarations)));
        }
        let contents = match holds {
            Holds::Sheet | Holds::Rules if context.style.is_none() => Contents::Rules,
            Holds::Keyframes | Holds::FontFeatures => Contents::Rules,
            Holds::Declarations | Holds::Page => Contents::Declarations,
            Holds::Sheet | Holds::Rules | Holds::Function => Contents::Mixed,
        };
        Poll::Ready(Some((context, contents)))
    }

    fn end(&mut self, text: Text<'_, U>, context: In, block: Span) {
        let rules = &mut self.maker.sheet.rules;
        let whole = text.source.units.len() as u32;
        let start = text.get(block.start).map_or(whole, |token| token.start);
        let close = text.get(block.end);
        let behind = rules.len() as u32;
        let rule = &mut rules[context.rule as usize];
        rule.behind = behind;
        rule.block = start..close.map_or(whole, |token| token.start);
        rule.place.end = close.map_or(whole, |token| token.end);
        rule.is_closed = close.is_some();
    }
}

impl Making<'_> {
    /// Whether what the block declares are properties.
    fn has_properties(&self, context: In) -> bool {
        let rule = self.maker.sheet.rules.get(context.rule as usize);
        context.holds == Holds::Rules
            || rule.is_some_and(|rule| {
                matches!(
                    rule.kind,
                    RuleKind::Keyframe(_) | RuleKind::PositionTry(_) | RuleKind::Margin(_)
                )
            })
    }

    fn is_keyframe(&self, context: In) -> bool {
        let rule = self.maker.sheet.rules.get(context.rule as usize);
        rule.is_some_and(|rule| matches!(rule.kind, RuleKind::Keyframe(_)))
    }

    /// Whether the block is a scope's. As in Chrome 159 a group in one is read as one in a sheet is, and holds no declarations.
    fn is_scope(&self, context: In) -> bool {
        let rule = self.maker.sheet.rules.get(context.rule as usize);
        rule.is_some_and(|rule| matches!(rule.kind, RuleKind::Scope(..)))
    }
}

/// css-values-4 §4.2: a custom ident is none of the wide keywords, `default` or, for a keyframes rule and a counter style, `none`.
fn is_reserved<U: Unit>(text: Text<'_, U>, at: u32) -> bool {
    let token = text.tokens[at as usize];
    let is_name = token.kind == Kind::Ident && !token.has(flag::UNCLOSED);
    is_name && {
        let name = text.source.name_text(token).to_string();
        name.eq_ignore_ascii_case("none") || keywords::is_reserved(&name)
    }
}

/// css-counter-styles-3 §3: the styles that no rule can define again.
const PREDEFINED: [&str; 6] = [
    "decimal",
    "disc",
    "square",
    "circle",
    "disclosure-open",
    "disclosure-closed",
];

/// css-page-3 §4.3: a page's name, and one of its pseudo-classes. Chrome 159 takes no second one, no list and no `:blank`.
fn is_page<U: Unit>(text: Text<'_, U>, prelude: &Span) -> bool {
    let tokens = &text.tokens[prelude.start as usize..prelude.end as usize];
    let pseudo = match tokens {
        [name, rest @ ..] if name.kind == Kind::Ident => rest,
        tokens => tokens,
    };
    match pseudo {
        [] => true,
        [colon, class] => {
            let is = |name: &&str| text.source.is(*class, name);
            colon.kind == Kind::Colon
                && class.kind == Kind::Ident
                && ["first", "left", "right"].iter().any(is)
        }
        _ => false,
    }
}

/// css-mixins-1 §2: a name, which Chrome 159 lets begin without dashes, and parameters, which it does not.
fn is_function<U: Unit>(text: Text<'_, U>, prelude: &Span) -> bool {
    let name = text.get(prelude.start).filter(|_| !prelude.is_empty());
    let Some(name) = name.filter(|t| t.kind == Kind::Function) else {
        return false;
    };
    let end = name.link.min(text.end());
    let mut at = text.skip_spaces(prelude.start + 1);
    while at < end {
        let parameter = text.tokens[at as usize];
        if parameter.kind != Kind::Ident || !text.is_custom(parameter) {
            return false;
        }
        at = text.skip_spaces(text.find(at..end, |kind| kind == Kind::Comma) + 1);
    }
    true
}

/// css-page-3 §5 Page-Margin Boxes.
const MARGINS: [&str; 16] = [
    "top-left-corner",
    "top-left",
    "top-center",
    "top-right",
    "top-right-corner",
    "bottom-left-corner",
    "bottom-left",
    "bottom-center",
    "bottom-right",
    "bottom-right-corner",
    "left-top",
    "left-middle",
    "left-bottom",
    "right-top",
    "right-middle",
    "right-bottom",
];

/// css-fonts-4 §6.9.1 Basic syntax of @font-feature-values.
const FEATURES: [&str; 6] = [
    "styleset",
    "stylistic",
    "character-variant",
    "swash",
    "ornaments",
    "annotation",
];
