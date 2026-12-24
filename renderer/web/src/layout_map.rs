//! Keyboard Map §4 Keyboard and KeyboardLayoutMap, of the layout that a page finds everywhere: that of the United States.

use crate::given::GivenText;
use crate::member::{Built, does};
use crate::{browser, platform};
use renderer_heap::{Mem, Value};
use renderer_idl::Home;
use renderer_js::object::ObjectValue;
use renderer_js::store::Store;

/// The keys and what they write, in the order that Chrome 159 gives them.
const KEYS: [(&str, &str); 49] = [
    ("IntlYen", "¥"),
    ("KeyK", "k"),
    ("KeyG", "g"),
    ("Digit2", "2"),
    ("Digit0", "0"),
    ("KeyV", "v"),
    ("KeyA", "a"),
    ("Backquote", "`"),
    ("KeyL", "l"),
    ("IntlBackslash", "<"),
    ("Quote", "'"),
    ("KeyW", "w"),
    ("Digit8", "8"),
    ("KeyM", "m"),
    ("KeyH", "h"),
    ("Period", "."),
    ("Digit7", "7"),
    ("Digit1", "1"),
    ("KeyP", "p"),
    ("KeyD", "d"),
    ("KeyF", "f"),
    ("KeyO", "o"),
    ("KeyQ", "q"),
    ("KeyC", "c"),
    ("KeyN", "n"),
    ("BracketLeft", "["),
    ("KeyZ", "z"),
    ("KeyY", "y"),
    ("Digit3", "3"),
    ("Digit6", "6"),
    ("Digit5", "5"),
    ("KeyX", "x"),
    ("Slash", "/"),
    ("Backslash", "\\"),
    ("Comma", ","),
    ("Minus", "-"),
    ("Digit4", "4"),
    ("KeyB", "b"),
    ("KeyT", "t"),
    ("Digit9", "9"),
    ("KeyS", "s"),
    ("KeyI", "i"),
    ("KeyU", "u"),
    ("Equal", "="),
    ("KeyJ", "j"),
    ("Semicolon", ";"),
    ("KeyR", "r"),
    ("BracketRight", "]"),
    ("KeyE", "e"),
];

/// "The value pairs to iterate over": the one with this number.
pub fn pair_at(store: &Store, i: u32) -> Option<[Value; 2]> {
    let (code, key) = KEYS.get(i as usize)?;
    Some([code, key].map(|word| Value::name(store.name(word).0)))
}

pub const NAVIGATOR: &[Built] = &[does("keyboard", |call| {
    platform::same(call, "keyboard", Home::Keyboard)
})];

pub const KEYBOARD: &[Built] = &[
    does("getLayoutMap", |call| {
        let mem: &mut Mem = call.mem;
        let map = platform::make(call.interpreter, mem, Home::KeyboardLayoutMap, Value::HOLE);
        Ok(browser::told(call, Value::object(map)))
    }),
    // Keyboard Lock §4: a page that is not in fullscreen has no key more by it.
    does("lock", |call| Ok(browser::told(call, Value::UNDEFINED))),
    does("unlock", |_| Ok(Value::UNDEFINED)),
];

fn found(code: &str) -> Option<&'static str> {
    KEYS.iter().find(|of| of.0 == code).map(|of| of.1)
}

pub const MAP: &[Built] = &[
    does("size", |_| Ok(Value::int(KEYS.len() as i32))),
    does("get", |call| {
        let key = found(&call.text_of(0).expect("a DOMString").to_string());
        Ok(key.map_or(Value::UNDEFINED, |key| {
            Value::name(call.interpreter.store.name(key).0)
        }))
    }),
    does("has", |call| {
        let key = found(&call.text_of(0).expect("a DOMString").to_string());
        Ok(Value::boolean(key.is_some()))
    }),
];
