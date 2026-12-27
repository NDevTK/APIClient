//! DOM §8 XPath: XPathEvaluator, XPathExpression and XPathResult, with what Chrome 159 says where the DOM Standard says nothing.

pub mod parse;
mod run;

use crate::exception;
use crate::given::Given;
use crate::member::{Built, NEW, does, next_type_error, steps, thread, web};
use crate::platform;
use parse::Program;
use renderer_base::Text;
use renderer_dom::node::{self, Changes, Node};
use renderer_dom::{Kind, Tree};
use renderer_heap::{Cells, List, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::convert::Unary;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{B, Next, OWN, Step};
use renderer_js::object::{ObjectValue, Row};
use renderer_js::operate;
use renderer_js::text;
use run::{CELLS, Run, Wants, item, len};
use std::sync::Arc;

/// §8.2 Mixin XPathEvaluatorBase.
pub const BASE: &[Built] = &[
    steps("createExpression", RUN as u8 - OWN as u8, |s| {
        match s.stage() {
            0 => begins(s, 0, 1),
            EVALUATES => {
                let state = List::default().extend(s.mem, [s.at(TEXT), s.at(SPACES)]);
                let state = Row::value(Row::of(s.mem, state));
                let made = platform::make(s.interpreter, s.mem, Home::XPathExpression, state);
                Next::Return(Value::object(made))
            }
            _ => resolves(s),
        }
    }),
    does("createNSResolver", |call| Ok(call.given(0))),
    steps("evaluate", ALL, |s| match s.stage() {
        0 => match is_context(s, 1) {
            Ok(()) => begins(s, 0, 2),
            Err(next) => next,
        },
        EVALUATES => {
            let (context, wants) = (s.given_node(1), s.given(3));
            evaluates(s, context, wants)
        }
        _ => resolves(s),
    }),
];

/// §8.5 Interface XPathEvaluator.
pub const EVALUATOR: &[Built] = &[does(NEW, |call| {
    let made = platform::make(
        call.interpreter,
        call.mem,
        Home::XPathEvaluator,
        Value::HOLE,
    );
    Ok(Value::object(made))
})];

/// §8.3 Interface XPathExpression, whose state is its text and the namespaces of its prefixes.
pub const EXPRESSION: &[Built] = &[steps("evaluate", ALL, |s| {
    if s.stage() == 0 {
        if let Err(next) = is_context(s, 0) {
            return next;
        }
        let state = platform::state(s.mem, s.object(B));
        let state = *s.mem.get(Row::at(state)).cells;
        for (cell, i) in [(TEXT, 0), (SPACES, 1)] {
            let v = state.get(s.mem, i).expect("each of its cells");
            s.set(cell, v);
        }
        return s.to(EVALUATES);
    }
    let (context, wants) = (s.given_node(0), s.given(1));
    evaluates(s, context, wants)
})];

/// The cells of a machine here: the text, the namespaces of its prefixes, what a resolver gave, and `run::CELLS` from `RUN` on.
const TEXT: usize = OWN;
const SPACES: usize = OWN + 1;
const GOT: usize = OWN + 2;
const RESOLVER: usize = OWN + 3;
const RUN: usize = OWN + 4;
const ALL: u8 = (RUN + CELLS - OWN) as u8;

/// The stages of `resolves`, and the one that follows it.
const ASKS: i32 = 1;
const CALLS: i32 = 2;
const CONVERTS: i32 = 3;
const RESOLVED: i32 = 4;
const THREW: i32 = 5;
const NONE: i32 = 6;
const EVALUATES: i32 = 7;

/// The texts that a thread read as expressions: none for one that is no such.
pub type Programs =
    std::collections::HashMap<Text, Option<Arc<Program>>, renderer_base::hash::Seeded>;

/// Texts kept. A page that makes more has them read again.
const KEPT: usize = 1 << 12;

fn read(interpreter: &mut Interpreter<'_>, text: Text) -> Option<Arc<Program>> {
    let programs = &mut thread(interpreter).xpaths;
    if programs.len() >= KEPT {
        programs.clear();
    }
    let program = programs.entry(text).or_insert_with_key(|text| {
        let units: Vec<u16> = text.units().collect();
        parse::parse(&units).map(Arc::new)
    });
    program.clone()
}

/// The program of the text in `TEXT`, which was read before.
fn program(s: &mut Step<'_, '_>) -> Option<Arc<Program>> {
    let text = text::whole(s.interpreter.store, s.mem, s.at(TEXT));
    read(s.interpreter, text)
}

fn quoted(s: &Step<'_, '_>) -> String {
    text::whole(s.interpreter.store, s.mem, s.at(TEXT)).to_string()
}

/// Whether the node given may be what an expression begins with.
fn is_context(s: &mut Step<'_, '_>, i: usize) -> Result<(), Next> {
    let r = s.given_node(i);
    if !matches!(s.mem.get(r).kind(), Kind::Doctype | Kind::Fragment) {
        return Ok(());
    }
    let name = crate::node::name_of(s.interpreter.store, s.mem, r);
    let name = s.interpreter.store.text(name);
    let why = format!("The node provided is '{name}', which is not a valid context node type.");
    Err(exception::next(s, "NotSupportedError", &why))
}

/// Reads the text given, whose prefixes the resolver given is asked for then.
fn begins(s: &mut Step<'_, '_>, text: usize, resolver: usize) -> Next {
    let (text, resolver) = (s.given(text), s.given(resolver));
    s.set(TEXT, text);
    s.set(RESOLVER, resolver);
    let none = Row::value(Row::of(s.mem, List::default()));
    s.set(SPACES, none);
    let units = text::len(s.interpreter.store, s.mem, text);
    s.work.charge(u64::from(units));
    if program(s).is_none() {
        let why = format!(
            "The string '{}' is not a valid XPath expression.",
            quoted(s)
        );
        return exception::next(s, "SyntaxError", &why);
    }
    s.to(ASKS)
}

/// §8.4 "XPathNSResolver": asks it for each prefix in turn. What it throws is reported, and the prefix then has no namespace.
fn resolves(s: &mut Step<'_, '_>) -> Next {
    let (resolver, spaces) = (s.at(RESOLVER), s.row(SPACES));
    match s.stage() {
        ASKS => {
            let program = program(s).expect("it was read");
            let done = s.mem.get(spaces).cells.len() as usize;
            if done == program.prefixes.len() {
                return s.to(EVALUATES);
            }
            if resolver.as_object().is_none() {
                return s.to(NONE);
            }
            s.catch_at(THREW);
            if operate::is_callable(s.mem, resolver) {
                return s.give(GOT, resolver, CALLS);
            }
            let name = s.interpreter.store.name("lookupNamespaceURI");
            s.get_name(resolver, name, GOT, CALLS)
        }
        CALLS => {
            let callee = s.at(GOT);
            if !operate::is_callable(s.mem, callee) {
                return s.type_error("The provided callback is not callable.");
            }
            let program = program(s).expect("it was read");
            let done = s.mem.get(spaces).cells.len() as usize;
            let prefix = s.interpreter.store.intern(program.prefixes[done].clone());
            let this = match callee == resolver {
                true => Value::UNDEFINED,
                false => resolver,
            };
            s.call(callee, this, &[Value::name(prefix.0)], GOT, CONVERTS)
        }
        CONVERTS => match s.at(GOT) {
            Value::NULL | Value::UNDEFINED => {
                s.catch_no_more();
                s.to(NONE)
            }
            _ => s.convert(Unary::Text, GOT, RESOLVED),
        },
        RESOLVED => {
            s.catch_no_more();
            let space = s.at(GOT);
            Row::push(s.mem, spaces, space);
            s.to(ASKS)
        }
        THREW => {
            let error = s.caught();
            s.run(web(s.interpreter.store).report, [error], GOT, NONE)
        }
        _ => {
            let why = format!(
                "The string '{}' contains unresolvable namespaces.",
                quoted(s)
            );
            exception::next(s, "NamespaceError", &why)
        }
    }
}

/// The nodes that a turn looks at.
const PIECE: usize = 256;

/// The types of a result: §8.1 Interface XPathResult.
const ANY: i32 = 0;
const NUMBER: i32 = 1;
const STRING: i32 = 2;
const BOOLEAN: i32 = 3;
const UNORDERED_ITERATOR: i32 = 4;
const ORDERED_ITERATOR: i32 = 5;
const UNORDERED_SNAPSHOT: i32 = 6;
const ORDERED_SNAPSHOT: i32 = 7;
const ANY_NODE: i32 = 8;
const FIRST_NODE: i32 = 9;

/// The next turn of the expression in `TEXT` for the context node, and at its end the result of the type that is asked for.
fn evaluates(s: &mut Step<'_, '_>, context: Ref<Node>, wants: Value) -> Next {
    let wants = wants.as_number().expect("a number") as i32;
    let wants = if wants > FIRST_NODE { ANY } else { wants };
    let program = program(s).expect("it was read");
    let store = s.interpreter.store;
    let spaces = *s.mem.get(s.row(SPACES)).cells;
    let spaces: Vec<Text> = spaces
        .iter(s.mem)
        .map(|v| text::whole(store, s.mem, v))
        .collect();
    let kept: [Value; CELLS] = std::array::from_fn(|i| s.at(RUN + i));
    let of = match wants {
        NUMBER => Wants::Number,
        STRING => Wants::Text,
        BOOLEAN => Wants::Boolean,
        ORDERED_ITERATOR | ORDERED_SNAPSHOT | FIRST_NODE => Wants::Set(true),
        UNORDERED_ITERATOR | UNORDERED_SNAPSHOT | ANY_NODE => Wants::Set(false),
        _ => Wants::Any,
    };
    let mut run = Run::new(store, s.mem, &program, &spaces, context, of);
    if kept[0] != Value::HOLE && kept[0] != Value::UNDEFINED {
        run.goes_on(kept);
    }
    let turned = run.turn(PIECE);
    let kept = run.keep();
    for (i, v) in kept.into_iter().enumerate() {
        s.set(RUN + i, v);
    }
    s.work.charge(PIECE as u64);
    let v = match turned {
        Ok(Some(v)) => v,
        Ok(None) => return Next::More,
        Err(run::Stop::Ask(question)) => return Next::Ask(question),
        Err(run::Stop::Fault(fault)) => return s.fault(fault),
        Err(run::Stop::Type) => {
            let why = "Type conversion failed while evaluating the expression.";
            return exception::next(s, "SyntaxError", why);
        }
        Err(run::Stop::NoSet) => {
            let why = "The result is not a node set, and therefore cannot be converted to the desired type.";
            return next_type_error(s, why);
        }
    };
    let wants = match wants {
        ANY if v.as_number().is_some() => NUMBER,
        ANY if v.as_boolean().is_some() => BOOLEAN,
        ANY if text::is_text(v) => STRING,
        ANY => UNORDERED_ITERATOR,
        wants => wants,
    };
    let document = s.mem.get(context).owner();
    let seen = Changes::of_tree(s.mem, document);
    let of = [
        Value::int(wants),
        v,
        Value::int(0),
        Value::object(document),
        Value::number(f64::from(seen)),
    ];
    let of = List::default().extend(s.mem, of);
    let of = Row::value(Row::of(s.mem, of));
    let made = platform::make(s.interpreter, s.mem, Home::XPathResult, of);
    Next::Return(Value::object(made))
}

/// The cells of a result: its type and its value, the item that `iterateNext` gives next, and the document with the number of its last
/// change as the result was made.
const TYPE: u32 = 0;
const VALUE: u32 = 1;
const NEXT: u32 = 2;
const DOCUMENT: u32 = 3;
const SEEN: u32 = 4;

fn cells(call: &Call<'_, '_>) -> Cells {
    *call
        .mem
        .get(Row::at(platform::state(call.mem, call.this_node())))
        .cells
}

fn cell(call: &Call<'_, '_>, i: u32) -> Value {
    cells(call).get(call.mem, i).expect("each of its cells")
}

/// The value of a result of one of these types.
fn value(call: &mut Call<'_, '_>, types: &[i32], what: &str) -> Result<Value, Stop> {
    let own = cell(call, TYPE).as_int().expect("a type");
    if types.contains(&own) {
        return Ok(cell(call, VALUE));
    }
    let why = format!("The result type is not {what}.");
    Err(crate::member::type_error(call, &why))
}

const ITERATORS: &[i32] = &[UNORDERED_ITERATOR, ORDERED_ITERATOR];
const SNAPSHOTS: &[i32] = &[UNORDERED_SNAPSHOT, ORDERED_SNAPSHOT];

fn is_changed(call: &Call<'_, '_>) -> bool {
    let own = cell(call, TYPE).as_int().expect("a type");
    let seen = cell(call, SEEN).as_number().expect("a number");
    let document = node::of_value(cell(call, DOCUMENT));
    ITERATORS.contains(&own) && f64::from(Changes::of_tree(call.mem, document)) != seen
}

/// §8.1 Interface XPathResult.
pub const RESULT: &[Built] = &[
    does("resultType", |call| Ok(cell(call, TYPE))),
    does("numberValue", |call| value(call, &[NUMBER], "a number")),
    does("stringValue", |call| value(call, &[STRING], "a string")),
    does("booleanValue", |call| value(call, &[BOOLEAN], "a boolean")),
    does("singleNodeValue", |call| {
        let set = value(call, &[ANY_NODE, FIRST_NODE], "a single node")?;
        Ok(item(call.mem, set, 0).unwrap_or(Value::NULL))
    }),
    does("invalidIteratorState", |call| {
        Ok(Value::boolean(is_changed(call)))
    }),
    does("snapshotLength", |call| {
        let set = value(call, SNAPSHOTS, "a snapshot")?;
        Ok(Value::number(f64::from(len(call.mem, set))))
    }),
    does("iterateNext", |call| {
        let set = value(call, ITERATORS, "an iterator")?;
        if is_changed(call) {
            let why = "The document has mutated since the result was returned.";
            return Err(exception::throw(call, "InvalidStateError", why));
        }
        let at = cell(call, NEXT).as_int().expect("a place");
        let next = item(call.mem, set, at as u32);
        if next.is_some() {
            cells(call).set(call.mem, NEXT, Value::int(at + 1));
        }
        Ok(next.unwrap_or(Value::NULL))
    }),
    does("snapshotItem", |call| {
        let set = value(call, SNAPSHOTS, "a snapshot")?;
        let at = call.given(0).as_number().expect("a number") as u32;
        Ok(item(call.mem, set, at).unwrap_or(Value::NULL))
    }),
];
