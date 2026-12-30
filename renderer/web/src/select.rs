//! DOM §1.3 "scope-match a selectors string", for §4.2.6 querySelector() and querySelectorAll() and §4.9 matches() and closest().
//!
//! An attribute's value from outside is matched as each path answers for it: what the path has no answer to goes by the examples, and
//! is asked at once behind the match, which is made again once there is one.
//!
//! Residual. Not covered: a rest inside one selector text and inside one element; and a selector text from outside that is no id of
//! the tree and no other id, which goes by its example. The next diffs build: a query as a record of the path; and the questions of
//! such a text once a page is found that hands one over. Absence shows as: a step that takes far longer than its work where `:has()`
//! looks through a million nodes; and a page that finds an element by a class name of its address in one world alone.

use crate::given::Given;
use crate::member::{Built, steps, thread};
use crate::state::States;
use crate::{animation, collection, exception, style};
use renderer_base::hash::Seeded;
use renderer_base::{Text, Work};
use renderer_content::code::Compare;
use renderer_css::effects::Layer;
use renderer_css::matching::{Elements, Matcher, Matching, UnknownTest};
use renderer_css::memo::Memo;
use renderer_css::parser;
use renderer_css::pseudo::{Element as Pseudo, State};
use renderer_css::selector::{ListId, Namespaces, Selectors, Simple, Test};
use renderer_css::selector_parser::{Reading, Relative, SelectorParser};
use renderer_css::token::Source;
use renderer_css::tokenizer::Tokens;
use renderer_css::unit::Unit;
use renderer_dom::keyed::{self, Asked};
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, QName, Tree, attributes, flag};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{B, Next, OWN, Step};
use renderer_js::object::Class;
use renderer_js::object::{ObjectValue, Row};
use renderer_js::store::{Name, Store};
use renderer_js::unknown::{self, Question};
use renderer_js::{pattern, questions, text};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::task::Poll;

pub const PARENT: &[Built] = &[
    steps("querySelector", 3, |s| query(s, false)),
    steps("querySelectorAll", 3, |s| query(s, true)),
];

pub const ELEMENT: &[Built] = &[
    steps("matches", 0, matches),
    steps("webkitMatchesSelector", 0, matches),
    steps("closest", 0, |s| {
        let this = s.object(B);
        let mem = &*s.mem;
        let around = std::iter::successors(Some(this), |r| mem.get(*r).parent().some());
        let around: Vec<_> = around.filter(|r| mem.get(*r).is_a(Kind::Element)).collect();
        let found = first(s, this, &around);
        found.map_or_else(|next| next, |r| Next::Return(crate::tree::or_null(r)))
    }),
];

fn matches(s: &mut Step<'_, '_>) -> Next {
    let this = s.object(B);
    let found = first(s, this, &[this]);
    found.map_or_else(
        |next| next,
        |r| Next::Return(Value::boolean(r.some().is_some())),
    )
}

/// The first of the elements that the text given matches, or none. An error is what the machine does before it knows.
fn first(s: &mut Step<'_, '_>, this: Ref<Node>, all: &[Ref<Node>]) -> Result<Ref<Node>, Next> {
    let Some(query) = asked(s, this)? else {
        return Ok(Ref::NONE);
    };
    let mut asking = Asking::new(s.interpreter.store, s.mem, &query, this);
    let found = asking.settled(|asking| all.iter().copied().find(|r| asking.matches(*r)))?;
    let charged = asking.charged;
    s.work.charge(charged);
    Ok(found.unwrap_or(Ref::NONE))
}

/// The selector text given as each path has it. None is one that finds nothing.
fn asked(s: &mut Step<'_, '_>, this: Ref<Node>) -> Result<Option<Arc<Query>>, Next> {
    let v = unknown::of_text(s.mem, s.given(0));
    let text = match unknown::known(s.mem, v) {
        Some(_) => None,
        None => match by_id(s.interpreter.store, s.mem, v, this).map_err(Next::Ask)? {
            Chosen::Id(id) => Some(id),
            Chosen::Nothing => return Ok(None),
            Chosen::Example => None,
        },
    };
    let units = unknown::example(s.mem, v).expect("a text has units");
    match read(s.interpreter, s.mem, units, text, this) {
        Ok(query) => Ok(Some(query)),
        Err(why) => Err(exception::next(s, "SyntaxError", &why)),
    }
}

/// What an unknown selector text is on a path.
enum Chosen {
    Id(Text),
    /// An id that no element has.
    Nothing,
    Example,
}

/// Whether the unknown text is an id that an element of the tree has, each of them asked for, or another one, as with
/// `document.querySelector(location.hash)`.
fn by_id(store: &Store, mem: &Mem, v: Value, this: Ref<Node>) -> Result<Chosen, Question> {
    let ask = |question: Question| {
        let likely = question.likely(store, mem).unwrap_or(false);
        questions::answers(store, mem, &[(question, likely)]).map(|answers| answers[0])
    };
    let is_plain = |id: &str| {
        let rest = id.strip_prefix('-').unwrap_or(id);
        rest.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
            && id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
    };
    let root = std::iter::successors(Some(this), |r| mem.get(*r).parent().some());
    let root = root.last().expect("it begins with one");
    let ids = std::iter::successors(Some(root), |at| {
        node::after(mem, root, *at).map(|next| next.0)
    });
    let mut ids: Vec<String> = ids
        .filter(|r| mem.get(*r).is_a(Kind::Element))
        .filter_map(|r| attributes::get(mem, r, QName::plain(store.name("id"))))
        .filter_map(|id| unknown::known(mem, id))
        .map(|id| text::whole(store, mem, id).to_string())
        .filter(|id| is_plain(id))
        .collect();
    let mut seen = HashSet::new();
    ids.retain(|id| seen.insert(id.clone()));
    let matches = |pattern: &str| Question::Match(pattern::ready(store, pattern, ""), v, 0);
    if !ids.is_empty() && ask(matches(&format!("^#(?:{})$", ids.join("|"))))? {
        for id in &ids {
            let id = format!("#{id}");
            let other = Value::name(store.name(&id).0);
            if ask(Question::Compare(Compare::StrictEqual, v, other))? {
                return Ok(Chosen::Id(Text::from(id.as_str())));
            }
        }
    }
    let is_id = ask(matches("^#(?:[A-Za-z_]|-[A-Za-z_])[A-Za-z0-9_-]*$"))?;
    Ok(if is_id {
        Chosen::Nothing
    } else {
        Chosen::Example
    })
}

/// A selector text that is read.
pub struct Query {
    selectors: Selectors,
    list: ListId,
}

/// The texts a thread read, by what they say and whether their document is in quirks mode: none for one that is no selector.
pub type Queries = HashMap<(Text, bool), Option<Arc<Query>>, Seeded>;

/// Texts kept. A page that makes more, by an id in each say, has them read again.
const KEPT: usize = 1 << 12;

/// The text `v`, or the one that stands for it, as the selectors it is, for a call on `this`, or the message of a SyntaxError.
fn read(
    interpreter: &mut Interpreter<'_>,
    mem: &Mem,
    v: Value,
    text: Option<Text>,
    this: Ref<Node>,
) -> Result<Arc<Query>, String> {
    let store = interpreter.store;
    let text = text.unwrap_or_else(|| text::whole(store, mem, v));
    if text.is_empty() {
        return Err("The provided selector is empty.".into());
    }
    let quirks = mem.get(mem.get(this).owner()).has(flag::QUIRKS);
    let queries = &mut thread(interpreter).queries;
    if queries.len() >= KEPT {
        queries.clear();
    }
    let query = queries
        .entry((text, quirks))
        .or_insert_with_key(|(text, _)| {
            let query = match text {
                Text::Latin1(units) => parse(store, units, quirks),
                Text::Units(units) => parse(store, units, quirks),
            };
            query.map(Arc::new)
        });
    match query {
        Some(query) => Ok(query.clone()),
        None => {
            let text = text::units(store, mem, v);
            let text = String::from_utf16_lossy(&text);
            Err(format!("'{text}' is not a valid selector."))
        }
    }
}

/// selectors-4 §17.1 Parse A Selector.
fn parse<U: Unit>(store: &Store, units: &[U], quirks: bool) -> Option<Query> {
    let mut tokens = Tokens::default();
    let read = tokens.step(units, &mut Work::new(u32::MAX));
    assert!(read, "a text of 2^32 units");
    let text = parser::Text {
        source: Source { units },
        tokens: &tokens.list,
    };
    let reading = Reading {
        store,
        namespaces: &Namespaces::default(),
        quirks,
        nesting: None,
    };
    let mut selectors = Selectors::default();
    let mut parser = SelectorParser::new(0..text.end(), Relative::No, true, &selectors);
    let list = loop {
        if let Poll::Ready(list) =
            parser.step(text, reading, &mut selectors, &mut Work::new(u32::MAX))
        {
            break list?;
        }
    };
    Some(Query { selectors, list })
}

/// What the elements are on this path: their states, and the answers for the unknown values that a match asked for.
pub struct Answers<'a> {
    pub states: States<'a>,
    /// What the path has no answer to yet, with the example's, by which the match went.
    asked: RefCell<Vec<(Question, bool)>>,
}

impl<'a> Answers<'a> {
    pub fn new(store: &'a Store, mem: &'a Mem) -> Answers<'a> {
        Answers {
            states: States { store, mem },
            asked: RefCell::default(),
        }
    }

    /// Whether the path has an answer to all that a match went by, or the question that is next.
    pub fn settled(&self) -> Result<(), Question> {
        let States { store, mem } = self.states;
        let asked = self.asked.take();
        // The path's answers to what was still open are the examples', or it is asked.
        questions::answers(store, mem, &asked).map(|_| ())
    }
}

impl Elements for Answers<'_> {
    fn exact_style(&self, element: Ref<Node>) -> Option<Text> {
        style::exactly(self.states.store, self.states.mem, element)
    }

    fn effects(&self, element: Ref<Node>, pseudo: Option<Pseudo>) -> Vec<Layer> {
        match pseudo {
            None => animation::effects(self.states.store, self.states.mem, element),
            Some(_) => Vec::new(),
        }
    }

    fn is(&self, element: Ref<Node>, state: State) -> bool {
        self.states.is(element, state)
    }

    fn language(&self, element: Ref<Node>) -> Text {
        self.states.language(element)
    }

    fn is_rtl(&self, element: Ref<Node>) -> bool {
        self.states.is_rtl(element)
    }

    fn has_state(&self, element: Ref<Node>, state: Name) -> bool {
        self.states.has_state(element, state)
    }

    fn passes(&self, of: &UnknownTest<'_>, example: bool) -> bool {
        let store = self.states.store;
        let question = question(store, of);
        if let Some(answer) = unknown::fixed(store, self.states.mem, question) {
            return answer;
        }
        let mut asked = self.asked.borrow_mut();
        if !asked.iter().any(|(other, _)| *other == question) {
            asked.push((question, example));
        }
        example
    }
}

/// selectors-4 §6.1, §6.2, §6.6 and §6.7: the test as a question about the text.
fn question(store: &Store, of: &UnknownTest<'_>) -> Question {
    if of.test == Test::Equals && !of.folds {
        let other = Value::name(store.intern(Text::from_units(of.other)).0);
        return Question::Compare(Compare::StrictEqual, of.value, other);
    }
    let unit = |unit: &u16| match u8::try_from(*unit) {
        Ok(letter) if of.folds && letter.is_ascii_lowercase() => {
            format!(
                "[{}{}]",
                char::from(letter),
                char::from(letter.to_ascii_uppercase())
            )
        }
        _ => format!("\\u{unit:04x}"),
    };
    let other: String = of.other.iter().map(unit).collect();
    let pattern = match of.test {
        Test::Exists => unreachable!("an attribute that is there has a value"),
        Test::Equals => format!("^{other}$"),
        Test::Word => format!("(?:^|[ \\t\\n\\f\\r]){other}(?:[ \\t\\n\\f\\r]|$)"),
        Test::Dash => format!("^{other}(?:-|$)"),
        Test::Prefix => format!("^{other}"),
        Test::Suffix => format!("{other}$"),
        Test::Substring => other,
    };
    Question::Match(pattern::ready(store, &pattern, ""), of.value, 0)
}

/// A query being asked of the elements of a tree that does not change meanwhile.
struct Asking<'a> {
    query: &'a Query,
    store: &'a Store,
    mem: &'a Mem,
    answers: Answers<'a>,
    /// The host of the shadow tree that is asked, or none.
    host: Ref<Node>,
    scope: Ref<Node>,
    html: bool,
    quirks: bool,
    memo: Memo,
    charged: u64,
}

impl<'a> Asking<'a> {
    fn new(store: &'a Store, mem: &'a Mem, query: &'a Query, this: Ref<Node>) -> Asking<'a> {
        let owner = mem.get(this).owner();
        let up = |r: &Ref<Node>| mem.get(*r).parent().some();
        let root = node::has_shadows(mem, owner)
            .then(|| std::iter::successors(Some(this), up).last())
            .flatten();
        let root = root.filter(|root| mem.get(*root).is(Class::ShadowRoot));
        Asking {
            host: root.map_or(Ref::NONE, |root| mem.get(root).host()),
            query,
            store,
            mem,
            answers: Answers::new(store, mem),
            // `:scope` is the element that is asked, and in a document its root.
            scope: if mem.get(this).is_a(Kind::Document) {
                Ref::NONE
            } else {
                this
            },
            html: node::is_html_document(mem, owner),
            quirks: mem.get(owner).has(flag::QUIRKS),
            memo: Memo::of_elements(mem.heap(), store),
            charged: 0,
        }
    }

    /// What `run` finds, if the path has an answer to all that it went by. An error is the question that is next.
    fn settled<R>(&mut self, run: impl FnOnce(&mut Self) -> R) -> Result<R, Next> {
        let found = run(self);
        self.answers.settled().map_err(Next::Ask)?;
        Ok(found)
    }

    fn matching(&self) -> Matching<'_> {
        Matching {
            store: self.store,
            mem: self.mem,
            selectors: &self.query.selectors,
            sheet: 0,
            elements: &self.answers,
            host: self.host,
            scope: self.scope,
            html: self.html,
            quirks: self.quirks,
        }
    }

    fn matches(&mut self, r: Ref<Node>) -> bool {
        self.charged += 1;
        // `matching` would hold the memo as well.
        let of = Matching {
            store: self.store,
            mem: self.mem,
            selectors: &self.query.selectors,
            sheet: 0,
            elements: &self.answers,
            host: self.host,
            scope: self.scope,
            html: self.html,
            quirks: self.quirks,
        };
        if !of.may(self.query.list, r) {
            return false;
        }
        let mut matcher = Matcher::list(of, self.query.list, r);
        loop {
            let mut work = Work::new(u32::MAX);
            let found = matcher.step(of, &mut self.memo, &mut work);
            self.charged += work.charged();
            if let Poll::Ready(found) = found {
                return found;
            }
        }
    }
}

/// Elements looked at in one step.
const PIECE: usize = 256;

/// The cells of `query`: the node that it reached or how many of a list it has done, what was found, and the elements that have the key.
const REACHED: usize = OWN;
const FOUND: usize = OWN + 1;
const HAVE: usize = OWN + 2;

/// Where `query` goes on: over all in the node, over the document for what has the key, and over these.
const WALKS: i32 = 1;
const GATHERS: i32 = 2;
const LISTED: i32 = 3;

/// querySelector ( selectors ), and with `all` querySelectorAll ( selectors ).
fn query(s: &mut Step<'_, '_>, all: bool) -> Next {
    let this = s.object(B);
    let query = match asked(s, this) {
        Ok(query) => query,
        Err(next) => return next,
    };
    if s.stage() == 0 {
        for cell in [FOUND, HAVE] {
            let none = Row::value(Row::of(s.mem, List::default()));
            s.set(cell, none);
        }
        let key = query.as_ref().and_then(|query| key(s, query, this));
        let asked = key.map(|(_, number)| keyed::ask(s.mem, this, number));
        return match asked {
            Some(Asked::Once) => s.give(REACHED, Value::object(this), GATHERS),
            Some(Asked::Again(_)) => s.give(REACHED, Value::int(0), LISTED),
            None | Some(Asked::Never) => s.give(REACHED, Value::object(this), WALKS),
        };
    }
    let Some(query) = query else {
        return match all {
            true => Next::Return(collection::of_nodes(
                s.interpreter,
                s.mem,
                this,
                List::default(),
            )),
            false => Next::Return(Value::NULL),
        };
    };
    if s.stage() == GATHERS {
        return gather(s, &query, this);
    }
    let listed = (s.stage() == LISTED).then(|| {
        let (_, number) = key(s, &query, this).expect("it was asked by one");
        let nodes = keyed::kept(s.mem, this, number);
        nodes.expect("the tree stays as it is while a query runs")
    });
    let reached = s.at(REACHED);
    let mut asking = Asking::new(s.interpreter.store, s.mem, &query, this);
    let piece = asking.settled(|asking| match listed {
        Some(nodes) => {
            let from = reached.as_int().expect("how many are done") as u32;
            let to = nodes.len().min(from + PIECE as u32);
            let own = (from..to).filter_map(|at| nodes.get(asking.mem, at));
            let mut found = own.map(Ref::of_number).filter(|r| asking.matches(*r));
            let found = found.by_ref().take(if all { PIECE } else { 1 }).collect();
            (Value::int(to as i32), found, to == nodes.len())
        }
        None => {
            let from = reached.as_object().expect("a node");
            let (at, found, done) = walk(asking, (this, from), !all, Asking::matches);
            (Value::object(at), found, done)
        }
    });
    let looked = if listed.is_some() { 1 } else { PIECE as u64 };
    let charged = asking.charged;
    let (at, found, done): (Value, Vec<Ref<Node>>, bool) = match piece {
        Ok(piece) => piece,
        Err(next) => return next,
    };
    s.work.charge(looked + charged);
    if !all && (done || !found.is_empty()) {
        let first = found.first().map(|r| Value::object(*r));
        return Next::Return(first.unwrap_or(Value::NULL));
    }
    let list = more(s, FOUND, found);
    if done {
        return Next::Return(collection::of_nodes(s.interpreter, s.mem, this, list));
    }
    put(s, FOUND, list);
    let stage = s.stage();
    s.give(REACHED, at, stage)
}

/// By what the elements of a document can be found that its query may find, and the number of that.
fn key(s: &Step<'_, '_>, query: &Query, this: Ref<Node>) -> Option<(Simple, u64)> {
    if !s.mem.get(this).is_a(Kind::Document) {
        return None;
    }
    let asking = Asking::new(s.interpreter.store, s.mem, query, this);
    let of = asking.matching();
    of.key(query.list).map(|key| (key, of.number_of(key)))
}

/// The next piece of the walk over all in a node, behind the one reached: where it came to, the elements that are asked for, of which the first
/// may be enough, and whether that was all.
fn walk<'a>(
    asking: &mut Asking<'a>,
    (root, from): (Ref<Node>, Ref<Node>),
    is_one: bool,
    is_it: impl Fn(&mut Asking<'a>, Ref<Node>) -> bool,
) -> (Ref<Node>, Vec<Ref<Node>>, bool) {
    let (mut at, mut found) = (from, Vec::new());
    for _ in 0..PIECE {
        let Some((next, _)) = node::after(asking.mem, root, at) else {
            return (at, found, true);
        };
        at = next;
        if asking.mem.get(at).is_a(Kind::Element) && is_it(asking, at) {
            found.push(at);
            if is_one {
                break;
            }
        }
    }
    (at, found, false)
}

/// Adds nodes to the list in a cell of `query`, which is put back by `put`.
fn more(s: &mut Step<'_, '_>, cell: usize, found: Vec<Ref<Node>>) -> List {
    let list = std::mem::take(&mut s.mem.edit(s.row(cell)).cells);
    list.extend(s.mem, found.into_iter().map(Value::object))
}

fn put(s: &mut Step<'_, '_>, cell: usize, list: List) {
    let list = Row::value(Row::of(s.mem, list));
    s.set(cell, list);
}

/// The next piece of the elements of a document that have the key of a query, which are kept behind the last.
fn gather(s: &mut Step<'_, '_>, query: &Query, this: Ref<Node>) -> Next {
    let (key, number) = key(s, query, this).expect("it was asked by one");
    let from = s.object(REACHED);
    let mut asking = Asking::new(s.interpreter.store, s.mem, query, this);
    let (at, have, done) = walk(&mut asking, (this, from), false, |asking, r| {
        asking.matching().has_key(r, key)
    });
    s.work.charge(PIECE as u64);
    let list = more(s, HAVE, have);
    if !done {
        put(s, HAVE, list);
        return s.give(REACHED, Value::object(at), GATHERS);
    }
    let nodes = list.iter(s.mem).filter_map(Value::as_object);
    let nodes: Vec<u64> = nodes.map(Ref::number).collect();
    keyed::keep(s.mem, this, number, nodes);
    s.give(REACHED, Value::int(0), LISTED)
}
