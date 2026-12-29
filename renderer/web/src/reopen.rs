//! HTML §8.4.1 Opening the input stream, §8.4.2 Closing the input stream and §8.4.3 document.write(). Who runs the page has the parser of
//! each document that a window shows, so what these do to that is asked of it by the names of `Machine::Host`. One that no window shows, as one of
//! DOMImplementation, has the parser that a script makes for it in its own keeping (`writes_apart`): nothing in it runs and nobody hears of its end.
//!
//! Residual. Not covered: a document that a window shows, by the members of another window's realm. The next diff builds: the same in the realm of
//! that window. Absence shows as: `Document.prototype.write.call(frame.contentDocument, text)`, which ends the script.

use crate::event;
use crate::exception;
use crate::given::Given;
use crate::markup;
use crate::member::{Built, does, steps, web};
use crate::platform;
use crate::script;
use crate::target;
use crate::tasks::{self, Ready};
use crate::tree;
use crate::window;
use renderer_dom::node::{self, Node, flag};
use renderer_dom::{Tree, observe};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_html::{Parser, Rest, Start};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Machine, Next, OWN, Step, operands};
use renderer_js::object::{ObjectValue, Row, tag};
use renderer_js::realm::Intrinsic;
use renderer_js::store::{Name, Store};

const OTHER: &str = "document.write() of a document of another realm's window";

/// Under which a document that no window shows has the parser that waits for what scripts write into it, or behind the end of that its `Ready`.
const PARSER: &str = "parser";

/// What became of the parser that `document.open()` made, as the page's `Loop` has it. Who runs the page sets the last.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u16)]
pub enum Opened {
    /// There is none.
    No = 0,
    /// It waits for what scripts write.
    Waits,
    /// Its input is closed.
    Closed,
    /// It has read all.
    Read,
}

/// The names by which who runs the page is asked: to open the document, and to close its input or say how far its end came.
pub const OPENS: &str = "document.open()";
pub const CLOSES: &str = "document.close()";

/// How far `close` brought the end of the document, as who runs the page counts it: HTML §13.2.7 The end.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(i32)]
pub enum Ended {
    /// The input is to be closed and read.
    Input = 0,
    /// Scripts wait for the end, which comes with them.
    Deferred,
    /// DOMContentLoaded was fired, and something holds the load event up.
    Loads,
    /// All was done.
    Done,
}

impl Ended {
    pub fn of(v: Value) -> Ended {
        let all = [Ended::Input, Ended::Deferred, Ended::Loads, Ended::Done];
        all[v.as_int().expect("how far the end came") as usize]
    }
}

pub const DOCUMENT: &[Built] = &[
    does("write", |call| write(call, "")),
    does("writeln", |call| write(call, "\n")),
    steps("open", 1, open),
    steps("close", 1, close),
];

fn write(call: &mut Call<'_, '_>, end: &str) -> Result<Value, Stop> {
    if let Some(why) = refused(call.interpreter, call.mem, call.this_node(), "write") {
        return Err(exception::throw(call, "InvalidStateError", &why));
    }
    let r = call.this_node();
    let is_shown = r == window::document(call.interpreter, call.mem);
    if !is_shown && window::showing(call.mem, r).is_some() {
        return Err(Stop::Gap(OTHER));
    }
    let store: &Store = call.interpreter.store;
    let mut whole = Value::name(Name::EMPTY.0);
    for i in 0..call.arguments.len() {
        whole = call.join(whole, call.given(i))?;
    }
    let whole = call.join(whole, Value::name(store.name(end).0))?;
    if !is_shown {
        let given = operands([Value::object(r), whole]);
        return Err(Stop::Run(web(store).writes_apart, given));
    }
    let given = operands([Value::name(Name::WRITE.0), whole]);
    Err(Stop::Run(Machine::Host, given))
}

/// HTML §8.4 "throw-on-dynamic-markup-insertion counter": why the member of this name is refused, of an XML document or while the parser
/// waits for the constructor of a custom element.
fn refused(
    interpreter: &Interpreter<'_>,
    mem: &Mem,
    document: Ref<Node>,
    name: &str,
) -> Option<String> {
    if !node::is_html_document(mem, document) {
        return Some(format!("Only HTML documents support {name}()."));
    }
    let registry = node::customs(mem, window::document(interpreter, mem)).some()?;
    (mem.get(registry).refuses_markup != 0)
        .then(|| format!("Custom Element constructor should not use {name}()."))
}

/// `document.open()`: with three arguments it is that of the window.
fn open(s: &mut Step<'_, '_>) -> Next {
    let r = s.this_node();
    let is_shown = r == window::document(s.interpreter, s.mem);
    let is_apart = !is_shown && window::showing(s.mem, r).is_none();
    if s.given(2) != Value::HOLE {
        if is_apart {
            let why = "The document has no window associated.";
            return exception::next(s, "InvalidAccessError", why);
        }
        return crate::history::open(s);
    }
    if s.stage() != 0 {
        return Next::Return(s.at(B));
    }
    if let Some(why) = refused(s.interpreter, s.mem, s.this_node(), "open") {
        return exception::next(s, "InvalidStateError", &why);
    }
    if is_apart {
        opens_apart(s.interpreter, s.mem, r);
        return Next::Return(Value::object(r));
    }
    if !is_shown {
        return Next::Gap(OTHER);
    }
    let name = Value::name(s.interpreter.store.name(OPENS).0);
    s.run(Machine::Host, [name, Value::HOLE], OWN, 1)
}

/// The "document open steps" but for the parser: nothing hears of the document or its window any more, and it is empty.
pub fn empty(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let document = window::document(interpreter, mem);
    empties(interpreter, mem, document);
    let global = interpreter.intrinsic(mem, Intrinsic::Global);
    target::erase(interpreter, mem, global);
    let all = tasks::of(interpreter, mem);
    mem.edit(all).is_opened();
}

fn empties(interpreter: &mut Interpreter<'_>, mem: &mut Mem, document: Ref<Node>) {
    let mut at = Some(document);
    while let Some(r) = at {
        target::erase(interpreter, mem, r);
        at = node::after(mem, document, r).map(|found| found.0);
    }
    node::children_leave(mem, document);
    let mut gone: List<Value> = List::default();
    while let Some(first) = mem.get(document).first().some() {
        tree::leaves(interpreter.store, mem, first);
        node::unlink_told(mem, first);
        gone = gone.push(mem, Value::object(first));
    }
    if observe::is_on(mem, document) {
        let gone = Row::of(mem, gone);
        observe::tree(mem, document, [Ref::NONE, gone], [Ref::NONE; 2]);
    }
    node::Changes::note(mem, document);
    for quirks in [flag::QUIRKS, flag::LIMITED_QUIRKS] {
        mem.edit(document).set_flag(quirks, false);
    }
}

/// HTML §3.1.5 "current document readiness" of a document that no window shows, and the parser of one that a script opened and has not closed.
pub fn apart(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    document: Ref<Node>,
) -> (Ready, Option<Ref<Parser>>) {
    let name = platform::own_name(interpreter.store, PARSER);
    let kept = interpreter.own_name(mem, document, name);
    let kept = kept.map_or(Value::int(Ready::Complete as i32), |kept| kept.value);
    match kept.as_handle::<{ tag::STATE }, Parser>() {
        Some(parser) => (Ready::Loading, Some(parser)),
        None if kept == Value::int(Ready::Interactive as i32) => (Ready::Interactive, None),
        None => (Ready::Complete, None),
    }
}

/// The "document open steps" of a document that no window shows.
fn opens_apart(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    document: Ref<Node>,
) -> Ref<Parser> {
    empties(interpreter, mem, document);
    let start = Start {
        document,
        scripting: false,
        keeps_mode: false,
        shadow_roots: false,
        is_inert: false,
    };
    let parser = Parser::new(mem, start);
    let name = platform::own_name(interpreter.store, PARSER);
    let kept = Value::handle::<{ tag::STATE }, _>(parser);
    platform::keep(interpreter, mem, document, name, kept);
    parser
}

/// The document in `A`, which no window shows, reads the text in `B`, or to its end where there is none. What hears of the end does so before
/// this returns, as in Chrome 159, of which none is a load event.
pub fn writes_apart(s: &mut Step<'_, '_>) -> Next {
    const INTERACTIVE: i32 = 2;
    const LOADED: i32 = 3;
    const COMPLETE: i32 = 4;
    let (document, text) = (node::of_value(s.at(A)), s.at(B));
    let (ready, parser) = apart(s.interpreter, s.mem, document);
    let fire = |s: &mut Step<'_, '_>, kind, flags, then| {
        let new = event::create(s.interpreter, s.mem, Home::Event, kind, flags, &[]);
        let given = [Value::object(new), s.at(A), Value::int(0)];
        s.run(web(s.interpreter.store).dispatch, given, OWN, then)
    };
    let becomes = |s: &mut Step<'_, '_>, ready: Ready, then| {
        let name = platform::own_name(s.interpreter.store, PARSER);
        let ready = Value::int(ready as i32);
        platform::keep(s.interpreter, s.mem, document, name, ready);
        fire(s, "readystatechange", 0, then)
    };
    match s.stage() {
        0 | 1 => {}
        // One that heard of the end opened the document once more.
        _ if ready != Ready::Interactive => return Next::Return(Value::UNDEFINED),
        INTERACTIVE => return fire(s, "DOMContentLoaded", event::flag::BUBBLES, LOADED),
        _ => return becomes(s, Ready::Complete, COMPLETE),
    }
    if s.stage() == 0 {
        let parser = match parser {
            Some(parser) => parser,
            None if text == Value::HOLE => return Next::Return(Value::UNDEFINED),
            None => opens_apart(s.interpreter, s.mem, document),
        };
        match text {
            Value::HOLE => Parser::close(s.mem, parser),
            text => Parser::feed(s.mem, parser, text),
        }
        s.enter(1);
        return Next::More;
    }
    let parser = parser.expect("made in the first stage");
    let store = s.interpreter.store;
    let rest = markup::html(s.interpreter).parse(store, s.mem, parser, s.work);
    // Its images are asked for by nobody: the document is not shown.
    drop(Parser::take_made(s.mem, parser));
    match rest {
        Rest::Input => Next::Return(Value::UNDEFINED),
        Rest::Done => becomes(s, Ready::Interactive, INTERACTIVE),
        Rest::Script(r) => {
            script::passes(store, s.mem, r);
            Parser::script_ran(s.mem, parser);
            Next::More
        }
        Rest::Quantum | Rest::Full => Next::More,
        Rest::Custom => unreachable!("nothing is defined for its document"),
    }
}

/// `document.close()`: the parser that a script made reads to its end, and what the end brings comes before this returns where nothing
/// holds it up, as Chrome 159 has it.
fn close(s: &mut Step<'_, '_>) -> Next {
    const READ: i32 = 1;
    const INTERACTIVE: i32 = 2;
    const LOADED: i32 = 3;
    const COMPLETE: i32 = 4;
    const SAID: i32 = 5;
    let store: &Store = s.interpreter.store;
    let says = |s: &mut Step<'_, '_>, how: Ended, then| {
        let name = Value::name(s.interpreter.store.name(CLOSES).0);
        s.run(Machine::Host, [name, Value::int(how as i32)], OWN, then)
    };
    let all = tasks::of(s.interpreter, s.mem);
    let (nested, opened) = (Value::TRUE, s.mem.get(all).opened);
    if s.stage() == 0
        && let Some(why) = refused(s.interpreter, s.mem, s.this_node(), "close")
    {
        return exception::next(s, "InvalidStateError", &why);
    }
    match s.stage() {
        0 if s.this_node() != window::document(s.interpreter, s.mem) => {
            let r = s.this_node();
            if window::showing(s.mem, r).is_some() {
                return Next::Gap(OTHER);
            }
            s.run_last(web(store).writes_apart, [Value::object(r)])
        }
        0 if opened != Opened::Waits as u16 => Next::Return(Value::UNDEFINED),
        0 => {
            s.mem.edit(all).opened = Opened::Closed as u16;
            says(s, Ended::Input, READ)
        }
        // A script blocks the parser, or one that heard of the end opened the document once more.
        _ if opened != Opened::Read as u16 => Next::Return(Value::UNDEFINED),
        READ => {
            let given = [Value::int(Ready::Interactive as i32), nested];
            s.run(web(store).becomes, given, OWN, INTERACTIVE)
        }
        INTERACTIVE if !s.mem.get(all).deferred.is_empty() => says(s, Ended::Deferred, SAID),
        INTERACTIVE => s.run(web(store).content_loaded, [nested], OWN, LOADED),
        LOADED => {
            if s.mem.get(all).delays_load() {
                return says(s, Ended::Loads, SAID);
            }
            let given = [Value::int(Ready::Complete as i32), nested];
            s.run(web(store).becomes, given, OWN, COMPLETE)
        }
        COMPLETE => says(s, Ended::Done, SAID),
        _ => Next::Return(Value::UNDEFINED),
    }
}
