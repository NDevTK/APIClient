//! selectors-4 §17.3 Match a Selector Against an Element. A selector is followed from its subject to the left. The lists in one, and
//! the elements that `:has()` and `:nth-child()` look through, stand in a row of frames, and the machine rests at any part.
//!
//! Residual. Not covered: `:host`, `::slotted()` and `::part()`, and a tree scope other than the element's own. The next diff builds:
//! matching for the rules of a shadow tree, its host featureless. Absence shows as: a shadow tree's host without the styles its
//! sheet gives `:host`.

use crate::pseudo::State;
use crate::selector::{Attribute, Combinator, Complex, ListId, Prefix, Selectors, Simple, Test};
use crate::unit::{is_space, lower};
use renderer_base::hash::Seeded;
use renderer_base::{Text, Work};
use renderer_content::store::Name;
use renderer_dom::{Kind, Node, QName, Tree, node};
use renderer_heap::{Derived, Heap, Mem, Ref, Value};
use renderer_js::store::Store;
use renderer_js::text;
use std::collections::HashMap;
use std::sync::Arc;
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
}

/// What the machine reads, the same at each step.
#[derive(Clone, Copy)]
pub struct Matching<'a> {
    pub store: &'a Store,
    pub mem: &'a Mem,
    pub selectors: &'a Selectors,
    pub elements: &'a dyn Elements,
    /// selectors-4 §3.3 Scoped Selectors: what `:scope` is, none for the root element.
    pub scope: Ref<Node>,
    /// The document is one of HTML, and in quirks mode.
    pub html: bool,
    pub quirks: bool,
}

/// What of an element selectors ask first.
#[derive(Clone)]
struct Facts {
    name: QName,
    id: Option<Name>,
    classes: Arc<[Name]>,
}

/// What was found out about a tree, good until it changes.
pub struct Memo {
    facts: Derived<Node, Facts>,
    /// Class lists by the text of the attribute.
    lists: HashMap<Text, Arc<[Name]>, Seeded>,
    places: HashMap<(Ref<Node>, bool, bool), u32, Seeded>,
    has: HashMap<(ListId, Ref<Node>), bool, Seeded>,
    id: QName,
}

impl Memo {
    /// That of a document. The numbers of lists in it are those of one `Selectors`.
    pub fn new(heap: &Arc<Heap>, store: &Store) -> Memo {
        Memo {
            facts: Derived::new(heap),
            lists: HashMap::default(),
            places: HashMap::default(),
            has: HashMap::default(),
            id: QName::plain(store.name("id")),
        }
    }

    /// The children, the attributes or the text of the nodes changed.
    pub fn changed(&mut self, nodes: &[Ref<Node>]) {
        for r in nodes {
            self.facts.remove(*r);
        }
        self.places.clear();
        self.has.clear();
    }

    fn facts(&mut self, of: Matching<'_>, r: Ref<Node>) -> &Facts {
        let (lists, facts, id) = (&mut self.lists, &mut self.facts, self.id);
        facts.entry(r, || {
            let attributes = node::attributes(of.mem, r);
            let find = |name| renderer_dom::Attributes::find(of.mem, attributes, name);
            let id = find(id).filter(|v| text::len(of.store, of.mem, *v) > 0);
            Facts {
                name: of.mem.get(r).name(),
                id: id.map(|v| of.name(&text::units(of.store, of.mem, v))),
                classes: find(QName::plain(Name::CLASS))
                    .map_or_else(Arc::default, |v| words(of, lists, v)),
            }
        })
    }

    /// The element's place among its siblings, or among those of its type, from 1; `last`: counted from the last.
    fn place(
        &mut self,
        of: Matching<'_>,
        r: Ref<Node>,
        last: bool,
        typed: bool,
        work: &mut Work,
    ) -> u32 {
        if let Some(place) = self.places.get(&(r, last, typed)) {
            return *place;
        }
        // All of them are counted at once, or a long list would be walked for each of its elements.
        let mut counts: HashMap<Option<QName>, u32, Seeded> = HashMap::default();
        let ahead = |r: Ref<Node>| if last { of.next(r) } else { of.previous(r) };
        let mut at = Some(r);
        while let Some(before) = at.and_then(ahead) {
            at = Some(before);
        }
        while let Some(r) = at {
            let name = typed.then(|| of.mem.get(r).name());
            let count = counts.entry(name).or_default();
            *count += 1;
            self.places.insert((r, last, typed), *count);
            at = if last { of.previous(r) } else { of.next(r) };
            work.charge(1);
        }
        self.places[&(r, last, typed)]
    }
}

/// The class list of the attribute's value.
fn words(
    of: Matching<'_>,
    lists: &mut HashMap<Text, Arc<[Name]>, Seeded>,
    v: Value,
) -> Arc<[Name]> {
    let units = text::units(of.store, of.mem, v);
    let text = Text::from_units(&units);
    if let Some(list) = lists.get(&text) {
        return list.clone();
    }
    let words = units
        .split(|unit| is_space(*unit))
        .filter(|word| !word.is_empty());
    let list: Arc<[Name]> = words.map(|word| of.name(word)).collect();
    lists.insert(text, list.clone());
    list
}

impl Matching<'_> {
    /// An id or a class as it is compared.
    fn name(self, units: &[u16]) -> Name {
        if self.quirks && units.iter().any(|unit| lower(*unit) != *unit) {
            let units: Vec<u16> = units.iter().map(|unit| lower(*unit)).collect();
            return self.store.intern(Text::from_units(&units));
        }
        self.store.intern(Text::from_units(units))
    }

    fn element(self, r: Ref<Node>) -> Option<Ref<Node>> {
        r.some().filter(|r| self.mem.get(*r).is_a(Kind::Element))
    }

    fn parent(self, r: Ref<Node>) -> Option<Ref<Node>> {
        self.element(self.mem.get(r).parent())
    }

    fn sibling(self, r: Ref<Node>, step: impl Fn(&Node) -> Ref<Node>) -> Option<Ref<Node>> {
        let mut at = step(self.mem.get(r));
        while !at.is_none() && !self.mem.get(at).is_a(Kind::Element) {
            at = step(self.mem.get(at));
        }
        at.some()
    }

    fn previous(self, r: Ref<Node>) -> Option<Ref<Node>> {
        self.sibling(r, |node| node.previous())
    }

    fn next(self, r: Ref<Node>) -> Option<Ref<Node>> {
        self.sibling(r, |node| node.next())
    }

    fn first_child(self, r: Ref<Node>) -> Option<Ref<Node>> {
        let first = self.mem.get(r).first().some()?;
        self.element(first).or_else(|| self.next(first))
    }

    fn is_root(self, r: Ref<Node>) -> bool {
        let parent = self.mem.get(r).parent();
        !parent.is_none() && self.mem.get(parent).is_a(Kind::Document)
    }

    fn is_scope(self, r: Ref<Node>) -> bool {
        self.scope
            .some()
            .map_or_else(|| self.is_root(r), |scope| scope == r)
    }

    /// §13.2 :empty, as in Chrome 159, which counts whitespace.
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
        if element.is_in_html(self.store) {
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
        own == tag || self.html && !element.is_in_html(self.store) && self.is_folded(own, tag)
    }

    fn is_in(self, name: QName, space: &Prefix) -> bool {
        let is = |uri: Option<Name>| {
            name.uri(self.store).as_ref() == uri.map(|uri| self.store.text(uri))
        };
        match space {
            Prefix::Any | Prefix::Implied(None) => true,
            Prefix::None => is(None),
            Prefix::Implied(Some(uri)) | Prefix::Named { uri, .. } => is(Some(*uri)),
        }
    }

    /// §6 Attribute selectors.
    fn has_attribute(self, r: Ref<Node>, of: &Attribute) -> bool {
        let element = self.mem.get(r).name();
        let in_html = self.html && element.is_in_html(self.store);
        let mut all = renderer_dom::Attributes::all(self.mem, node::attributes(self.mem, r));
        all.any(|(name, value)| {
            let space = match &of.space {
                // §6.4: no namespace, and not the default one.
                Prefix::Implied(_) => &Prefix::None,
                space => space,
            };
            let own = name.local_name(self.store);
            let is = own == of.name || self.is_cased(element, own, [of.name, of.lower]);
            is && self.is_in(name, space)
                && self.has_value(value, of, of.insensitive || of.in_html && in_html)
        })
    }

    fn has_value(self, value: Value, of: &Attribute, folds: bool) -> bool {
        if of.test == Test::Exists {
            return true;
        }
        let own = text::units(self.store, self.mem, value);
        let fold = |unit: u16| if folds { lower(unit) } else { unit };
        let asked: Vec<u16> = of.value.units().map(fold).collect();
        let is = |own: &[u16]| {
            own.len() == asked.len() && own.iter().zip(&asked).all(|(a, b)| fold(*a) == *b)
        };
        let part = |from: usize| own.get(from..from + asked.len()).is_some_and(is);
        match of.test {
            Test::Exists => true,
            Test::Equals => is(&own),
            Test::Word => !asked.is_empty() && own.split(|unit| is_space(*unit)).any(is),
            Test::Dash => part(0) && own.get(asked.len()).is_none_or(|unit| *unit == 0x2D),
            // §6.2: an empty value is in none.
            _ if asked.is_empty() || asked.len() > own.len() => false,
            Test::Prefix => part(0),
            Test::Suffix => part(own.len() - asked.len()),
            Test::Substring => (0..=own.len() - asked.len()).any(part),
        }
    }

    fn parts_of(self, complex: u32) -> Complex {
        self.selectors.complexes[complex as usize]
    }
}

/// A list being tried on an element, one selector behind the other until one matches.
#[derive(Debug)]
struct Select {
    /// The selector being tried, and the end of the list, in `complexes`.
    complex: u32,
    end: u32,
    subject: Ref<Node>,
    /// The element whose `:has()` it is.
    anchor: Ref<Node>,
    /// The part that is next, and the element it is asked of.
    part: u32,
    at: Ref<Node>,
    /// Where to go on if the selector fails here: behind a descendant combinator with the parent of this element, and behind a
    /// subsequent-sibling one with the sibling before this one. The nearest that matches leaves most room for what stands to the left,
    /// so nothing before the last of each is tried again.
    above: Option<(u32, Ref<Node>)>,
    before: Option<(u32, Ref<Node>)>,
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
    Has(Has),
    Count(Count),
}

/// One question: whether an element matches a selector or a list. A plain value, which rests between any two parts.
#[derive(Debug)]
pub struct Matcher {
    frames: Vec<Frame>,
    /// What the frame that ended last found.
    found: Option<bool>,
}

impl Matcher {
    pub fn list(of: Matching<'_>, list: ListId, element: Ref<Node>) -> Matcher {
        let list = of.selectors.list(list);
        Matcher::new(of, list.start, list.end, element)
    }

    /// That of the selector `complex` alone.
    pub fn complex(of: Matching<'_>, complex: u32, element: Ref<Node>) -> Matcher {
        Matcher::new(of, complex, complex + 1, element)
    }

    fn new(of: Matching<'_>, start: u32, end: u32, element: Ref<Node>) -> Matcher {
        let mut matcher = Matcher {
            frames: Vec::new(),
            found: None,
        };
        matcher.select(of, (start, end), element, Ref::NONE);
        matcher
    }

    fn select(
        &mut self,
        of: Matching<'_>,
        (start, end): (u32, u32),
        subject: Ref<Node>,
        anchor: Ref<Node>,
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
                    let holds = match found {
                        Some(found) => found != matches!(part, Simple::Not(_)),
                        None => match select.part(of, memo, part, work) {
                            Asked::Is(holds) => holds,
                            Asked::List(list) => {
                                let (at, anchor) = (select.at, select.anchor);
                                let list = of.selectors.list(list);
                                self.select(of, (list.start, list.end), at, anchor);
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
                    } else if !select.again(of) {
                        self.end(false);
                    }
                }
                Frame::Has(has) => {
                    if found == Some(true) {
                        memo.has.insert((has.list, has.anchor), true);
                        self.end(true);
                        continue;
                    }
                    if has.next(of, memo) {
                        let list = of.selectors.list(has.list);
                        let (at, anchor) = (has.at, has.anchor);
                        self.select(of, (list.start, list.end), at, anchor);
                    } else {
                        memo.has.insert((has.list, has.anchor), false);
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
                    let at = count.at;
                    self.select(of, (list.start, list.end), at, Ref::NONE);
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

impl Select {
    fn part(&mut self, of: Matching<'_>, memo: &mut Memo, part: Simple, work: &mut Work) -> Asked {
        let r = self.at;
        let mut place = |last, typed| memo.place(of, r, last, typed, work);
        let holds = match part {
            Simple::Universal => true,
            Simple::Tag(tag) => {
                let name = memo.facts(of, r).name;
                name.local() == tag && name.is_html() || of.is_tag(name, tag)
            }
            Simple::CasedTag(tag) => {
                let name = memo.facts(of, r).name;
                of.is_cased(
                    name,
                    name.local_name(of.store),
                    of.selectors.cased[tag as usize],
                )
            }
            Simple::Space(space) => {
                let name = memo.facts(of, r).name;
                of.is_in(name, &of.selectors.spaces[space as usize])
            }
            Simple::Id(id) => memo.facts(of, r).id == Some(id),
            Simple::CasedId(id) => memo.facts(of, r).id == Some(of.selectors.cased[id as usize][1]),
            Simple::Class(class) => memo.facts(of, r).classes.contains(&class),
            Simple::CasedClass(class) => {
                let class = of.selectors.cased[class as usize][1];
                memo.facts(of, r).classes.contains(&class)
            }
            Simple::Attribute(at) => of.has_attribute(r, &of.selectors.attributes[at as usize]),
            Simple::State(State::FirstChild) => of.previous(r).is_none(),
            Simple::State(State::LastChild) => of.next(r).is_none(),
            Simple::State(State::OnlyChild) => of.previous(r).is_none() && of.next(r).is_none(),
            Simple::State(State::FirstOfType) => place(false, true) == 1,
            Simple::State(State::LastOfType) => place(true, true) == 1,
            Simple::State(State::OnlyOfType) => place(false, true) == 1 && place(true, true) == 1,
            Simple::State(State::Empty) => of.is_empty(r),
            Simple::State(State::Root) => of.is_root(r),
            Simple::State(State::Scope) | Simple::NestingRoot => of.is_scope(r),
            Simple::State(state) => of.elements.is(r, state),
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
                    return Asked::Is(nth.holds(place(nth.last, nth.typed)));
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
            Simple::Custom(state) => of.elements.has_state(r, state),
            Simple::Anchor => r == self.anchor,
            Simple::Combinator(combinator) => return Asked::Is(self.follow(of, combinator)),
            // There are no view transitions yet, and no element is one.
            Simple::TransitionType(_) | Simple::Element(..) | Simple::Unread(_) => false,
            Simple::Host | Simple::HostIs(_) | Simple::HostContext(_) => false,
        };
        Asked::Is(holds)
    }

    /// Goes to the first element that a combinator leads to.
    fn follow(&mut self, of: Matching<'_>, combinator: Combinator) -> bool {
        let to = match combinator {
            Combinator::Descendant | Combinator::Child => {
                // Every sibling has the same parent, so none of them does better.
                self.before = None;
                of.parent(self.at)
            }
            Combinator::NextSibling | Combinator::SubsequentSibling => of.previous(self.at),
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
    fn again(&mut self, of: Matching<'_>) -> bool {
        let next = |place: &mut Option<(u32, Ref<Node>)>, to: Option<Ref<Node>>| {
            *place = place.zip(to).map(|((part, _), to)| (part, to));
            *place
        };
        let before = self.before.and_then(|(_, at)| of.previous(at));
        let place = next(&mut self.before, before).or_else(|| {
            let above = self.above.and_then(|(_, at)| of.parent(at));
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
        if let Some(found) = memo.has.get(&(self.list, self.anchor)) {
            return Some(*found);
        }
        let mut around = of.parent(self.anchor).filter(|_| self.flat);
        while let Some(r) = around {
            match memo.has.get(&(self.list, r)) {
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
        let known = self.flat && at != anchor && memo.has.get(&(self.list, at)) == Some(&false);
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
