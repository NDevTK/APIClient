//! selectors-4 §17.1 Parse A Selector and §17.2 Parse A Relative Selector, over a text's tokens. It is a machine that rests at
//! any of them, with the open lists in a row, so that no page nests them deeper than its memory allows.

use crate::an_plus_b::an_plus_b;
use crate::parser::{Span, Text};
use crate::pseudo::{Argument, Element, State, group};
use crate::selector::{
    Attribute, Combinator, Complex, List, ListId, Namespaces, Nth, Prefix, Selectors, Simple,
    Specificity, Test,
};
use crate::token::{Kind, Token, flag};
use crate::unit::{Unit, lower};
use renderer_base::Work;
use renderer_content::store::{Name, Store};
use std::task::Poll;

/// §3.4 Relative Selectors: whether a selector may begin with a combinator, and what it then stands on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Relative {
    No,
    /// css-nesting-1 §3: the elements of the rule around, on which one stands as well that does not contain the nesting selector.
    Nested,
    /// The root of the scope that it is the end of.
    Scope,
    /// The element whose `:has()` it is, on which every one stands.
    Anchor,
}

/// What a list's selectors may be.
#[derive(Clone, Copy, Debug)]
struct Allowed {
    /// An invalid one is left out (§16.1).
    forgiving: bool,
    relative: Relative,
    /// There may be more than one.
    several: bool,
    pseudo_elements: bool,
    /// Compound selectors alone, also within `:is()` and `:not()` in one.
    compound: bool,
    /// `:has()`: not within another, however deep.
    has: bool,
    /// Pseudo-classes of these groups alone, behind a pseudo-element.
    groups: Option<u16>,
}

/// What a finished list becomes a part of.
#[derive(Clone, Copy, Debug)]
enum Role {
    /// The whole.
    Whole,
    Is,
    Where,
    WebkitAny,
    Not,
    Has,
    /// `:nth-child()`, whose row is made already.
    Of(u32),
    Host,
    HostContext,
    Element(Element),
}

/// A list being read.
#[derive(Debug)]
struct Open {
    role: Role,
    allowed: Allowed,
    /// The index of the token that ends it.
    end: u32,
    done: Vec<Complex>,
    /// The highest specificity of those that are done.
    most: Specificity,
    /// Where the selector being read begins, and its parts as far as they are read, from left to right.
    item: u32,
    parts: Vec<Simple>,
    /// Where the last compound begins in `parts`.
    compound: usize,
    specificity: Specificity,
    /// What stands before the next compound: whitespace, or a combinator.
    space: bool,
    combinator: Option<Combinator>,
    /// The last part is a `*` without a prefix.
    star: bool,
    /// The pseudo-element that the last compound begins with.
    behind: Option<Element>,
    /// css-nesting-1 §3.1: the selector being read, or a selector of the list, contains the nesting selector.
    nests: bool,
    any_nests: bool,
}

impl Open {
    fn new(role: Role, allowed: Allowed, item: u32, end: u32) -> Open {
        Open {
            role,
            allowed,
            end,
            done: Vec::new(),
            most: Specificity::default(),
            item,
            parts: Vec::new(),
            compound: 0,
            specificity: Specificity::default(),
            space: false,
            combinator: None,
            star: false,
            behind: None,
            nests: false,
            any_nests: false,
        }
    }

    /// Goes on with the selector behind the comma before `item`.
    fn next(&mut self, item: u32) {
        self.item = item;
        self.parts.clear();
        self.compound = 0;
        self.specificity = Specificity::default();
        self.space = false;
        self.combinator = None;
        self.star = false;
        self.behind = None;
        self.any_nests |= self.nests;
        self.nests = false;
    }

    /// Something stands behind a `*` without a prefix, which cssom-1 §Serializing Selectors then leaves out, and which adds nothing.
    fn drop_star(&mut self) {
        if std::mem::take(&mut self.star) {
            self.parts.pop();
        }
    }

    fn put(&mut self, simple: Simple, specificity: Specificity) {
        self.specificity = self.specificity.and(specificity);
        // Beside `:host` it does say something: `*` matches no featureless element (selectors-4 §3.2.1).
        let host = matches!(
            simple,
            Simple::Host | Simple::HostIs(_) | Simple::HostContext(_)
        );
        if !host {
            self.drop_star();
        }
        self.star = false;
        self.parts.push(simple);
    }

    /// What a pseudo-class at this place has to be in, or none if any may stand here.
    fn groups(&self) -> Option<u16> {
        self.behind.map(Element::groups).or(self.allowed.groups)
    }
}

/// What the lists are read with, the same at each step.
#[derive(Clone, Copy)]
pub struct Reading<'a> {
    pub store: &'a Store,
    pub namespaces: &'a Namespaces,
    /// The sheet is one of a document in quirks mode.
    pub quirks: bool,
    /// The list of the style rule around, which `&` names and relative selectors stand on.
    pub nesting: Option<ListId>,
}

/// The parser between two simple selectors: a plain value.
#[derive(Debug)]
pub struct SelectorParser {
    at: u32,
    open: Vec<Open>,
    /// The lengths of the rows of `Selectors` when it began, which an invalid list goes back to.
    before: [usize; 9],
}

/// The selector or the list being read is not valid.
struct Invalid;

impl SelectorParser {
    /// Reads the tokens of `span` as a list.
    pub fn new(
        span: Span,
        relative: Relative,
        pseudo_elements: bool,
        to: &Selectors,
    ) -> SelectorParser {
        let allowed = Allowed {
            forgiving: false,
            relative,
            several: true,
            pseudo_elements,
            compound: false,
            has: true,
            groups: None,
        };
        SelectorParser {
            at: span.start,
            open: vec![Open::new(Role::Whole, allowed, span.start, span.end)],
            before: to.lengths(),
        }
    }

    /// Goes on. Ready once the span is read: with the number of its list, or with none if it is not valid.
    pub fn step<U: Unit>(
        &mut self,
        text: Text<'_, U>,
        reading: Reading<'_>,
        to: &mut Selectors,
        work: &mut Work,
    ) -> Poll<Option<ListId>> {
        while !work.is_done() {
            let from = self.at;
            let read = self.token(text, reading, to);
            work.charge(u64::from(1 + self.at.saturating_sub(from)));
            match read {
                Ok(None) => {}
                Ok(Some(list)) => return Poll::Ready(Some(list)),
                Err(Invalid) => {
                    if !self.leave_out(text, to) {
                        to.cut(self.before);
                        return Poll::Ready(None);
                    }
                }
            }
        }
        Poll::Pending
    }

    fn last(&mut self) -> &mut Open {
        self.open.last_mut().expect("an open list")
    }

    /// Takes the next token or simple selector, or ends the list, and answers its number if it is the whole.
    fn token<U: Unit>(
        &mut self,
        text: Text<'_, U>,
        reading: Reading<'_>,
        to: &mut Selectors,
    ) -> Result<Option<ListId>, Invalid> {
        let at = self.at;
        let open = self.open.last_mut().expect("an open list");
        if at >= open.end {
            open.finish(reading, to, true)?;
            return Ok(self.close(to));
        }
        let token = text.tokens[at as usize];
        let combinator =
            |c| (token.kind == Kind::Delim && text.source.is_delim(token, c)).then_some(());
        let combinator = combinator(b'>')
            .map(|()| Combinator::Child)
            .or(combinator(b'+').map(|()| Combinator::NextSibling))
            .or(combinator(b'~').map(|()| Combinator::SubsequentSibling));
        if token.kind == Kind::Whitespace {
            open.space = true;
            self.at += 1;
        } else if token.kind == Kind::Comma {
            if !open.allowed.several {
                return Err(Invalid);
            }
            open.finish(reading, to, false)?;
            self.at += 1;
            open.next(self.at);
        } else if let Some(combinator) = combinator {
            let leads = open.parts.is_empty() && open.allowed.relative == Relative::No;
            if open.combinator.is_some() || leads || open.allowed.compound {
                return Err(Invalid);
            }
            open.combinator = Some(combinator);
            self.at += 1;
        } else {
            open.join()?;
            self.simple(text, reading, to, token)?;
        }
        Ok(None)
    }

    /// Ends the innermost list, whose selectors are all done.
    fn close(&mut self, to: &mut Selectors) -> Option<ListId> {
        let open = self.open.pop().expect("an open list");
        debug_assert!(
            open.allowed.forgiving || !open.done.is_empty(),
            "an empty item is not valid"
        );
        let start = to.complexes.len() as u32;
        to.complexes.extend(&open.done);
        let list = ListId(to.lists.len() as u32);
        to.lists.push(List {
            start,
            end: to.complexes.len() as u32,
            specificity: open.most,
        });
        self.at = open.end + 1;
        let own = open.most;
        let (simple, specificity) = match open.role {
            Role::Whole => return Some(list),
            Role::Is => (Simple::Is(list), own),
            Role::Where => (Simple::Where(list), Specificity::default()),
            Role::WebkitAny => (Simple::WebkitAny(list), Specificity::CLASS),
            Role::Not => (Simple::Not(list), own),
            Role::Has => (Simple::Has(list), own),
            Role::Of(nth) => {
                to.nths[nth as usize].of = Some(list);
                (Simple::Nth(nth), own.and(Specificity::CLASS))
            }
            Role::Host => (Simple::HostIs(list), own.and(Specificity::CLASS)),
            Role::HostContext => (Simple::HostContext(list), own.and(Specificity::CLASS)),
            Role::Element(element) => (Simple::Element(element, list.0), own.and(Specificity::TAG)),
        };
        let around = self.last();
        around.nests |= open.any_nests || open.nests;
        around.put(simple, specificity);
        None
    }

    /// Leaves the selector out that is not valid, up to the innermost list that forgives it. False where none does.
    fn leave_out<U: Unit>(&mut self, text: Text<'_, U>, to: &mut Selectors) -> bool {
        while let Some(open) = self.open.last_mut() {
            if !open.allowed.forgiving {
                self.open.pop();
                continue;
            }
            let behind = text.find(open.item..open.end, |kind| kind == Kind::Comma);
            let item = text.trimmed(open.item..behind);
            // Chrome 159 keeps none among compound selectors.
            let kept = (!open.allowed.compound)
                .then(|| names_context(text, item.clone()))
                .flatten();
            if let Some(nests) = kept {
                let (first, last) = (item.start as usize, item.end as usize - 1);
                let units = text.tokens[first].start as usize..text.tokens[last].end as usize;
                let start = to.parts.len() as u32;
                to.parts.push(Simple::Unread(to.unread.len() as u32));
                to.unread.push(U::text(&text.source.units[units]));
                open.done.push(Complex {
                    start,
                    end: start + 1,
                    specificity: Specificity::CLASS,
                });
                open.most = open.most.max(Specificity::CLASS);
                open.nests = nests;
            } else {
                open.nests = false;
            }
            // Behind the last one the list's end is read once more, for a selector that is not there.
            self.at = open.end.min(behind + 1);
            open.next(self.at);
            return true;
        }
        false
    }

    /// One simple selector, or the opening of the list in one.
    fn simple<U: Unit>(
        &mut self,
        text: Text<'_, U>,
        reading: Reading<'_>,
        to: &mut Selectors,
        token: Token,
    ) -> Result<(), Invalid> {
        let source = text.source;
        let at = self.at;
        let open = self.open.last_mut().expect("an open list");
        let name = |token| reading.store.intern(source.name_text(token));
        if token.kind == Kind::Colon {
            return self.pseudo(text, reading, to);
        }
        if open.groups().is_some() {
            return Err(Invalid);
        }
        match token.kind {
            Kind::Hash if token.has(flag::ID) => {
                let id = name(token);
                let cased = reading.quirks.then(|| to.put_cased(reading.store, id));
                let simple = cased.flatten().map_or(Simple::Id(id), Simple::CasedId);
                open.put(simple, Specificity::ID);
                self.at = at + 1;
            }
            Kind::Delim if source.is_delim(token, b'.') => {
                let class = text.get(at + 1).filter(|t| t.kind == Kind::Ident);
                let class = name(class.ok_or(Invalid)?);
                let cased = reading.quirks.then(|| to.put_cased(reading.store, class));
                let simple = cased
                    .flatten()
                    .map_or(Simple::Class(class), Simple::CasedClass);
                open.put(simple, Specificity::CLASS);
                self.at = at + 2;
            }
            Kind::Delim if source.is_delim(token, b'&') => {
                let own = |list| to.list(list).specificity;
                let specificity = reading.nesting.map(own).unwrap_or_default();
                open.put(nesting(reading), specificity);
                open.nests = true;
                self.at = at + 1;
            }
            Kind::OpenSquare => {
                let attribute = attribute(text, reading, at + 1..token.link.min(text.end()));
                open.put(
                    Simple::Attribute(to.attributes.len() as u32),
                    Specificity::CLASS,
                );
                to.attributes.push(attribute.ok_or(Invalid)?);
                self.at = text.behind(at);
            }
            Kind::Ident | Kind::Delim => {
                let (space, name, behind) = wq_name(text, reading, at).ok_or(Invalid)?;
                if open.parts.len() > open.compound {
                    return Err(Invalid);
                }
                let implied = matches!(space, Prefix::Implied(_));
                let nowhere = space == Prefix::Implied(None);
                if !nowhere && !(space == Prefix::Any && reading.namespaces.default.is_none()) {
                    open.parts.push(Simple::Space(to.spaces.len() as u32));
                    to.spaces.push(space);
                }
                match name {
                    None => {
                        open.put(Simple::Universal, Specificity::default());
                        open.star = implied || open.parts.len() == open.compound + 1;
                    }
                    Some(name) => {
                        let cased = to.put_cased(reading.store, name);
                        let simple = cased.map_or(Simple::Tag(name), Simple::CasedTag);
                        open.put(simple, Specificity::TAG);
                    }
                }
                self.at = behind;
            }
            _ => return Err(Invalid),
        }
        Ok(())
    }

    /// A pseudo-class or a pseudo-element, whose colon is next.
    fn pseudo<U: Unit>(
        &mut self,
        text: Text<'_, U>,
        reading: Reading<'_>,
        to: &mut Selectors,
    ) -> Result<(), Invalid> {
        let source = text.source;
        let second = text.get(self.at + 1).ok_or(Invalid)?;
        let doubled = second.kind == Kind::Colon;
        let at = self.at + 1 + u32::from(doubled);
        let token = text.get(at).ok_or(Invalid)?;
        let function = token.kind == Kind::Function;
        if !function && token.kind != Kind::Ident {
            return Err(Invalid);
        }
        let name: String = char::decode_utf16(source.name(token))
            .map(|c| c.map_or(char::REPLACEMENT_CHARACTER, |c| c.to_ascii_lowercase()))
            .collect();
        self.at = text.behind(at);
        let inside = at + 1..token.link.min(text.end());
        let element = Element::named(&name, function);
        if doubled || element.is_some_and(Element::is_legacy) {
            let element = element.filter(|_| !name.is_empty()).ok_or(Invalid)?;
            return self.pseudo_element(text, reading, to, element, &name, inside);
        }
        let open = self.last();
        let groups = open.groups();
        if !function {
            if name == "host" && groups.is_none() {
                open.put(Simple::Host, Specificity::CLASS);
                return Ok(());
            }
            let state = State::named(&name).ok_or(Invalid)?;
            if groups.is_some_and(|groups| !state.stands_in(groups)) {
                return Err(Invalid);
            }
            open.put(Simple::State(state), Specificity::CLASS);
            return Ok(());
        }
        let ident = || {
            let one = text.trimmed(inside.clone());
            let token = text
                .get(one.start)
                .filter(|t| one.len() == 1 && t.kind == Kind::Ident);
            token
                .map(|t| reading.store.intern(source.name_text(t)))
                .ok_or(Invalid)
        };
        // What an element may be asked by itself: these stand behind `::part()` and its like as well.
        let of_element = groups.is_none_or(|groups| groups & group::ELEMENT != 0);
        let simple = match name.as_str() {
            "lang" if of_element => Simple::Lang(ident()?),
            "dir" if of_element => Simple::Dir(ident()?),
            "state" if of_element => Simple::Custom(ident()?),
            "active-view-transition-type" if of_element => {
                let names = names(text, reading.store, inside, Some(Kind::Comma)).ok_or(Invalid)?;
                Simple::TransitionType(to.put_names(names))
            }
            "nth-child" | "nth-last-child" | "nth-of-type" | "nth-last-of-type"
                if groups.is_none() =>
            {
                return self.nth(text, to, &name, inside);
            }
            _ => return self.logical(&name, inside, groups),
        };
        self.last().put(simple, Specificity::CLASS);
        Ok(())
    }

    /// A pseudo-class whose argument is a list.
    fn logical(&mut self, name: &str, inside: Span, groups: Option<u16>) -> Result<(), Invalid> {
        let allowed = self.last().allowed;
        let within = Allowed {
            forgiving: false,
            relative: Relative::No,
            several: true,
            pseudo_elements: false,
            groups,
            ..allowed
        };
        let single = Allowed {
            several: false,
            compound: true,
            has: false,
            ..within
        };
        let forgiving = Allowed {
            forgiving: true,
            ..within
        };
        let compound = Allowed {
            compound: true,
            ..within
        };
        let relative = Allowed {
            relative: Relative::Anchor,
            has: false,
            ..within
        };
        let (role, allowed) = match name {
            _ if groups.is_some_and(|groups| groups & group::SCROLL_MARKER != 0) => {
                return Err(Invalid);
            }
            "is" => (Role::Is, forgiving),
            "where" => (Role::Where, forgiving),
            "not" => (Role::Not, within),
            _ if groups.is_some() => return Err(Invalid),
            "-webkit-any" => (Role::WebkitAny, compound),
            "has" if allowed.has && !allowed.compound => (Role::Has, relative),
            "host" => (Role::Host, single),
            "host-context" => (Role::HostContext, single),
            _ => return Err(Invalid),
        };
        self.enter(role, allowed, inside);
        Ok(())
    }

    fn enter(&mut self, role: Role, allowed: Allowed, inside: Span) {
        self.at = inside.start;
        self.open
            .push(Open::new(role, allowed, inside.start, inside.end));
    }

    fn nth<U: Unit>(
        &mut self,
        text: Text<'_, U>,
        to: &mut Selectors,
        name: &str,
        inside: Span,
    ) -> Result<(), Invalid> {
        let (step, offset, behind) =
            an_plus_b(text, text.skip_spaces(inside.start)).ok_or(Invalid)?;
        let nth = to.nths.len() as u32;
        let typed = name.ends_with("type");
        to.nths.push(Nth {
            step,
            offset,
            last: name.starts_with("nth-last"),
            typed,
            of: None,
        });
        let next = text.skip_spaces(behind);
        if next >= inside.end {
            self.last().put(Simple::Nth(nth), Specificity::CLASS);
            return Ok(());
        }
        // Chrome 159 takes `of` in lower case alone.
        let of = text.tokens[next as usize];
        let is_of = of.kind == Kind::Ident && text.source.name(of) == [0x6F, 0x66];
        if typed || !is_of || next == behind {
            return Err(Invalid);
        }
        // It takes a pseudo-element in the list where one may stand around it, which then matches nothing.
        let allowed = Allowed {
            forgiving: false,
            relative: Relative::No,
            several: true,
            compound: false,
            ..self.last().allowed
        };
        self.enter(Role::Of(nth), allowed, next + 1..inside.end);
        Ok(())
    }

    fn pseudo_element<U: Unit>(
        &mut self,
        text: Text<'_, U>,
        reading: Reading<'_>,
        to: &mut Selectors,
        element: Element,
        name: &str,
        inside: Span,
    ) -> Result<(), Invalid> {
        let source = text.source;
        let open = self.open.last_mut().expect("an open list");
        let fits = open.behind.is_none_or(|behind| behind.holds(element));
        if !open.allowed.pseudo_elements || !fits {
            return Err(Invalid);
        }
        let one = |inside: &Span| {
            let one = text.trimmed(inside.clone());
            text.get(one.start)
                .filter(|_| one.len() == 1)
                .ok_or(Invalid)
        };
        let argument = match element.argument() {
            Argument::None if element == Element::Webkit => reading.store.name(name).0,
            Argument::None => 0,
            Argument::Name => {
                let token = Some(one(&inside)?).filter(|t| t.kind == Kind::Ident);
                reading
                    .store
                    .intern(source.name_text(token.ok_or(Invalid)?))
                    .0
            }
            Argument::Select => {
                let token = one(&inside)?;
                if token.kind != Kind::Ident || !source.is(token, "select") {
                    return Err(Invalid);
                }
                reading.store.name("select").0
            }
            Argument::Side => {
                let token = one(&inside)?;
                let is_side = |side: &str| token.kind == Kind::Ident && source.is(token, side);
                if source.is_delim(token, b'*') {
                    reading.store.name("*").0
                } else if SIDES.iter().any(|side| is_side(side)) {
                    reading.store.intern(source.name_text(token)).0
                } else {
                    return Err(Invalid);
                }
            }
            Argument::Names => {
                let names = names(text, reading.store, inside, None).ok_or(Invalid)?;
                to.put_names(names)
            }
            Argument::Transition => {
                let names = transition_names(text, reading.store, inside).ok_or(Invalid)?;
                to.put_names(names)
            }
            argument @ (Argument::Compound | Argument::Compounds) => {
                let allowed = Allowed {
                    forgiving: false,
                    relative: Relative::No,
                    several: argument == Argument::Compounds,
                    pseudo_elements: false,
                    compound: true,
                    has: false,
                    groups: None,
                };
                open.originate(element);
                self.enter(Role::Element(element), allowed, inside);
                return Ok(());
            }
        };
        open.originate(element);
        // css-view-transitions-1 §3.3: `*` adds nothing.
        let any = element.argument() == Argument::Transition
            && *to.names[argument as usize] == [reading.store.name("*")];
        let specificity = if any {
            Specificity::default()
        } else {
            Specificity::TAG
        };
        open.put(Simple::Element(element, argument), specificity);
        Ok(())
    }
}

/// css-overflow-5 §`::scroll-button()`.
const SIDES: [&str; 8] = [
    "up",
    "down",
    "left",
    "right",
    "block-start",
    "block-end",
    "inline-start",
    "inline-end",
];

impl Open {
    /// Puts what stands between the compound before and the simple selector that is next.
    fn join(&mut self) -> Result<(), Invalid> {
        let first = self.parts.is_empty();
        let combinator = match self.combinator.take() {
            Some(combinator) => combinator,
            None if self.space && !first => Combinator::Descendant,
            None => {
                self.space = false;
                return Ok(());
            }
        };
        // Nothing stands behind a pseudo-element that has no structure of its own (§3.6.5).
        if self.behind.is_some() || self.allowed.compound {
            return Err(Invalid);
        }
        self.space = false;
        self.star = false;
        self.parts.push(Simple::Combinator(combinator));
        self.compound = self.parts.len();
        Ok(())
    }

    /// Begins the compound of a pseudo-element that originates from the one before.
    fn originate(&mut self, element: Element) {
        self.drop_star();
        self.parts.push(Simple::Combinator(Combinator::Pseudo));
        self.compound = self.parts.len();
        self.behind = Some(element);
    }

    /// Ends the selector being read and writes it down from right to left. `last`: the list ends with it.
    fn finish(
        &mut self,
        reading: Reading<'_>,
        to: &mut Selectors,
        last: bool,
    ) -> Result<(), Invalid> {
        if self.parts.is_empty() && self.combinator.is_none() {
            // An item left out before the end stands for nothing, and `:is()` is an empty list.
            return if last && self.allowed.forgiving {
                Ok(())
            } else {
                Err(Invalid)
            };
        }
        if self.combinator.is_some() {
            return Err(Invalid);
        }
        let start = to.parts.len() as u32;
        let logical = matches!(
            self.role,
            Role::Is | Role::Where | Role::Not | Role::WebkitAny
        );
        let mut end = self.parts.len();
        let mut subject = true;
        loop {
            let combinator = |part: &Simple| matches!(part, Simple::Combinator(_));
            let before = self.parts[..end].iter().rposition(combinator);
            let compound = &self.parts[before.map_or(0, |at| at + 1)..end];
            to.parts.extend(compound);
            // §5.3 and §4.2: the default namespace holds for a compound without a type selector as well, but for the subject's in a
            // logical combination.
            let typed = |part: &Simple| {
                matches!(
                    part,
                    Simple::Universal | Simple::Tag(_) | Simple::CasedTag(_) | Simple::Space(_)
                )
            };
            let element = |part: &Simple| matches!(part, Simple::Element(..));
            let exempt =
                compound.iter().any(|part| typed(part) || element(part)) || (subject && logical);
            if let Some(default) = reading
                .namespaces
                .default
                .filter(|_| !exempt && !compound.is_empty())
            {
                to.parts.push(Simple::Space(to.spaces.len() as u32));
                to.spaces.push(Prefix::Implied(Some(default)));
            }
            let Some(before) = before else {
                break;
            };
            subject &= self.parts[before] == Simple::Combinator(Combinator::Pseudo);
            to.parts.push(self.parts[before]);
            end = before;
        }
        // §3.4 Relative Selectors: one stands on what is around it, by the descendant combinator if it says none.
        let leads = matches!(self.parts[0], Simple::Combinator(c) if c != Combinator::Pseudo);
        let on = match self.allowed.relative {
            Relative::Nested if leads || !self.nests => {
                let own = reading.nesting.map(|list| to.list(list).specificity);
                self.specificity = self.specificity.and(own.unwrap_or_default());
                Some(nesting(reading))
            }
            Relative::Scope if leads => Some(Simple::Anchor),
            Relative::Anchor => Some(Simple::Anchor),
            _ => None,
        };
        if let Some(on) = on {
            if !leads {
                to.parts.push(Simple::Combinator(Combinator::Descendant));
            }
            to.parts.push(on);
        }
        self.done.push(Complex {
            start,
            end: to.parts.len() as u32,
            specificity: self.specificity,
        });
        self.most = self.most.max(self.specificity);
        Ok(())
    }
}

fn nesting(reading: Reading<'_>) -> Simple {
    reading.nesting.map_or(Simple::NestingRoot, Simple::Nesting)
}

impl State {
    fn stands_in(self, groups: u16) -> bool {
        self.groups() & groups & (group::MARKER - 1) != 0
    }
}

impl Selectors {
    fn put_names(&mut self, names: Vec<Name>) -> u32 {
        self.names.push(names.into());
        self.names.len() as u32 - 1
    }

    /// The name in `cased`, if it has upper case letters.
    fn put_cased(&mut self, store: &Store, name: Name) -> Option<u32> {
        let low = lowered(store, name);
        (low != name).then(|| {
            self.cased.push([name, low]);
            self.cased.len() as u32 - 1
        })
    }

    fn lengths(&self) -> [usize; 9] {
        [
            self.parts.len(),
            self.complexes.len(),
            self.lists.len(),
            self.attributes.len(),
            self.cased.len(),
            self.spaces.len(),
            self.nths.len(),
            self.names.len(),
            self.unread.len(),
        ]
    }

    fn cut(&mut self, to: [usize; 9]) {
        self.parts.truncate(to[0]);
        self.complexes.truncate(to[1]);
        self.lists.truncate(to[2]);
        self.attributes.truncate(to[3]);
        self.cased.truncate(to[4]);
        self.spaces.truncate(to[5]);
        self.nths.truncate(to[6]);
        self.names.truncate(to[7]);
        self.unread.truncate(to[8]);
    }
}

/// Whether an invalid item of a forgiving list is kept as it is written: css-nesting-1 §3.1 keeps one that contains the nesting selector,
/// and with it the selector around does. Chrome 159 keeps one with `:scope` as well (false), and counts either with the specificity of
/// a class, where selectors-4 §16.1 has zero.
fn names_context<U: Unit>(text: Text<'_, U>, item: Span) -> Option<bool> {
    let tokens = &text.tokens[item.start as usize..item.end as usize];
    let source = text.source;
    if tokens.iter().any(|t| source.is_delim(*t, b'&')) {
        return Some(true);
    }
    let is_scope = |pair: &[Token]| {
        let [colon, name] = [pair[0], pair[1]];
        colon.kind == Kind::Colon && name.kind == Kind::Ident && source.is(name, "scope")
    };
    tokens.windows(2).any(is_scope).then_some(false)
}

/// The name with its ASCII letters in lower case.
pub(crate) fn lowered(store: &Store, name: Name) -> Name {
    let text = store.text(name);
    if !text.units().any(|unit| lower(unit) != unit) {
        return name;
    }
    let units: Vec<u16> = text.units().map(lower).collect();
    store.intern(renderer_base::Text::from_units(&units))
}

/// `<wq-name>` or `<ns-prefix>? '*'` at `at`: its namespace, its name or none for `*`, and the index behind it.
fn wq_name<U: Unit>(
    text: Text<'_, U>,
    reading: Reading<'_>,
    at: u32,
) -> Option<(Prefix, Option<Name>, u32)> {
    let source = text.source;
    let is = |at: u32, c| text.get(at).is_some_and(|t| source.is_delim(t, c));
    let name = |at: u32| {
        let ident = text.get(at).filter(|t| t.kind == Kind::Ident);
        ident.map(|t| reading.store.intern(source.name_text(t)))
    };
    let part = |at: u32| name(at).map(Some).or(is(at, b'*').then_some(None));
    // `a|=b` in an attribute selector is a name and a matcher.
    let bar = |at: u32| is(at, b'|') && !is(at + 1, b'=');
    if bar(at) {
        return Some((Prefix::None, part(at + 1)?, at + 2));
    }
    let first = part(at)?;
    if !bar(at + 1) {
        return Some((Prefix::Implied(reading.namespaces.default), first, at + 1));
    }
    let second = part(at + 2)?;
    let Some(prefix) = first else {
        return Some((Prefix::Any, second, at + 3));
    };
    let declared = reading
        .namespaces
        .prefixes
        .iter()
        .rfind(|(name, _)| *name == prefix);
    let uri = declared?.1;
    Some((Prefix::Named { prefix, uri }, second, at + 3))
}

/// HTML §4.16.2 Case-sensitivity of selectors: the attributes whose values are.
const FOLDED: [&str; 46] = [
    "accept",
    "accept-charset",
    "align",
    "alink",
    "axis",
    "bgcolor",
    "charset",
    "checked",
    "clear",
    "codetype",
    "color",
    "compact",
    "declare",
    "defer",
    "dir",
    "direction",
    "disabled",
    "enctype",
    "face",
    "frame",
    "hreflang",
    "http-equiv",
    "lang",
    "language",
    "link",
    "media",
    "method",
    "multiple",
    "nohref",
    "noresize",
    "noshade",
    "nowrap",
    "readonly",
    "rel",
    "rev",
    "rules",
    "scope",
    "scrolling",
    "selected",
    "shape",
    "target",
    "text",
    "type",
    "valign",
    "valuetype",
    "vlink",
];

/// What stands between the brackets of an attribute selector (selectors-4 §6).
fn attribute<U: Unit>(text: Text<'_, U>, reading: Reading<'_>, inside: Span) -> Option<Attribute> {
    let source = text.source;
    let inside = text.trimmed(inside);
    let (space, name, behind) = wq_name(text, reading, inside.start)?;
    let name = name?;
    let lower = lowered(reading.store, name);
    let in_html = FOLDED.contains(&reading.store.text(lower).to_string().as_str());
    let mut attribute = Attribute {
        // §6.4: the default namespace is none of an attribute's.
        space: match space {
            Prefix::Implied(_) => Prefix::Implied(None),
            space => space,
        },
        name,
        lower,
        test: Test::Exists,
        value: renderer_base::Text::from(""),
        insensitive: false,
        in_html,
    };
    let mut at = text.skip_spaces(behind);
    if at >= inside.end {
        return Some(attribute);
    }
    let is = |at: u32, c| at < inside.end && source.is_delim(text.tokens[at as usize], c);
    let tests = [
        (b'~', Test::Word),
        (b'|', Test::Dash),
        (b'^', Test::Prefix),
        (b'$', Test::Suffix),
        (b'*', Test::Substring),
    ];
    attribute.test = Test::Equals;
    if let Some((_, test)) = tests.iter().find(|(c, _)| is(at, *c)) {
        attribute.test = *test;
        at += 1;
    }
    if !is(at, b'=') {
        return None;
    }
    at = text.skip_spaces(at + 1);
    let value = text.get(at).filter(|_| at < inside.end)?;
    attribute.value = match value.kind {
        Kind::Ident => source.name_text(value),
        Kind::String => renderer_base::Text::from_units(&source.text(value)),
        _ => return None,
    };
    at = text.skip_spaces(at + 1);
    if at < inside.end {
        // Chrome 159 has no modifier `s`.
        let modifier = text.tokens[at as usize];
        if modifier.kind != Kind::Ident || !source.is(modifier, "i") || at + 1 != inside.end {
            return None;
        }
        attribute.insensitive = true;
    }
    Some(attribute)
}

/// Idents with whitespace or commas between them, at least one.
fn names<U: Unit>(
    text: Text<'_, U>,
    store: &Store,
    inside: Span,
    between: Option<Kind>,
) -> Option<Vec<Name>> {
    let inside = text.trimmed(inside);
    let mut names = Vec::new();
    let mut at = inside.start;
    loop {
        let token = text
            .get(at)
            .filter(|t| at < inside.end && t.kind == Kind::Ident)?;
        names.push(store.intern(text.source.name_text(token)));
        at = text.skip_spaces(at + 1);
        if at >= inside.end {
            return Some(names);
        }
        if let Some(between) = between {
            text.get(at).filter(|t| t.kind == between)?;
            at = text.skip_spaces(at + 1);
        }
    }
}

/// css-view-transitions-2 §4.1: `<pt-name-selector> <pt-class-selector>? | <pt-class-selector>`, the name or `*` first.
fn transition_names<U: Unit>(text: Text<'_, U>, store: &Store, inside: Span) -> Option<Vec<Name>> {
    let source = text.source;
    let inside = text.trimmed(inside);
    let mut at = inside.start;
    let name = |at: u32| {
        let ident = text
            .get(at)
            .filter(|t| at < inside.end && t.kind == Kind::Ident)?;
        // css-values-4 §4.2: a custom ident is none of these.
        let wide = [
            "inherit",
            "initial",
            "unset",
            "revert",
            "revert-layer",
            "default",
        ];
        (!wide.iter().any(|w| source.is(ident, w))).then(|| store.intern(source.name_text(ident)))
    };
    let mut names = vec![store.name("*")];
    let star = text.get(at).is_some_and(|t| source.is_delim(t, b'*'));
    if star {
        at += 1;
    } else if let Some(name) = name(at) {
        names[0] = name;
        // Chrome 159 takes whitespace before a class, but not behind `*`.
        at = text.skip_spaces(at + 1);
    }
    while at < inside.end {
        text.get(at).filter(|t| source.is_delim(*t, b'.'))?;
        names.push(name(at + 1)?);
        at = text.skip_spaces(at + 2);
    }
    (at > inside.start).then_some(names)
}
