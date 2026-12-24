//! DOM §1.3 "scope-match a selectors string", for §4.2.6 querySelector() and querySelectorAll() and §4.9 matches() and closest().
//!
//! Residual. Not covered: a rest inside one selector text and inside one element; and what an unknown in the text or in an attribute
//! would change, which goes by the example. The next diffs build: a query as a record of the path; and with the solver's side the list
//! of questions of a read, one for each name that a selector asks an unknown's text for (docs/renderer-design.md section 13). Absence
//! shows as: a step that takes far longer than its work where `:has()` looks through a million nodes; and a page that finds an
//! element by a class out of its address in one world alone.

use crate::given::Given;
use crate::member::{Built, does, steps, thread};
use crate::state::{States, unbuilt};
use crate::{collection, exception};
use renderer_base::hash::Seeded;
use renderer_base::{Text, Work};
use renderer_css::matching::{Matcher, Matching};
use renderer_css::memo::Memo;
use renderer_css::parser;
use renderer_css::selector::{ListId, Namespaces, Selectors, Simple};
use renderer_css::selector_parser::{Reading, Relative, SelectorParser};
use renderer_css::token::Source;
use renderer_css::tokenizer::Tokens;
use renderer_css::unit::Unit;
use renderer_dom::node::{self, Node};
use renderer_dom::{Kind, Tree, flag};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{B, Next, OWN, Step};
use renderer_js::object::{ObjectValue, Row};
use renderer_js::store::Store;
use renderer_js::text;
use std::collections::HashMap;
use std::sync::Arc;
use std::task::Poll;

pub const PARENT: &[Built] = &[
    steps("querySelector", 2, |s| query(s, false)),
    steps("querySelectorAll", 2, |s| query(s, true)),
];

pub const ELEMENT: &[Built] = &[
    does("matches", |call| {
        let (query, this) = (asked(call)?, call.this_node());
        Ok(Value::boolean(
            Asking::new(call.interpreter.store, call.mem, &query, this).matches(this),
        ))
    }),
    does("webkitMatchesSelector", |call| {
        let (query, this) = (asked(call)?, call.this_node());
        Ok(Value::boolean(
            Asking::new(call.interpreter.store, call.mem, &query, this).matches(this),
        ))
    }),
    does("closest", |call| {
        let (query, this) = (asked(call)?, call.this_node());
        let mut asking = Asking::new(call.interpreter.store, call.mem, &query, this);
        let mem = &*call.mem;
        let mut around = std::iter::successors(Some(this), |r| mem.get(*r).parent().some());
        let found = around.find(|r| mem.get(*r).is_a(Kind::Element) && asking.matches(*r));
        Ok(crate::tree::or_null(found.unwrap_or(Ref::NONE)))
    }),
];

/// A selector text that is read.
pub struct Query {
    selectors: Selectors,
    list: ListId,
    /// What it asks for that is not built.
    gap: Option<&'static str>,
}

/// The texts a thread read, by what they say and whether their document is in quirks mode: none for one that is no selector.
pub type Queries = HashMap<(Text, bool), Option<Arc<Query>>, Seeded>;

/// Texts kept. A page that makes more, by an id in each say, has them read again.
const KEPT: usize = 1 << 12;

/// Why a text gives no answer.
enum Refused {
    /// With this message of a SyntaxError.
    Syntax(String),
    Gap(&'static str),
}

/// The text `v` as the selectors it is, for a call on `this`.
fn read(
    interpreter: &mut Interpreter<'_>,
    mem: &Mem,
    v: Value,
    this: Ref<Node>,
) -> Result<Arc<Query>, Refused> {
    let store = interpreter.store;
    let text = text::whole(store, mem, v);
    if text.is_empty() {
        return Err(Refused::Syntax("The provided selector is empty.".into()));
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
        Some(query) => match query.gap {
            Some(gap) => Err(Refused::Gap(gap)),
            None => Ok(query.clone()),
        },
        None => {
            let text = text::units(store, mem, v);
            let text = String::from_utf16_lossy(&text);
            Err(Refused::Syntax(format!(
                "'{text}' is not a valid selector."
            )))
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
    let gap = selectors.parts.iter().find_map(|part| match part {
        Simple::State(state) => unbuilt(*state),
        _ => None,
    });
    Some(Query {
        selectors,
        list,
        gap,
    })
}

fn asked(call: &mut Call<'_, '_>) -> Result<Arc<Query>, Stop> {
    let (v, this) = (call.given(0), call.this_node());
    read(call.interpreter, call.mem, v, this).map_err(|refused| match refused {
        Refused::Syntax(why) => exception::throw(call, "SyntaxError", &why),
        Refused::Gap(gap) => Stop::Gap(gap),
    })
}

/// A query being asked of the elements of a tree that does not change meanwhile.
struct Asking<'a> {
    query: &'a Query,
    store: &'a Store,
    mem: &'a Mem,
    states: States<'a>,
    scope: Ref<Node>,
    html: bool,
    quirks: bool,
    memo: Memo,
    charged: u64,
}

impl<'a> Asking<'a> {
    fn new(store: &'a Store, mem: &'a Mem, query: &'a Query, this: Ref<Node>) -> Asking<'a> {
        let owner = mem.get(this).owner();
        Asking {
            query,
            store,
            mem,
            states: States { store, mem },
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

    fn matches(&mut self, r: Ref<Node>) -> bool {
        let of = Matching {
            store: self.store,
            mem: self.mem,
            selectors: &self.query.selectors,
            sheet: 0,
            elements: &self.states,
            scope: self.scope,
            html: self.html,
            quirks: self.quirks,
        };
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

/// querySelector ( selectors ), and with `all` querySelectorAll ( selectors ): the node reached is in `OWN`, what was found in the next.
fn query(s: &mut Step<'_, '_>, all: bool) -> Next {
    let (this, v) = (s.object(B), s.given(0));
    let query = match read(s.interpreter, s.mem, v, this) {
        Ok(query) => query,
        Err(Refused::Syntax(why)) => return exception::next(s, "SyntaxError", &why),
        Err(Refused::Gap(gap)) => return Next::Gap(gap),
    };
    if s.stage() == 0 {
        let none = Row::value(Row::of(s.mem, List::default()));
        s.set(OWN + 1, none);
        return s.give(OWN, Value::object(this), 1);
    }
    let mut at = s.object(OWN);
    let mut asking = Asking::new(s.interpreter.store, s.mem, &query, this);
    let (mut found, mut done) = (Vec::new(), false);
    for _ in 0..PIECE {
        let Some((next, _)) = node::after(asking.mem, this, at) else {
            done = true;
            break;
        };
        at = next;
        if asking.mem.get(at).is_a(Kind::Element) && asking.matches(at) {
            found.push(Value::object(at));
            if !all {
                break;
            }
        }
    }
    s.work.charge(PIECE as u64 + asking.charged);
    if !all && (done || !found.is_empty()) {
        return Next::Return(found.first().copied().unwrap_or(Value::NULL));
    }
    let list = s.mem.get(s.row(OWN + 1)).cells.extend(s.mem, found);
    if done {
        return Next::Return(collection::of_nodes(s.interpreter, s.mem, this, list));
    }
    let list = Row::value(Row::of(s.mem, list));
    s.set(OWN + 1, list);
    s.give(OWN, Value::object(at), 1)
}
