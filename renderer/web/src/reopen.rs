//! HTML §8.4.1 Opening the input stream, §8.4.2 Closing the input stream and §8.4.3 document.write(), of the page's document. Who runs
//! the page has its parser, so what these do to that is asked of it by the names of `Machine::Host`.
//!
//! Residual: a document that is not the page's, as one of DOMImplementation, has no parser to write to. The diff that gives frames
//! their documents gives a parser to every one; until then a script that writes into such a document ends there.

use crate::exception;
use crate::given::Given;
use crate::member::{Built, does, steps, web};
use crate::target;
use crate::tasks::{self, Ready};
use crate::tree;
use crate::window;
use renderer_dom::Tree;
use renderer_dom::node::{self, Node, flag};
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{B, Machine, Next, OWN, Step, operands};
use renderer_js::realm::Intrinsic;
use renderer_js::store::{Name, Store};

const OTHER: &str = "document.write() of a document without a parser";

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
    if call.this_node() != window::document(call.interpreter, call.mem) {
        return Err(Stop::Gap(OTHER));
    }
    let store: &Store = call.interpreter.store;
    let mut whole = Value::name(Name::EMPTY.0);
    for i in 0..call.arguments.len() {
        whole = call.join(whole, call.given(i))?;
    }
    let whole = call.join(whole, Value::name(store.name(end).0))?;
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
    if s.given(2) != Value::HOLE {
        return crate::history::open(s);
    }
    if s.stage() != 0 {
        return Next::Return(s.at(B));
    }
    if let Some(why) = refused(s.interpreter, s.mem, s.this_node(), "open") {
        return exception::next(s, "InvalidStateError", &why);
    }
    if s.this_node() != window::document(s.interpreter, s.mem) {
        return Next::Gap(OTHER);
    }
    let name = Value::name(s.interpreter.store.name(OPENS).0);
    s.run(Machine::Host, [name, Value::HOLE], OWN, 1)
}

/// The "document open steps" but for the parser: nothing hears of the document or its window any more, and it is empty.
pub fn empty(interpreter: &mut Interpreter<'_>, mem: &mut Mem) {
    let window = window::window(interpreter, mem);
    let document = mem.get(window).document;
    let mut at = Some(document);
    while let Some(r) = at {
        target::erase(interpreter, mem, r);
        at = node::after(mem, document, r).map(|found| found.0);
    }
    let global = interpreter.intrinsic(mem, Intrinsic::Global);
    target::erase(interpreter, mem, global);
    node::children_leave(mem, document);
    while let Some(first) = mem.get(document).first().some() {
        tree::leaves(interpreter.store, mem, first);
        node::unlink_told(mem, first);
    }
    node::Changes::note(mem, document);
    for quirks in [flag::QUIRKS, flag::LIMITED_QUIRKS] {
        mem.edit(document).set_flag(quirks, false);
    }
    let all = tasks::of(interpreter, mem);
    let of = mem.edit(all);
    (of.ready, of.opened, of.deferred) =
        (Ready::Loading as u16, Opened::Waits as u16, List::default());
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
            Next::Return(Value::UNDEFINED)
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
