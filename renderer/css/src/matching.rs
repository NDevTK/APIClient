//! selectors-4 §17.3 Match a Selector Against an Element. A selector is followed from its subject to the left. The lists in one, and
//! the elements that `:has()` and `:nth-child()` look through, stand in a row of frames, and the machine rests at any part.
//!
//! For the rules of a shadow tree the tree stands on its host, which is featureless there (css-scoping-1 §3.2.1): nothing matches it but
//! `:host`, `:host()` and `:host-context()`. What `::slotted()` and `::part()` ask is in `resolver`.

use crate::effects::Layer;
use crate::memo::{Chain, ChainId, Memo};
use crate::pseudo::State;
use crate::selector::{Attribute, Combinator, Complex, ListId, Prefix, Selectors, Simple, Test};
use crate::unit::{is_space, lower};
use renderer_base::hash::Seeded;
use renderer_base::{Text, Work};
use renderer_content::store::Name;
use renderer_dom::{Attributes, Kind, Node, QName, Space, Tree, node};
use renderer_heap::{Mem, Ref, Value};
use renderer_js::object::Class;
use renderer_js::store::Store;
use renderer_js::{text, unknown};
use std::collections::HashMap;
use std::task::Poll;

/// What an element is beside its place in the tree, its name and its attributes: asked of who holds that.
pub trait Elements {
    fn is(&self, element: Ref<Node>, state: State) -> bool;

    /// HTML §3.2.6.2 The lang and xml:lang attributes: the language of the node, in lower case.
    fn language(&self, element: Ref<Node>) -> Text;

    /// HTML §3.2.6.4 The dir attribute: whether its directionality is `rtl`.
    fn is_rtl(&self, element: Ref<Node>) -> bool;

    /// HTML §4.13.7.2: whether the custom element has the state.
    fn has_state(&self, element: Ref<Node>, state: Name) -> bool;

    /// Whether an attribute's value that came from outside passes the test, as its example does or not: each path has an answer
    /// of its own. Nothing else is asked, and nobody who has only one path needs to answer.
    fn passes(&self, _test: &UnknownTest<'_>, example: bool) -> bool {
        example
    }

    /// The declarations of its `style` attribute with all the digits that a script gave them, where the attribute's text has fewer.
    fn exact_style(&self, _element: Ref<Node>) -> Option<Text> {
        None
    }

    /// What animations and transitions make of the element now, the strongest last. One for which it is another is a changed node.
    fn effects(&self, _element: Ref<Node>, _pseudo: Option<crate::pseudo::Element>) -> Vec<Layer> {
        Vec::new()
    }
}

/// A test of an unknown text.
pub struct UnknownTest<'a> {
    pub value: Value,
    pub test: Test,
    /// What it is held against. Where the case does not count it is in lower case.
    pub other: &'a [u16],
    pub folds: bool,
}

/// What the machine reads, the same at each step.
#[derive(Clone, Copy)]
pub struct Matching<'a> {
    pub store: &'a Store,
    pub mem: &'a Mem,
    /// Those of the sheet with the number.
    pub selectors: &'a Selectors,
    pub sheet: u32,
    pub elements: &'a dyn Elements,
    /// The host of the shadow tree whose rules they are, or none.
    pub host: Ref<Node>,
    /// selectors-4 §3.3 Scoped Selectors: what `:scope` is, none for the root element.
    pub scope: Ref<Node>,
    /// The document is one of HTML, and in quirks mode.
    pub html: bool,
    pub quirks: bool,
}

impl Matching<'_> {
    /// An id or a class as it is compared.
    pub(crate) fn name(self, units: &[u16]) -> Name {
        if self.quirks && units.iter().any(|unit| lower(*unit) != *unit) {
            let units: Vec<u16> = units.iter().map(|unit| lower(*unit)).collect();
            return self.store.intern(Text::from_units(&units));
        }
        self.store.name_of(units)
    }

    /// The same of the text of an attribute.
    pub(crate) fn name_in(self, v: Value) -> Name {
        match self.quirks {
            true => self.name(&text::units(self.store, self.mem, v)),
            false => text::name(self.store, self.mem, v),
        }
    }

    pub(crate) fn element(self, r: Ref<Node>) -> Option<Ref<Node>> {
        r.some().filter(|r| self.mem.get(*r).is_a(Kind::Element))
    }

    /// Whether the units, which are an id or a class as it stands, are the name as it is compared.
    fn is_named(self, units: &[u16], name: Name) -> bool {
        let name = self.store.text(name);
        let fold = |unit: u16| if self.quirks { lower(unit) } else { unit };
        units.len() == name.len() && units.iter().map(|unit| fold(*unit)).eq(name.units())
    }

    /// The unknown whose text an attribute's value is, or the text itself.
    ///
    /// Residual. Not covered: a value that markup with units from outside gave, which goes by its example. The next diff builds: the
    /// parser's own unknown for such a value. Absence shows as: a selector whose match on such an element never forks.
    pub(crate) fn told(self, value: Value) -> Value {
        unknown::of_text(self.mem, value)
    }

    /// The units of a value, or those of the example, where they are `least` or more, and otherwise none.
    fn units(self, told: Value, least: usize) -> Vec<u16> {
        let v = unknown::example(self.mem, told).filter(|v| text::is_text(*v));
        let v = v.expect("a text of the DOM");
        if (text::len(self.store, self.mem, v) as usize) < least {
            return Vec::new();
        }
        text::units(self.store, self.mem, v)
    }

    /// The answer of the path where the value is not known, which the example had.
    fn passes(self, value: Value, test: Test, other: &[u16], folds: bool, example: bool) -> bool {
        if unknown::known(self.mem, value).is_some() {
            return example;
        }
        let test = UnknownTest {
            value,
            test,
            other,
            folds,
        };
        self.elements.passes(&test, example)
    }

    fn has_id(self, r: Ref<Node>, id: QName, name: Name) -> bool {
        let value = Attributes::find(self.mem, node::attributes(self.mem, r), id);
        value.is_some_and(|v| {
            if let Some(own) = self.named(v) {
                return own == name;
            }
            let v = self.told(v);
            let is = self.is_named(&self.units(v, self.store.text(name).len()), name);
            self.is_or_may(v, Test::Equals, name, is)
        })
    }

    fn has_class(self, r: Ref<Node>, name: Name) -> bool {
        let class = QName::plain(Name::CLASS);
        let value = Attributes::find(self.mem, node::attributes(self.mem, r), class);
        value.is_some_and(|v| {
            if let Some(words) = self.named(v) {
                return self.has_word(words, name);
            }
            let v = self.told(v);
            let units = self.units(v, self.store.text(name).len());
            let mut words = units.split(|unit| is_space(*unit));
            let is = words.any(|word| self.is_named(word, name));
            self.is_or_may(v, Test::Word, name, is)
        })
    }

    fn is_or_may(self, value: Value, test: Test, name: Name, example: bool) -> bool {
        if value.as_name().is_some() {
            return example;
        }
        let units: Vec<u16> = self.store.text(name).units().collect();
        self.passes(value, test, &units, self.quirks, example)
    }

    pub(crate) fn parent(self, r: Ref<Node>) -> Option<Ref<Node>> {
        self.element(self.mem.get(r).parent())
    }

    fn is_host(self, r: Ref<Node>) -> bool {
        self.host.some() == Some(r)
    }

    /// The element that a selector finds above this one: for the rules of a shadow tree its host is above the outermost.
    fn above(self, r: Ref<Node>) -> Option<Ref<Node>> {
        let parent = self.mem.get(r).parent().some()?;
        if self.is_host(r) {
            return None;
        }
        let of = self.mem.get(parent);
        let is_top = of.is(Class::ShadowRoot) && self.host.some() == Some(of.host());
        self.element(parent).or(is_top.then_some(self.host))
    }

    /// The element around this one, be it the host of its tree.
    fn around(self, r: Ref<Node>) -> Option<Ref<Node>> {
        let parent = self.mem.get(r).parent().some()?;
        let of = self.mem.get(parent);
        self.element(if of.is(Class::ShadowRoot) {
            of.host()
        } else {
            parent
        })
    }

    fn sibling(self, r: Ref<Node>, step: impl Fn(&Node) -> Ref<Node>) -> Option<Ref<Node>> {
        let mut at = step(self.mem.get(r));
        while !at.is_none() && !self.mem.get(at).is_a(Kind::Element) {
            at = step(self.mem.get(at));
        }
        at.some()
    }

    pub(crate) fn previous(self, r: Ref<Node>) -> Option<Ref<Node>> {
        self.sibling(r, |node| node.previous())
    }

    pub(crate) fn next(self, r: Ref<Node>) -> Option<Ref<Node>> {
        self.sibling(r, |node| node.next())
    }

    fn first_child(self, r: Ref<Node>) -> Option<Ref<Node>> {
        let first = self.mem.get(r).first().some()?;
        self.element(first).or_else(|| self.next(first))
    }

    pub(crate) fn is_root(self, r: Ref<Node>) -> bool {
        let parent = self.mem.get(r).parent();
        !parent.is_none() && self.mem.get(parent).is_a(Kind::Document)
    }

    fn is_scope(self, r: Ref<Node>) -> bool {
        self.scope
            .some()
            .map_or_else(|| self.is_root(r), |scope| scope == r)
    }

    /// §13.2 :empty, as in Chrome 159, which counts whitespace.
    /// Whether the element is in this state, but for those that say its place among siblings of its type.
    pub(crate) fn stands(self, r: Ref<Node>, state: Simple) -> bool {
        match state {
            Simple::State(State::FirstChild) => self.previous(r).is_none(),
            Simple::State(State::LastChild) => self.next(r).is_none(),
            Simple::State(State::OnlyChild) => self.previous(r).or_else(|| self.next(r)).is_none(),
            Simple::State(State::Empty) => self.is_empty(r),
            Simple::State(State::Root) => self.is_root(r),
            Simple::State(State::Scope) => self.is_scope(r),
            Simple::State(state) => self.elements.is(r, state),
            Simple::Custom(state) => self.elements.has_state(r, state),
            _ => unreachable!("a state"),
        }
    }

    fn is_empty(self, r: Ref<Node>) -> bool {
        node::children(self.mem, r).all(|child| match self.mem.get(child).kind() {
            Kind::Element => false,
            Kind::Text | Kind::CDataSection => {
                text::len(self.store, self.mem, self.mem.get(child).data()) == 0
            }
            _ => true,
        })
    }

    /// HTML §4.16.2 Case-sensitivity of selectors, of a name that has upper case letters. In an HTML document Chrome 159 finds a name
    /// of another namespace, whose own may have them, whatever the case of either.
    fn is_cased(self, element: QName, own: Name, [written, low]: [Name; 2]) -> bool {
        if !self.html {
            return own == written;
        }
        if element.is_html() {
            return own == low;
        }
        self.is_folded(own, low)
    }

    /// Whether a name in lower case is `low`, which is so.
    fn is_folded(self, own: Name, low: Name) -> bool {
        let (own, low) = (self.store.text(own), self.store.text(low));
        own.len() == low.len() && own.units().map(lower).eq(low.units())
    }

    fn is_tag(self, element: QName, tag: Name) -> bool {
        let own = element.local_name(self.store);
        own == tag || self.html && !element.is_html() && self.is_folded(own, tag)
    }

    fn is_in(self, name: QName, space: &Prefix) -> bool {
        let is = |uri: Option<Name>| name.is_of(self.store, uri);
        match space {
            Prefix::Any | Prefix::Implied(None) => true,
            Prefix::None => is(None),
            Prefix::Implied(Some(uri)) | Prefix::Named { uri, .. } => is(Some(*uri)),
        }
    }

    /// Whether an element's attribute has the name that a selector asks for.
    fn is_called(self, element: QName, name: QName, of: &Attribute) -> bool {
        if matches!(of.space, Prefix::Implied(_) | Prefix::None) && name.space() == Space::None {
            // §6.4: in no namespace, and not in the default one.
            let in_html = self.html && element.is_html();
            return name.local() == of.name
                || of.name != of.lower
                    && self.is_cased(element, name.local(), [of.name, of.lower])
                || self.html && !in_html && self.is_folded(name.local(), of.lower);
        }
        let own = name.local_name(self.store);
        let is = own == of.name || self.is_cased(element, own, [of.name, of.lower]);
        let space = match &of.space {
            Prefix::Implied(_) => &Prefix::None,
            space => space,
        };
        is && self.is_in(name, space)
    }

    /// Whether an attribute's value is compared without its case.
    fn folds(self, element: QName, of: &Attribute) -> bool {
        of.insensitive || of.in_html && self.html && element.is_html()
    }

    /// §6 Attribute selectors.
    fn has_attribute(self, r: Ref<Node>, of: &Attribute) -> bool {
        let element = self.mem.get(r).name();
        let folds = self.folds(element, of);
        let mut all = Attributes::all(self.mem, node::attributes(self.mem, r));
        all.any(|(name, value)| {
            self.is_called(element, name, of) && self.has_value(value, of, folds)
        })
    }

    /// Whether a selector of the list may match the element, by what can be read off it in one look: its tag, and those of its attributes
    /// whose value stands there as a name. False is the answer; behind true a `Matcher` finds it. No question of a path is asked.
    pub fn may(self, list: ListId, r: Ref<Node>) -> bool {
        let of = |complex: &Complex| {
            let parts = self.selectors.parts(*complex).iter();
            let mut subject = parts.take_while(|part| !matches!(part, Simple::Combinator(_)));
            subject.all(|part| self.may_be(r, *part))
        };
        self.is_host(r) || self.selectors.of(list).iter().any(of)
    }

    /// The first part of the subject of a selector that is alone in its list of which `has_key` can say who may match it. An id says most of an
    /// element, then a class, an attribute and a tag.
    pub fn key(self, list: ListId) -> Option<Simple> {
        let [complex] = self.selectors.of(list) else {
            return None;
        };
        let parts = self.selectors.parts(*complex).iter().copied();
        let subject = parts.take_while(|part| !matches!(part, Simple::Combinator(_)));
        let rank = |part: &Simple| match part {
            Simple::Id(_) if !self.quirks => Some(0),
            Simple::Class(_) if !self.quirks => Some(1),
            // A change of the attribute `style` is none of the tree.
            Simple::Attribute(at) => {
                let of = &self.selectors.attributes[*at as usize];
                let is_plain = matches!(of.space, Prefix::Implied(_) | Prefix::None);
                let is_style = self.store.text(of.lower).is("style");
                (is_plain && of.name == of.lower && !is_style).then_some(2)
            }
            Simple::Tag(_) => Some(3),
            _ => None,
        };
        let ranked = subject.filter_map(|part| Some((rank(&part)?, part)));
        ranked.min_by_key(|(rank, _)| *rank).map(|(_, part)| part)
    }

    /// The number of what `key` gave, the same in each selector that has it.
    pub fn number_of(self, key: Simple) -> u64 {
        let (sort, name) = match key {
            Simple::Id(name) => (0, name),
            Simple::Class(name) => (1, name),
            Simple::Attribute(at) => (2, self.selectors.attributes[at as usize].name),
            Simple::Tag(name) => (3, name),
            _ => unreachable!("a key"),
        };
        sort << 32 | u64::from(name.0)
    }

    /// Whether the element has a key, or may have it by an answer that is still to come.
    pub fn has_key(self, r: Ref<Node>, key: Simple) -> bool {
        let Simple::Attribute(at) = key else {
            return self.may_be(r, key);
        };
        let element = self.mem.get(r).name();
        let of = &self.selectors.attributes[at as usize];
        let mut all = Attributes::all(self.mem, node::attributes(self.mem, r));
        all.any(|(name, _)| self.is_called(element, name, of))
    }

    fn may_be(self, r: Ref<Node>, part: Simple) -> bool {
        let element = self.mem.get(r).name();
        let mut all = Attributes::all(self.mem, node::attributes(self.mem, r));
        let mut own = |name: Name| all.find(|own| own.0 == QName::plain(name)).map(|own| own.1);
        match part {
            Simple::Tag(tag) => {
                element.local() == tag && element.is_html() || self.is_tag(element, tag)
            }
            Simple::Id(id) => {
                own(Name::ID).is_some_and(|value| self.named(value).is_none_or(|is| is == id))
            }
            Simple::Class(class) => own(Name::CLASS).is_some_and(|value| {
                let words = self.named(value);
                words.is_none_or(|words| self.has_word(words, class))
            }),
            Simple::Attribute(at) => {
                let of = &self.selectors.attributes[at as usize];
                let is_whole = of.test == Test::Equals && !self.folds(element, of);
                all.any(|(name, value)| {
                    let whole = value.as_name().map(Name).filter(|_| is_whole);
                    whole.is_none_or(|whole| *self.store.text(whole) == of.value)
                        && self.is_called(element, name, of)
                })
            }
            _ => true,
        }
    }

    /// The name that the value of an id or a class is, where it stands there as one and is compared as it is.
    fn named(self, value: Value) -> Option<Name> {
        value.as_name().map(Name).filter(|_| !self.quirks)
    }

    /// Whether a name, read as words with spaces between them, has one that is another name.
    fn has_word(self, words: Name, name: Name) -> bool {
        match (self.store.text(words), self.store.text(name)) {
            (Text::Latin1(words), Text::Latin1(name)) => {
                let mut words = words.split(|unit| is_space(u16::from(*unit)));
                words.any(|word| *word == **name)
            }
            (Text::Units(words), name) => {
                let mut words = words.split(|unit| is_space(*unit));
                words.any(|word| word.len() == name.len() && name.units().eq(word.iter().copied()))
            }
            (Text::Latin1(_), Text::Units(_)) => false,
        }
    }

    fn has_value(self, value: Value, of: &Attribute, folds: bool) -> bool {
        if of.test == Test::Exists {
            return true;
        }
        let value = self.told(value);
        let own = self.units(value, 0);
        let fold = |unit: u16| if folds { lower(unit) } else { unit };
        let asked: Vec<u16> = of.value.units().map(fold).collect();
        let is = |own: &[u16]| {
            own.len() == asked.len() && own.iter().zip(&asked).all(|(a, b)| fold(*a) == *b)
        };
        let part = |from: usize| own.get(from..from + asked.len()).is_some_and(is);
        let found = match of.test {
            Test::Exists => true,
            Test::Equals => is(&own),
            Test::Dash => part(0) && own.get(asked.len()).is_none_or(|unit| *unit == 0x2D),
            // §6.1, §6.2: an empty value is in none, and one with a space is no word.
            _ if asked.is_empty() => return false,
            Test::Word if asked.iter().any(|unit| is_space(*unit)) => return false,
            Test::Word => own.split(|unit| is_space(*unit)).any(is),
            Test::Prefix => part(0),
            Test::Suffix => own.len() >= asked.len() && part(own.len() - asked.len()),
            Test::Substring => (0..=own.len().saturating_sub(asked.len())).any(part),
        };
        self.passes(value, of.test, &asked, folds, found)
    }

    fn parts_of(self, complex: u32) -> Complex {
        self.selectors.complexes[complex as usize]
    }
}

/// An element, with its chain once something was asked that the chain says.
#[derive(Clone, Copy, Debug)]
struct Here {
    element: Ref<Node>,
    chain: Option<ChainId>,
}

impl Here {
    fn at(element: Ref<Node>) -> Here {
        Here {
            element,
            chain: None,
        }
    }

    fn parent(self, of: Matching<'_>, memo: &Memo) -> Option<Here> {
        of.above(self.element).map(|element| Here {
            element,
            // The chain of a host is not one of the tree's.
            chain: self
                .chain
                .filter(|_| !of.is_host(element))
                .and_then(|chain| memo.get(chain).around),
        })
    }

    fn previous(self, of: Matching<'_>) -> Option<Here> {
        let previous = of
            .previous(self.element)
            .filter(|_| !of.is_host(self.element));
        previous.map(Here::at)
    }

    fn link<'m>(&mut self, of: Matching<'_>, memo: &'m mut Memo) -> &'m Chain {
        let chain = self.chain.unwrap_or_else(|| memo.chain(of, self.element));
        self.chain = Some(chain);
        memo.get(chain)
    }
}

/// A list being tried on an element, one selector behind the other until one matches.
#[derive(Debug)]
struct Select {
    /// The selector being tried, and the end of the list, in `complexes`.
    complex: u32,
    end: u32,
    subject: Here,
    /// The element whose `:has()` it is.
    anchor: Ref<Node>,
    /// It is the list of a `:host()` or a `:host-context()`, to which a host is an element like others.
    plain: bool,
    /// How a question is answered that goes beyond the element's chain: as it is, or as this for a selector that could match.
    assume: Option<bool>,
    /// The part that is next, and the element it is asked of.
    part: u32,
    at: Here,
    /// Where to go on if the selector fails here: behind a descendant combinator with the parent of this element, and behind a
    /// subsequent-sibling one with the sibling before this one. The nearest that matches leaves most room for what stands to the left,
    /// so nothing before the last of each is tried again.
    above: Option<(u32, Here)>,
    before: Option<(u32, Here)>,
}

/// `:has()` being looked for from its anchor: the elements that its list may match, one behind the other.
#[derive(Debug)]
struct Has {
    list: ListId,
    anchor: Ref<Node>,
    at: Ref<Node>,
    /// They are what is in the anchor, then its later siblings, and also what is in those.
    below: bool,
    beside: bool,
    deep: bool,
    /// It is past the anchor's own.
    aside: bool,
    /// Each selector is a compound anywhere in the anchor, so an answer for an element holds for what is in it too.
    flat: bool,
}

/// `:nth-child()` of a list: the siblings before and the element itself, counted if the list matches them.
#[derive(Debug)]
struct Count {
    nth: u32,
    list: ListId,
    at: Ref<Node>,
    count: u32,
}

#[derive(Debug)]
enum Frame {
    Select(Select),
    Places(Places),
    Has(Has),
    Count(Count),
    Context(Context),
}

/// `:host-context()`: the host and what is around it, one behind the other.
#[derive(Debug)]
struct Context {
    list: ListId,
    at: Option<Ref<Node>>,
}

/// One question: whether an element matches a selector or a list. A plain value, which rests between any two parts.
#[derive(Default, Debug)]
pub struct Matcher {
    frames: Vec<Frame>,
    /// What the frame that ended last found.
    found: Option<bool>,
}

/// Siblings being counted for `Memo::place`, all of them at once, or a long list would be walked for each of its elements. It answers
/// nothing itself: what asked for a place asks again.
#[derive(Debug)]
struct Places {
    at: Ref<Node>,
    last: bool,
    typed: bool,
    /// It is still on its way to the first of them.
    back: bool,
    counts: HashMap<Option<QName>, u32, Seeded>,
}

impl Places {
    /// Goes on by one sibling. False behind the last.
    fn next(&mut self, of: Matching<'_>, memo: &mut Memo) -> bool {
        let (before, behind) = match self.last {
            true => (of.next(self.at), of.previous(self.at)),
            false => (of.previous(self.at), of.next(self.at)),
        };
        if self.back
            && let Some(before) = before
        {
            self.at = before;
            return true;
        }
        self.back = false;
        let name = self.typed.then(|| of.mem.get(self.at).name());
        let count = self.counts.entry(name).or_default();
        *count += 1;
        memo.put_place(self.at, self.last, self.typed, *count);
        self.at = behind.unwrap_or(self.at);
        behind.is_some()
    }
}

impl Matcher {
    pub fn list(of: Matching<'_>, list: ListId, element: Ref<Node>) -> Matcher {
        let list = of.selectors.list(list);
        let mut matcher = Matcher::default();
        let element = Here::at(element);
        matcher.select(of, (list.start, list.end), element, Ref::NONE, None);
        matcher
    }

    /// The frame on top takes a host as it is.
    fn is_plain(&mut self) {
        if let Some(Frame::Select(select)) = self.frames.last_mut() {
            select.plain = true;
        }
    }

    /// Asks another question: whether the element matches the selector `complex` from its part `part` on, or, with `any`, whether some
    /// element of its chain could.
    pub fn ask(&mut self, complex: u32, part: u32, element: Ref<Node>, any: bool) {
        self.frames.clear();
        self.found = None;
        self.frames.push(Frame::Select(Select {
            complex,
            end: complex + 1,
            subject: Here::at(element),
            anchor: Ref::NONE,
            plain: false,
            assume: any.then_some(true),
            part,
            at: Here::at(element),
            above: None,
            before: None,
        }));
    }

    fn select(
        &mut self,
        of: Matching<'_>,
        (start, end): (u32, u32),
        subject: Here,
        anchor: Ref<Node>,
        assume: Option<bool>,
    ) {
        if start == end {
            self.found = Some(false);
            return;
        }
        self.frames.push(Frame::Select(Select {
            complex: start,
            end,
            subject,
            anchor,
            plain: false,
            assume,
            part: of.parts_of(start).start,
            at: subject,
            above: None,
            before: None,
        }));
    }

    pub fn step(&mut self, of: Matching<'_>, memo: &mut Memo, work: &mut Work) -> Poll<bool> {
        while !work.is_done() {
            work.charge(1);
            let found = self.found.take();
            let Some(frame) = self.frames.last_mut() else {
                return Poll::Ready(found.expect("an answer when nothing is asked"));
            };
            match frame {
                Frame::Select(select) => {
                    if select.part == of.parts_of(select.complex).end {
                        self.end(true);
                        continue;
                    }
                    let part = of.selectors.parts[select.part as usize];
                    let beyond = found.is_none() && part.asks_beyond(of, memo);
                    memo.beyond |= beyond;
                    if let Some(assume) = select.assume.filter(|_| beyond) {
                        // Behind a sibling nothing is known, and all of the rest is assumed.
                        if assume && !matches!(part, Simple::Combinator(_)) {
                            select.part += 1;
                        } else if assume || !select.again(of, memo) {
                            self.end(assume);
                        }
                        continue;
                    }
                    let holds = match found {
                        Some(found) => found != matches!(part, Simple::Not(_)),
                        None => match select.part(of, memo, part) {
                            Asked::Is(holds) => holds,
                            Asked::List(list) => {
                                let (at, anchor) = (select.at, select.anchor);
                                let negated = matches!(part, Simple::Not(_));
                                let assume = select.assume.map(|assume| assume != negated);
                                let is_plain = select.plain || matches!(part, Simple::HostIs(_));
                                let list = of.selectors.list(list);
                                self.select(of, (list.start, list.end), at, anchor, assume);
                                if is_plain {
                                    self.is_plain();
                                }
                                continue;
                            }
                            Asked::Frame(frame) => {
                                self.frames.push(frame);
                                continue;
                            }
                        },
                    };
                    if holds {
                        select.part += 1;
                    } else if !select.again(of, memo) {
                        self.end(false);
                    }
                }
                Frame::Context(context) => {
                    let at = match (found, context.at) {
                        (Some(true), _) => {
                            self.end(true);
                            continue;
                        }
                        (Some(false), Some(at)) => of.around(at),
                        (_, at) => at,
                    };
                    context.at = at;
                    let Some(at) = at else {
                        self.end(false);
                        continue;
                    };
                    let list = of.selectors.list(context.list);
                    self.select(of, (list.start, list.end), Here::at(at), Ref::NONE, None);
                    self.is_plain();
                }
                Frame::Places(places) => {
                    if !places.next(of, memo) {
                        self.frames.pop();
                    }
                }
                Frame::Has(has) => {
                    if found == Some(true) {
                        memo.has.insert((of.sheet, has.list, has.anchor), true);
                        self.end(true);
                        continue;
                    }
                    if has.next(of, memo) {
                        let list = of.selectors.list(has.list);
                        let (at, anchor) = (Here::at(has.at), has.anchor);
                        self.select(of, (list.start, list.end), at, anchor, None);
                    } else {
                        memo.has.insert((of.sheet, has.list, has.anchor), false);
                        self.end(false);
                    }
                }
                Frame::Count(count) => {
                    let nth = of.selectors.nths[count.nth as usize];
                    match found {
                        // The element itself, which is asked first, has to be one that is counted.
                        Some(false) if count.count == 0 => {
                            self.end(false);
                            continue;
                        }
                        Some(found) => {
                            count.count += u32::from(found);
                            let next = if nth.last {
                                of.next(count.at)
                            } else {
                                of.previous(count.at)
                            };
                            let Some(next) = next else {
                                let holds = nth.holds(count.count);
                                self.end(holds);
                                continue;
                            };
                            count.at = next;
                        }
                        None => {}
                    }
                    let list = of.selectors.list(count.list);
                    let at = Here::at(count.at);
                    self.select(of, (list.start, list.end), at, Ref::NONE, None);
                }
            }
        }
        Poll::Pending
    }

    fn end(&mut self, found: bool) {
        self.frames.pop();
        self.found = Some(found);
    }
}

/// What a part answers of an element, or what has to be answered first.
enum Asked {
    Is(bool),
    List(ListId),
    Frame(Frame),
}

impl Asked {
    /// First the siblings of `r` have to be counted.
    fn count(r: Ref<Node>, last: bool, typed: bool) -> Asked {
        Asked::Frame(Frame::Places(Places {
            at: r,
            last,
            typed,
            back: true,
            counts: HashMap::default(),
        }))
    }
}

impl Simple {
    /// Whether it asks of an element what its chain does not say.
    fn asks_beyond(self, of: Matching<'_>, memo: &Memo) -> bool {
        match self {
            Simple::State(State::Root) | Simple::Host => false,
            Simple::Attribute(at) => {
                let name = of.selectors.attributes[at as usize].lower;
                !memo.attributes.contains(&name)
            }
            Simple::Combinator(combinator) => {
                matches!(
                    combinator,
                    Combinator::NextSibling | Combinator::SubsequentSibling
                )
            }
            Simple::Universal | Simple::Tag(_) | Simple::CasedTag(_) | Simple::Space(_) => false,
            Simple::Id(_) | Simple::CasedId(_) | Simple::Class(_) | Simple::CasedClass(_) => false,
            Simple::Is(_)
            | Simple::Where(_)
            | Simple::WebkitAny(_)
            | Simple::Not(_)
            | Simple::Nesting(_) => false,
            _ => true,
        }
    }
}

impl Select {
    fn part(&mut self, of: Matching<'_>, memo: &mut Memo, part: Simple) -> Asked {
        let r = self.at.element;
        if of.is_host(r) && !self.plain {
            return match part {
                Simple::Host => Asked::Is(true),
                Simple::HostIs(list) => Asked::List(list),
                Simple::HostContext(list) => {
                    Asked::Frame(Frame::Context(Context { list, at: Some(r) }))
                }
                Simple::Is(list)
                | Simple::Where(list)
                | Simple::WebkitAny(list)
                | Simple::Nesting(list) => Asked::List(list),
                Simple::Combinator(combinator) => Asked::Is(self.follow(of, memo, combinator)),
                _ => Asked::Is(false),
            };
        }
        let holds = match part {
            Simple::Universal => true,
            Simple::Tag(tag) => {
                let name = of.mem.get(r).name();
                name.local() == tag && name.is_html() || of.is_tag(name, tag)
            }
            Simple::CasedTag(tag) => {
                let name = of.mem.get(r).name();
                of.is_cased(
                    name,
                    name.local_name(of.store),
                    of.selectors.cased[tag as usize],
                )
            }
            Simple::Space(space) => {
                of.is_in(of.mem.get(r).name(), &of.selectors.spaces[space as usize])
            }
            Simple::Id(_) | Simple::CasedId(_) => {
                let id = match part {
                    Simple::CasedId(id) => of.selectors.cased[id as usize][1],
                    Simple::Id(id) => id,
                    _ => unreachable!("one of the two"),
                };
                if memo.chained && !self.plain && !self.at.link(of, memo).open {
                    self.at.link(of, memo).id == Some(id)
                } else {
                    of.has_id(r, memo.id, id)
                }
            }
            Simple::Class(_) | Simple::CasedClass(_) => {
                let class = match part {
                    Simple::CasedClass(class) => of.selectors.cased[class as usize][1],
                    Simple::Class(class) => class,
                    _ => unreachable!("one of the two"),
                };
                if memo.chained && !self.plain && !self.at.link(of, memo).open {
                    self.at.link(of, memo).classes.contains(&class)
                } else {
                    of.has_class(r, class)
                }
            }
            Simple::Attribute(at) => of.has_attribute(r, &of.selectors.attributes[at as usize]),
            Simple::State(State::FirstOfType) => match memo.place(r, false, true) {
                Some(place) => place == 1,
                None => return Asked::count(r, false, true),
            },
            Simple::State(State::LastOfType) => match memo.place(r, true, true) {
                Some(place) => place == 1,
                None => return Asked::count(r, true, true),
            },
            Simple::State(State::OnlyOfType) => {
                match (memo.place(r, false, true), memo.place(r, true, true)) {
                    (Some(first), Some(last)) => first == 1 && last == 1,
                    (None, _) => return Asked::count(r, false, true),
                    (_, None) => return Asked::count(r, true, true),
                }
            }
            Simple::NestingRoot => of.is_scope(r),
            Simple::State(_) | Simple::Custom(_) => of.stands(r, part),
            Simple::Is(list)
            | Simple::Where(list)
            | Simple::WebkitAny(list)
            | Simple::Not(list)
            | Simple::Nesting(list) => {
                return Asked::List(list);
            }
            Simple::Has(list) => {
                let has = Has::new(of, list, r);
                match has.known(of, memo) {
                    Some(found) => found,
                    None => return Asked::Frame(Frame::Has(has)),
                }
            }
            Simple::Nth(at) => {
                let nth = of.selectors.nths[at as usize];
                let Some(list) = nth.of else {
                    return match memo.place(r, nth.last, nth.typed) {
                        Some(place) => Asked::Is(nth.holds(place)),
                        None => Asked::count(r, nth.last, nth.typed),
                    };
                };
                return Asked::Frame(Frame::Count(Count {
                    nth: at,
                    list,
                    at: r,
                    count: 0,
                }));
            }
            Simple::Lang(range) => {
                let own = of.elements.language(r);
                let range = of.store.text(range);
                let begins = range.units().map(lower).eq(own.units().take(range.len()));
                begins && own.unit(range.len()).is_none_or(|unit| unit == 0x2D)
            }
            Simple::Dir(dir) => {
                let is = |text: &str| {
                    of.store
                        .text(dir)
                        .units()
                        .map(lower)
                        .eq(text.encode_utf16())
                };
                let rtl = of.elements.is_rtl(r);
                is("rtl") && rtl || is("ltr") && !rtl
            }
            Simple::Anchor => r == self.anchor,
            Simple::Combinator(combinator) => return Asked::Is(self.follow(of, memo, combinator)),
            // There are no view transitions yet, and no element is one.
            Simple::TransitionType(_) | Simple::Element(..) | Simple::Unread(_) => false,
            Simple::Host | Simple::HostIs(_) | Simple::HostContext(_) => false,
        };
        Asked::Is(holds)
    }

    /// Goes to the first element that a combinator leads to.
    fn follow(&mut self, of: Matching<'_>, memo: &Memo, combinator: Combinator) -> bool {
        let to = match combinator {
            Combinator::Descendant | Combinator::Child => {
                // Every sibling has the same parent, so none of them does better.
                self.before = None;
                self.at.parent(of, memo)
            }
            Combinator::NextSibling | Combinator::SubsequentSibling => self.at.previous(of),
            Combinator::Pseudo => None,
        };
        let Some(to) = to else {
            return false;
        };
        match combinator {
            Combinator::Descendant => self.above = Some((self.part + 1, to)),
            Combinator::SubsequentSibling => self.before = Some((self.part + 1, to)),
            _ => {}
        }
        self.at = to;
        true
    }

    /// Finds where to go on after a part did not hold. False if no selector of the list is left.
    fn again(&mut self, of: Matching<'_>, memo: &Memo) -> bool {
        let next = |place: &mut Option<(u32, Here)>, to: Option<Here>| {
            *place = place.zip(to).map(|((part, _), to)| (part, to));
            *place
        };
        let before = self.before.and_then(|(_, at)| at.previous(of));
        let place = next(&mut self.before, before).or_else(|| {
            let above = self.above.and_then(|(_, at)| at.parent(of, memo));
            next(&mut self.above, above)
        });
        if let Some((part, at)) = place {
            (self.part, self.at) = (part, at);
            return true;
        }
        self.complex += 1;
        if self.complex == self.end {
            return false;
        }
        (self.part, self.at) = (of.parts_of(self.complex).start, self.subject);
        true
    }
}

impl Has {
    fn new(of: Matching<'_>, list: ListId, anchor: Ref<Node>) -> Has {
        let mut has = Has {
            list,
            anchor,
            at: anchor,
            below: false,
            beside: false,
            deep: false,
            aside: false,
            flat: true,
        };
        for complex in of.selectors.of(list) {
            let [rest @ .., Simple::Combinator(first), Simple::Anchor] =
                of.selectors.parts(*complex)
            else {
                unreachable!("a relative selector stands on its anchor");
            };
            let goes_in = |c: &Combinator| matches!(c, Combinator::Descendant | Combinator::Child);
            let inside = |part: &Simple| matches!(part, Simple::Combinator(c) if goes_in(c));
            if goes_in(first) {
                has.below = true;
            } else {
                has.beside = true;
                has.deep |= rest.iter().any(inside);
            }
            let compound = !rest
                .iter()
                .any(|part| matches!(part, Simple::Combinator(_)));
            has.flat &= compound && *first == Combinator::Descendant;
        }
        has
    }

    /// The answer, if one that was found for an element around has it.
    fn known(&self, of: Matching<'_>, memo: &Memo) -> Option<bool> {
        if let Some(found) = memo.has.get(&(of.sheet, self.list, self.anchor)) {
            return Some(*found);
        }
        let mut around = of.parent(self.anchor).filter(|_| self.flat);
        while let Some(r) = around {
            match memo.has.get(&(of.sheet, self.list, r)) {
                Some(false) => return Some(false),
                Some(true) => return None,
                None => around = of.parent(r),
            }
        }
        None
    }

    /// Goes to the next element that may match, in the order of the tree. False behind the last.
    fn next(&mut self, of: Matching<'_>, memo: &Memo) -> bool {
        let (mut at, anchor) = (self.at, self.anchor);
        let goes_in = if self.aside { self.deep } else { self.below };
        // Nothing in an element is looked at again that an answer for it has.
        let known =
            self.flat && at != anchor && memo.has.get(&(of.sheet, self.list, at)) == Some(&false);
        if let Some(first) = of.first_child(at).filter(|_| goes_in && !known) {
            self.at = first;
            return true;
        }
        let around = of.parent(anchor);
        loop {
            if at == anchor {
                if !self.beside {
                    return false;
                }
                self.aside = true;
            }
            if let Some(next) = of.next(at) {
                self.at = next;
                return true;
            }
            if at == anchor {
                return false;
            }
            match of.parent(at) {
                Some(parent) if !self.aside || Some(parent) != around => at = parent,
                _ => return false,
            }
        }
    }
}
