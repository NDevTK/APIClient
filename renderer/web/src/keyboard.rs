//! UI Events §3.6 Keyboard Events, §3.5 Input Events, §3.7 Composition Events and §3.3 Wheel Events: what an event of one of them has beside
//! the members of its dictionary.

use crate::event::{self, field, fill, member};
use crate::given::GivenText;
use crate::member::{Built, does};
use crate::platform;
use renderer_heap::{Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::object::{Object, ObjectValue};

fn this(call: &Call<'_, '_>) -> Ref<Object> {
    let this = call.this.as_object();
    this.expect("`this` is checked before an algorithm runs")
}

/// getModifierState ( keyArg ) of a mouse's event or a keyboard's. Chrome 159 knows no other of the names that the dictionary has.
pub fn modifier(call: &mut Call<'_, '_>, home: Home) -> Result<Value, Stop> {
    let key = call.text_of(0).map_or(String::new(), |key| key.to_string());
    let place = match &key[..] {
        "Alt" => "altKey",
        "Control" | "Accel" => "ctrlKey",
        "Meta" => "metaKey",
        "Shift" => "shiftKey",
        "AltGraph" | "CapsLock" | "Fn" | "NumLock" | "ScrollLock" | "Symbol" => {
            &format!("modifier{key}")
        }
        _ => return Ok(Value::FALSE),
    };
    Ok(member(call.mem, this(call), home, place))
}

pub const KEYBOARD: &[Built] = &[
    does("getModifierState", |call| {
        modifier(call, Home::KeyboardEvent)
    }),
    does("initKeyboardEvent", |call| {
        // Chrome 159 leaves out the key.
        let names = [
            "view", "", "location", "ctrlKey", "altKey", "shiftKey", "metaKey",
        ];
        fill(call, Home::KeyboardEvent, &names)
    }),
];

/// §3.2.1's `which`: of a mouse the button, counted from 1, and of a keyboard the `keyCode`. For any other event Chrome 159 says 0, whatever
/// its dictionary was given.
pub fn which(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let r = this(call);
    let store = call.interpreter.store;
    if platform::implements(store, call.mem, r, Home::KeyboardEvent) {
        return Ok(member(call.mem, r, Home::KeyboardEvent, "keyCode"));
    }
    if platform::implements(store, call.mem, r, Home::MouseEvent) {
        let button = member(call.mem, r, Home::MouseEvent, "button");
        let button = button.as_number().expect("a button is a number");
        return Ok(Value::number(button + 1.0));
    }
    Ok(Value::int(0))
}

pub const INPUT: &[Built] = &[does("getTargetRanges", |call| {
    let place = field(Home::InputEvent, "targetRanges").expect("a member of its dictionary");
    let list = event::list(call, place).copied(call.mem);
    Ok(call.interpreter.array(call.mem, list))
})];

pub const COMPOSITION: &[Built] = &[does("initCompositionEvent", |call| {
    fill(call, Home::CompositionEvent, &["view", "data"])
})];

/// How far a wheel went as Chrome 159 counts it for `wheelDelta` along an axis: what the script gave, or else the whole part of what it gave
/// for the standard's member.
fn turned(call: &Call<'_, '_>, axis: &str) -> f64 {
    let get = |name: &str| {
        let value = member(call.mem, this(call), Home::WheelEvent, name);
        value.as_number().expect("a number")
    };
    match get(&format!("wheelDelta{axis}")) {
        0.0 => get(&format!("delta{axis}")).trunc() + 0.0,
        given => given,
    }
}

/// What the wheel went along an axis by the standard's member, or by Chrome's where a script gave only that.
fn went(call: &Call<'_, '_>, axis: &str) -> f64 {
    let get = |name: &str| {
        let value = member(call.mem, this(call), Home::WheelEvent, name);
        value.as_number().expect("a number")
    };
    match get(&format!("delta{axis}")) {
        0.0 => 0.0 - get(&format!("wheelDelta{axis}")),
        given => given,
    }
}

pub const WHEEL: &[Built] = &[
    does("deltaX", |call| Ok(Value::number(went(call, "X")))),
    does("deltaY", |call| Ok(Value::number(went(call, "Y")))),
    does("wheelDeltaX", |call| Ok(Value::number(turned(call, "X")))),
    does("wheelDeltaY", |call| Ok(Value::number(turned(call, "Y")))),
    does("wheelDelta", |call| {
        let [x, y] = ["X", "Y"].map(|axis| turned(call, axis));
        Ok(Value::number(if y == 0.0 { x } else { y }))
    }),
];
