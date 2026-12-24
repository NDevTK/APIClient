//! UI Events §3.4 Mouse Events with what CSSOM View §8 Extensions to the MouseEvent Interface adds, and Pointer Events §4.1 the
//! PointerEvent interface. The other members are those of the dictionaries.
//!
//! Residual: `offsetX`, `offsetY`, `layerX` and `layerY` count from the box of the target, and are absent; layout brings them, and a
//! `pageX` that is another than `clientX` in a page that is scrolled. The coordinates that a script gives a PointerEvent lose their
//! fractions as those of a MouseEvent do, where Chrome 159 keeps them; they need a type of their own in the table of the interfaces.

use crate::event::{self, field, fill, member};
use crate::given::GivenText;
use crate::member::{Built, does};
use crate::platform;
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::object::{Object, ObjectValue};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

fn this(call: &Call<'_, '_>) -> Ref<Object> {
    let this = call.this.as_object();
    this.expect("`this` is checked before an algorithm runs")
}

fn mouse(call: &Call<'_, '_>, name: &str) -> Value {
    member(call.mem, this(call), Home::MouseEvent, name)
}

/// Chrome 159 gives the movements without their fractions.
fn whole(v: Value) -> Value {
    Value::number(v.as_number().expect("a movement is a number").trunc())
}

pub const MOUSE: &[Built] = &[
    does("x", |call| Ok(mouse(call, "clientX"))),
    does("y", |call| Ok(mouse(call, "clientY"))),
    does("pageX", |call| Ok(mouse(call, "clientX"))),
    does("pageY", |call| Ok(mouse(call, "clientY"))),
    does("movementX", |call| Ok(whole(mouse(call, "movementX")))),
    does("movementY", |call| Ok(whole(mouse(call, "movementY")))),
    does("getModifierState", |call| {
        let key = call.text_of(0).map_or(String::new(), |key| key.to_string());
        let place = match &key[..] {
            "Alt" => "altKey",
            "Control" => "ctrlKey",
            "Meta" => "metaKey",
            "Shift" => "shiftKey",
            // Chrome 159 knows no other of the names that the dictionary has.
            "AltGraph" | "CapsLock" | "Fn" | "NumLock" | "ScrollLock" | "Symbol" => {
                &format!("modifier{key}")
            }
            _ => return Ok(Value::FALSE),
        };
        Ok(mouse(call, place))
    }),
    does("initMouseEvent", |call| {
        let names = [
            "view",
            "detail",
            "screenX",
            "screenY",
            "clientX",
            "clientY",
            "ctrlKey",
            "altKey",
            "shiftKey",
            "metaKey",
            "button",
            "relatedTarget",
        ];
        fill(call, Home::MouseEvent, &names)
    }),
];

/// UI Events §3.2.1's `which`: of a mouse the button, counted from 1. For any other event Chrome 159 says 0, whatever its dictionary
/// was given.
pub fn which(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let r = this(call);
    if platform::implements(call.interpreter.store, call.mem, r, Home::MouseEvent) {
        let button = mouse(call, "button")
            .as_number()
            .expect("a button is a number");
        return Ok(Value::number(button + 1.0));
    }
    Ok(Value::int(0))
}

/// The four angles of a pointer: Pointer Events §4.1.4 and §4.1.5, where the ones that were given say what the others are.
struct Angles {
    tilt: [f64; 2],
    altitude: f64,
    azimuth: f64,
}

impl Angles {
    fn of(call: &Call<'_, '_>) -> Angles {
        let r = this(call);
        let given = |name| member(call.mem, r, Home::PointerEvent, name).as_number();
        let tilt = ["tiltX", "tiltY"].map(given);
        let [altitude, azimuth] = ["altitudeAngle", "azimuthAngle"].map(given);
        let has_tilt = tilt.iter().any(Option::is_some);
        let has_angle = altitude.or(azimuth).is_some();
        let (altitude, azimuth) = (altitude.unwrap_or(FRAC_PI_2), azimuth.unwrap_or(0.0));
        let tilt = if has_angle && !has_tilt {
            tilt_of(altitude, azimuth)
        } else {
            tilt.map(|tilt| tilt.unwrap_or(0.0))
        };
        let [altitude, azimuth] = if has_tilt && !has_angle {
            angles_of(tilt)
        } else {
            [altitude, azimuth]
        };
        Angles {
            tilt,
            altitude,
            azimuth,
        }
    }
}

/// "Converting between tiltX / tiltY and altitudeAngle / azimuthAngle", to the latter.
fn angles_of([x, y]: [f64; 2]) -> [f64; 2] {
    let azimuth = if x == 0.0 {
        match y {
            y if y > 0.0 => FRAC_PI_2,
            y if y < 0.0 => 3.0 * FRAC_PI_2,
            _ => 0.0,
        }
    } else if y == 0.0 {
        if x < 0.0 { PI } else { 0.0 }
    } else if x.abs() == 90.0 || y.abs() == 90.0 {
        0.0
    } else {
        let azimuth = math::atan2(math::tan(y.to_radians()), math::tan(x.to_radians()));
        if azimuth < 0.0 {
            azimuth + TAU
        } else {
            azimuth
        }
    };
    let altitude = if x.abs() == 90.0 || y.abs() == 90.0 {
        0.0
    } else if x == 0.0 {
        FRAC_PI_2 - y.to_radians().abs()
    } else if y == 0.0 {
        FRAC_PI_2 - x.to_radians().abs()
    } else {
        let (x, y) = (math::tan(x.to_radians()), math::tan(y.to_radians()));
        math::atan(1.0 / (x * x + y * y).sqrt())
    };
    [altitude, azimuth]
}

/// The same, to the former.
fn tilt_of(altitude: f64, azimuth: f64) -> [f64; 2] {
    let right = 90.0_f64;
    if altitude == 0.0 {
        let side = |cosine: f64| {
            if cosine.abs() < 1e-9 {
                0.0
            } else {
                right.copysign(cosine)
            }
        };
        return [side(math::cos(azimuth)), side(math::sin(azimuth))];
    }
    let tangent = math::tan(altitude);
    let tilt = |part: f64| math::atan(part / tangent).to_degrees().round() + 0.0;
    [tilt(math::cos(azimuth)), tilt(math::sin(azimuth))]
}

/// A list of events that the dictionary has, as an array of its own at each call.
fn events(call: &mut Call<'_, '_>, name: &str) -> Result<Value, Stop> {
    let place = field(Home::PointerEvent, name).expect("a member of its dictionary");
    let list = event::list(call, place);
    Ok(call.interpreter.array(call.mem, list))
}

pub const POINTER: &[Built] = &[
    does("tiltX", |call| Ok(Value::number(Angles::of(call).tilt[0]))),
    does("tiltY", |call| Ok(Value::number(Angles::of(call).tilt[1]))),
    does("altitudeAngle", |call| {
        Ok(Value::number(Angles::of(call).altitude))
    }),
    does("azimuthAngle", |call| {
        Ok(Value::number(Angles::of(call).azimuth))
    }),
    does("getCoalescedEvents", |call| events(call, "coalescedEvents")),
    does("getPredictedEvents", |call| events(call, "predictedEvents")),
];

/// Gives a click that another event made the place and the keys of that one, as Chrome 159 does for the control of a label.
pub fn follow(mem: &mut Mem, click: Ref<Object>, other: Ref<Object>) {
    let names = [
        "screenX", "screenY", "clientX", "clientY", "ctrlKey", "shiftKey", "altKey", "metaKey",
    ];
    for name in names {
        let value = member(mem, other, Home::MouseEvent, name);
        event::set_member(mem, click, Home::PointerEvent, name, value);
    }
}

/// HTML §8.1.8.3 "fire a synthetic pointer event" named `click` with the not trusted flag: the event.
pub fn click(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Ref<Object> {
    use event::flag;
    let flags = flag::BUBBLES | flag::CANCELABLE | flag::COMPOSED;
    let view = interpreter.intrinsic(mem, renderer_js::realm::Intrinsic::Global);
    let given = [("view", Value::object(view)), ("pointerId", Value::int(-1))];
    let r = event::create(interpreter, mem, Home::PointerEvent, "click", flags, &given);
    let state = event::of(mem, r);
    mem.edit(state).flags &= !flag::TRUSTED;
    r
}
