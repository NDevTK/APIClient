//! HTML §7.4.2.3.2 The javascript: URL special case: the text of such an address runs as a script of the page, and a text that it
//! comes to is the page's next document.
//!
//! The standard has a later navigation take the place of one whose task did not run yet. Chrome 159 runs the script of each, in
//! the order they were asked for, and so does this.

use crate::event;
use crate::member::web;
use crate::tasks;
use crate::window;
use renderer_base::Text;
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, Next, OWN, Step};
use renderer_js::object::ObjectValue;
use renderer_js::realm::Intrinsic;
use renderer_js::text;
use renderer_js::unknown::example;
use url::percent;

const SCHEME: &str = "javascript:";

/// Whether the address is one that runs, and then its task is queued.
///
/// Residual: CSP §4.2.4 "should navigation request of type be blocked" comes with the policies of a document.
pub fn queue(interpreter: &Interpreter<'_>, mem: &mut Mem, address: Value) -> bool {
    let store = interpreter.store;
    let whole = text::whole(store, mem, address).to_string();
    let Some(source) = whole.strip_prefix(SCHEME) else {
        return false;
    };
    let source = Value::name(store.intern(source_of(source)).0);
    tasks::queue(interpreter, mem, web(store).javascript, [source]);
    true
}

/// "Evaluate a javascript: URL", steps 1 and 2. Bytes that are no UTF-8 all together are a unit each in Chrome 159, where the
/// standard decodes them as UTF-8 all the same.
fn source_of(source: &str) -> Text {
    let bytes = percent::decode(source.as_bytes(), false);
    match std::str::from_utf8(&bytes) {
        Ok(text) => Text::from(text),
        Err(_) => Text::from(&bytes.iter().copied().map(char::from).collect::<String>()[..]),
    }
}

/// The task that runs the script whose text is in `A`. It returns the text of the next document, for who runs the page to begin
/// it (`renew`), or undefined.
pub fn evaluate(s: &mut Step<'_, '_>) -> Next {
    const GOT: usize = OWN;
    const RESULT: usize = OWN + 1;
    const READ: i32 = 1;
    const RAN: i32 = 2;
    const THREW: i32 = 3;
    const REPORTED: i32 = 4;
    const RESTED: i32 = 5;
    const HIDDEN: i32 = 6;
    const UNLOADED: i32 = 7;
    let outside = crate::target::OUTSIDE;
    match s.stage() {
        0 => {
            s.set(RESULT, Value::UNDEFINED);
            let source = s.at(A);
            s.read_valued(source, GOT, READ)
        }
        READ => match s.script_read(GOT, Value::UNDEFINED) {
            Ok(script) => {
                s.catch_at(THREW);
                let global = s.interpreter.intrinsic(s.mem, Intrinsic::Global);
                let global = Value::object(global);
                s.call(Value::object(script), global, &[], RESULT, RAN)
            }
            Err(error) => s.run(web(s.interpreter.store).report, [error], GOT, REPORTED),
        },
        THREW => {
            let thrown = s.caught();
            s.set(RESULT, Value::UNDEFINED);
            s.catch_no_more();
            s.run(web(s.interpreter.store).report, [thrown], GOT, REPORTED)
        }
        RAN | REPORTED => {
            s.catch_no_more();
            s.run(web(s.interpreter.store).checkpoint, [], GOT, RESTED)
        }
        // §7.5.10 "unload" the document, as far as it is seen: Chrome 159 fires no `unload` any more.
        RESTED => {
            let result = example(s.mem, s.at(RESULT)).filter(|v| text::is_text(*v));
            let Some(result) = result else {
                return Next::Return(Value::UNDEFINED);
            };
            s.set(RESULT, result);
            let global = Value::object(s.interpreter.intrinsic(s.mem, Intrinsic::Global));
            let flags = event::flag::BUBBLES | event::flag::CANCELABLE;
            let (home, given) = (Home::PageTransitionEvent, [("persisted", Value::FALSE)]);
            let event = event::create(s.interpreter, s.mem, home, "pagehide", flags, &given);
            let how = Value::int(outside | crate::target::OVERRIDES);
            let given = [Value::object(event), global, how];
            s.run(web(s.interpreter.store).dispatch, given, GOT, HIDDEN)
        }
        HIDDEN => {
            let window = window::window(s.interpreter, s.mem);
            s.mem.edit(window).is_hidden = 1;
            let (kind, flags) = ("visibilitychange", event::flag::BUBBLES);
            let event = event::create(s.interpreter, s.mem, Home::Event, kind, flags, &[]);
            let document = Value::object(s.mem.get(window).document);
            let given = [Value::object(event), document, Value::int(outside)];
            s.run(web(s.interpreter.store).dispatch, given, GOT, UNLOADED)
        }
        _ => Next::Return(s.at(RESULT)),
    }
}

/// Makes a window with a document in the place of the interpreter's, at the same address and with all that is not of a document
/// but of who shows it. Nothing runs in the old one any more.
pub fn renew(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Ref<renderer_dom::node::Node> {
    let old = window::window(interpreter, mem);
    interpreter.renew(mem);
    window::renew(interpreter, mem, old)
}
