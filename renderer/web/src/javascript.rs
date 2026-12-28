//! HTML §7.4.2.3.2 The javascript: URL special case: the text of such an address runs as a script of the page, and a text that it
//! comes to is the page's next document.
//!
//! The standard has a later navigation take the place of one whose task did not run yet. Chrome 159 runs the script of each, in
//! the order they were asked for, and so does this.

use crate::frames;
use crate::loading;
use crate::member::web;
use crate::security_policy;
use crate::tasks;
use crate::trusted_types::{self, Kind};
use crate::window;
use crate::worker;
use renderer_base::Text;
use renderer_dom::node;
use renderer_heap::{Mem, Ref, Value};

use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, Next, OWN, Step};
use renderer_js::object::ObjectValue;
use renderer_js::realm::Intrinsic;
use renderer_js::text;
use renderer_js::unknown::example;
use url::{Url, percent};

const SCHEME: &str = "javascript:";

pub fn is_one(interpreter: &Interpreter<'_>, mem: &Mem, address: Value) -> bool {
    text::whole(interpreter.store, mem, address)
        .to_string()
        .starts_with(SCHEME)
}

/// Whether the address is one that runs, and then its task is queued.
///
/// Residual: a text with an escape that is none, as `%zz`, is not known to come from what the address was made of. The diff that decodes such
/// a text with its origin ends that; until then no attack is sought where the page goes to an address with one.
pub fn queue(interpreter: &Interpreter<'_>, mem: &mut Mem, address: Value) -> bool {
    let store = interpreter.store;
    let whole = text::whole(store, mem, address).to_string();
    let Some(source) = whole.strip_prefix(SCHEME) else {
        return false;
    };
    let (known, count) = (source_of(source), whole.encode_utf16().count() as u32);
    let from = SCHEME.len() as u32;
    let given = text::cut(store, mem, address, from, count - from);
    let same =
        text::decode(store, mem, given, false).filter(|v| text::whole(store, mem, *v) == known);
    let source = same.unwrap_or_else(|| Value::name(store.intern(known).0));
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
    const UNLOADED: i32 = 6;
    const JUDGED: i32 = 7;
    const REFUSED: i32 = 8;
    match s.stage() {
        // Trusted Types §4.2.1.1 "require-trusted-types-for Pre-Navigation check".
        0 => {
            s.set(RESULT, Value::UNDEFINED);
            if !node::runs_scripts(s.mem, window::document(s.interpreter, s.mem)) {
                return Next::Return(Value::UNDEFINED);
            }
            let source = s.at(A);
            if !security_policy::requires_types(s.interpreter, s.mem) {
                return s.give(GOT, source, JUDGED);
            }
            s.catch_at(REFUSED);
            trusted_types::ask(s, source, Kind::Script, "Location href", GOT, JUDGED)
        }
        JUDGED => {
            s.catch_no_more();
            let source = s.frame[GOT];
            if !text::is_text(source) {
                return Next::Return(Value::UNDEFINED);
            }
            // "If the parser returns a failure, return "Blocked"", which Chrome 159 reports as well.
            let (given, store) = (s.frame[A], s.interpreter.store);
            let whole = format!("{SCHEME}{}", text::whole(store, s.mem, source));
            if source != given && Url::parse(&whole, None).is_none() {
                security_policy::blocks_sink(s.interpreter, s.mem, "Location href", given);
                return Next::Return(Value::UNDEFINED);
            }
            s.read_valued(source, GOT, READ)
        }
        REFUSED => Next::Return(Value::UNDEFINED),
        READ => match s.script_read(GOT, Value::UNDEFINED, Value::UNDEFINED) {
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

        RESTED => {
            let result = example(s.mem, s.at(RESULT)).filter(|v| text::is_text(*v));
            let Some(result) = result else {
                return Next::Return(Value::UNDEFINED);
            };
            s.set(RESULT, result);
            s.run(web(s.interpreter.store).hide, [], GOT, UNLOADED)
        }
        _ => Next::Return(s.at(RESULT)),
    }
}

/// Makes a window with a document in the place of the interpreter's, at the same address and with all that is not of a document
/// but of who shows it. Nothing runs in the old one any more.
///
/// `is_alone`: whether no document is in this renderer but those in this one.
pub fn renew(interpreter: &mut Interpreter<'_>, mem: &mut Mem, is_alone: bool) {
    let (old, realm) = (window::window(interpreter, mem), interpreter.realm);
    let frame = mem.get(old).frame;
    match is_alone {
        true => {
            frames::drop_requests(interpreter, mem, realm);
            worker::is_left(interpreter, mem, realm);
            interpreter.renew(mem);
        }
        false => {
            let number = mem.get(frame).shown;
            let (new, _) = frames::is_joined(interpreter, mem, (frame, number));
            interpreter.enter_realm(mem, new);
        }
    }
    window::renew(interpreter, mem, old);
    loading::begin(interpreter, mem, frame);
    let of = mem.edit(frame);
    (of.blocks, of.ended) = (Ref::NONE, Ref::NONE);
    (of.deferred, of.phase) = (0.0, 0);
    frames::sweep(interpreter, mem);
}
