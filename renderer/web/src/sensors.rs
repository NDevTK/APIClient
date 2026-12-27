//! Device Orientation and Motion §6 API, of a machine that has none of the sensors.

use crate::event::{self, object_of};
use crate::given::Given;
use crate::member::{Built, does, steps, web};
use crate::platform;
use crate::tasks;
use crate::window;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{A, B, Next, Step};
use renderer_js::object::{Object, ObjectValue, Row};
use renderer_js::store::Name;

const TYPES: [&str; 3] = [
    "devicemotion",
    "deviceorientation",
    "deviceorientationabsolute",
];

/// Whoever begins to hear at the window what a sensor says is told once that there is none. Several that begin before that are told together.
pub fn heeds(interpreter: &Interpreter<'_>, mem: &mut Mem, window: Ref<Object>, kind: Name) {
    let store = interpreter.store;
    let Some(place) = TYPES.iter().position(|of| store.name(of) == kind) else {
        return;
    };
    let of = window::window(interpreter, mem);
    if mem.get(of).senses & 1 << place == 0 {
        mem.edit(of).senses |= 1 << place;
        let given = [Value::object(window), Value::int(place as i32)];
        tasks::queue(interpreter, mem, web(store).senses, given);
    }
}

/// The task that tells the window in `A` what a sensor says: §6.1 deviceorientation Event, §6.2 deviceorientationabsolute Event and §6.3
/// devicemotion Event, of an implementation that "can never provide" it. Where the standard has null for each part of a motion, Chrome 159
/// has objects whose numbers are null.
pub fn tells(s: &mut Step<'_, '_>) -> Next {
    let place = s.at(B).as_int().expect("a place") as usize;
    let window = window::window(s.interpreter, s.mem);
    s.mem.edit(window).senses &= !(1 << place);
    let nothing = |mem: &mut Mem| {
        let nulls = List::default().extend(mem, [Value::NULL; 3]);
        Row::value(Row::of(mem, nulls))
    };
    let (home, given) = match place {
        0 => {
            let given = vec![
                ("acceleration", nothing(s.mem)),
                ("accelerationIncludingGravity", nothing(s.mem)),
                ("rotationRate", nothing(s.mem)),
                ("interval", Value::int(16)),
            ];
            (Home::DeviceMotionEvent, given)
        }
        _ => {
            let given = vec![("absolute", Value::boolean(place == 2))];
            (Home::DeviceOrientationEvent, given)
        }
    };
    let new = event::create(s.interpreter, s.mem, home, TYPES[place], 0, &given);
    let outside = Value::int(crate::target::OUTSIDE);
    let given = [Value::object(new), s.at(A), outside];
    s.run_last(web(s.interpreter.store).dispatch, given)
}

/// requestPermission ( ), which Chrome 159 grants.
fn granted(s: &mut Step<'_, '_>) -> Next {
    let store = s.interpreter.store;
    let promise = s.interpreter.new_promise(s.mem);
    let granted = Value::name(store.name("granted").0);
    s.run_last(
        web(store).settled,
        [promise, granted, Value::FALSE, promise],
    )
}

pub const ORIENTATION: &[Built] = &[steps("requestPermission", 0, granted)];

/// A member that is an object of the interface, made of its dictionary when it is first asked for.
fn part(call: &mut Call<'_, '_>, name: &str, of: Home) -> Result<Value, Stop> {
    Ok(object_of(call, Home::DeviceMotionEvent, name, of, false))
}

pub const MOTION: &[Built] = &[
    steps("requestPermission", 0, granted),
    does("acceleration", |call| {
        part(call, "acceleration", Home::DeviceMotionEventAcceleration)
    }),
    does("accelerationIncludingGravity", |call| {
        let name = "accelerationIncludingGravity";
        part(call, name, Home::DeviceMotionEventAcceleration)
    }),
    does("rotationRate", |call| {
        part(call, "rotationRate", Home::DeviceMotionEventRotationRate)
    }),
];

/// The number at a place of the dictionary, whose members stand in the order of their names.
fn number<const PLACE: u32>(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let row = Row::at(platform::state(call.mem, call.this_node()));
    let given = call.mem.get(row).cells.get(call.mem, PLACE);
    Ok(given.filter(|v| *v != Value::HOLE).unwrap_or(Value::NULL))
}

pub const ACCELERATION: &[Built] = &[
    does("x", number::<0>),
    does("y", number::<1>),
    does("z", number::<2>),
];

pub const ROTATION: &[Built] = &[
    does("alpha", number::<0>),
    does("beta", number::<1>),
    does("gamma", number::<2>),
];
