//! Web Cryptography API §10 Crypto interface.
//!
//! Residual: `subtle`, whose digests and keys wait for their algorithms and for the structured forms of a key. Until then a page
//! finds none, as on an address without `https:`.

use crate::exception;
use crate::given::Given;
use crate::member::{Built, does};
use crate::platform;
use renderer_heap::{Mem, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::bytes::{Bytes, Element, Window};
use renderer_js::interpret::Interpreter;
use renderer_js::object::{Class, ObjectValue};
use renderer_js::text;

pub const WINDOW: &[Built] = &[does("crypto", |call| {
    platform::same(call, "crypto", Home::Crypto)
})];

pub const MEMBERS: &[Built] = &[
    does("getRandomValues", random_values),
    does("randomUUID", |call| {
        let id = uuid(call.interpreter, call.mem);
        Ok(text::of_str(call.mem, &id))
    }),
];

/// RFC 9562 §5.4 UUID Version 4.
pub fn uuid(interpreter: &Interpreter<'_>, mem: &mut Mem) -> String {
    let (high, low) = (interpreter.draw_secret(mem), interpreter.draw_secret(mem));
    let high = high & !0xF000 | 0x4000;
    let low = low & !(3 << 62) | 1 << 63;
    let digits = format!("{high:016x}{low:016x}");
    let parts = [0..8, 8..12, 12..16, 16..20, 20..32].map(|part| &digits[part]);
    parts.join("-")
}

/// Bytes that one call gives at most.
const MOST: u32 = 65536;

fn random_values(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let given = call.given(0);
    let r = given.as_object().expect("a view of a buffer");
    let (window, is_view) = (Window::of(call.mem, r), call.mem.get(r).is(Class::DataView));
    let name = if is_view {
        "DataView"
    } else {
        window.element.name()
    };
    let is_integer = !matches!(
        window.element,
        Element::Float16 | Element::Float32 | Element::Float64
    );
    if is_view || !is_integer {
        let name = name.trim_end_matches("Array");
        let why = format!(
            "The provided ArrayBufferView is of type '{name}', which is not an integer array type."
        );
        return Err(exception::throw(call, "TypeMismatchError", &why));
    }
    let length = window.now(call.mem).unwrap_or(0) * window.element.size();
    if length > MOST {
        let why = format!(
            "The ArrayBufferView's byte length ({length}) exceeds the number of bytes of entropy available via this API ({MOST})."
        );
        return Err(exception::throw(call, "QuotaExceededError", &why));
    }
    let bytes = Bytes::at(call.mem, window.buffer);
    let mut at = 0;
    while at < length {
        let draw = call.interpreter.draw_secret(call.mem).to_le_bytes();
        for byte in draw.into_iter().take((length - at) as usize) {
            Bytes::write(call.mem, bytes, window.offset + at, 1, u64::from(byte));
            at += 1;
        }
    }
    Ok(given)
}
