//! Touch Events §5.1 Touch Interface, §5.2 TouchList Interface and §5.3 TouchEvent Interface, which only a script makes one of: the machine has
//! no screen that is touched, so `ontouchstart` is no member of a window and createEvent() knows no TouchEvent, as in Chrome 159.

use crate::blob;
use crate::convert;
use crate::event::object_of;
use crate::given::Given;
use crate::member::{Built, NEW, does};
use crate::platform;
use renderer_heap::Value;
use renderer_idl::{Home, TYPES, Type};
use renderer_js::builtins::{Call, Stop};
use renderer_js::object::Row;

/// What the member of this name of a Touch was given.
fn given(call: &Call<'_, '_>, name: &str) -> Result<Value, Stop> {
    let (init, _) = Home::Touch.interface().constructors[0][0];
    let Type::Fields(of) = TYPES[init as usize] else {
        unreachable!("a Touch is made of a TouchInit");
    };
    let place = convert::fields(of).position(|field| field.0 == name);
    let place = place.expect("a member of its dictionary") as u32;
    let row = Row::at(platform::state(call.mem, call.this_node()));
    let value = call.mem.get(row).cells.get(call.mem, place);
    Ok(value.expect("a dictionary has each of its members"))
}

macro_rules! all {
    ($($name:literal),*) => {
        &[
            does(NEW, |call| {
                let r = platform::make(call.interpreter, call.mem, Home::Touch, call.given(0));
                platform::made(call, r)
            }),
            $(does($name, |call| given(call, $name))),*
        ]
    };
}

pub const TOUCH: &[Built] = all!(
    "identifier",
    "target",
    "screenX",
    "screenY",
    "clientX",
    "clientY",
    "pageX",
    "pageY",
    "radiusX",
    "radiusY",
    "rotationAngle",
    "force"
);

pub const LIST: &[Built] = blob::LIST;

fn list(call: &mut Call<'_, '_>, name: &str) -> Result<Value, Stop> {
    Ok(object_of(
        call,
        Home::TouchEvent,
        name,
        Home::TouchList,
        true,
    ))
}

pub const EVENT: &[Built] = &[
    does("touches", |call| list(call, "touches")),
    does("targetTouches", |call| list(call, "targetTouches")),
    does("changedTouches", |call| list(call, "changedTouches")),
];
