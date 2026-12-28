//! UI Events §3.4 Mouse Events with what CSSOM View §8 Extensions to the MouseEvent Interface adds, and Pointer Events §4.1 the
//! PointerEvent interface. The other members are those of the dictionaries.
//!
//! Residual: `pageX` counts with how far the page is scrolled as it is asked, where Chrome has what it was as the event was made. The
//! coordinates that a script gives a PointerEvent lose their fractions as those of a MouseEvent do, where Chrome 159 keeps them; they need a
//! type of their own in the table of the interfaces.

use crate::event::{self, field, fill, member};
use crate::keyboard;
use crate::member::{Built, does, steps};
use crate::{platform, view};
use renderer_content::store::Name;
use renderer_dom::{Kind, Tree};
use renderer_heap::{Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{Call, Stop};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{B, Early, Next, Step};
use renderer_js::need;
use renderer_js::object::{Object, ObjectValue};
use renderer_js::store::Store;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

fn this(call: &Call<'_, '_>) -> Ref<Object> {
    let this = call.this.as_object();
    this.expect("`this` is checked before an algorithm runs")
}

fn mouse(call: &Call<'_, '_>, name: &str) -> Value {
    member(call.mem, this(call), Home::MouseEvent, name)
}

/// The coordinate in the window. In Chrome 159 the events of a pointer have the parts of a pixel that a zoom makes, and those of a mouse, a
/// click among them, have none.
fn place(call: &Call<'_, '_>, name: &str) -> Value {
    let at = mouse(call, name).as_number().expect("a coordinate");
    let is_whole = !is_of_pointer(call.interpreter.store, call.mem, this(call));
    Value::number(if is_whole { at.floor() } else { at })
}

fn is_of_pointer(store: &Store, mem: &Mem, r: Ref<Object>) -> bool {
    let kind = mem.get(event::of(mem, r)).kind.as_name();
    let kind = store.text(Name(kind.expect("a type is a name")));
    kind.to_string().starts_with("pointer")
}

/// Chrome 159 gives the movements without their fractions.
fn whole(v: Value) -> Value {
    Value::number(v.as_number().expect("a movement is a number").trunc())
}

pub const MOUSE: &[Built] = &[
    does("clientX", |call| Ok(place(call, "clientX"))),
    does("clientY", |call| Ok(place(call, "clientY"))),
    does("x", |call| Ok(place(call, "clientX"))),
    does("y", |call| Ok(place(call, "clientY"))),
    steps("pageX", 0, page::<0>),
    steps("pageY", 0, page::<1>),
    does("movementX", |call| Ok(whole(mouse(call, "movementX")))),
    does("movementY", |call| Ok(whole(mouse(call, "movementY")))),
    does("getModifierState", |call| {
        keyboard::modifier(call, Home::MouseEvent)
    }),
    does("fromElement", |call| Ok(beside(call, false))),
    does("toElement", |call| Ok(beside(call, true))),
    steps("offsetX", 0, offset::<0>),
    steps("offsetY", 0, offset::<1>),
    steps("layerX", 0, layer::<0>),
    steps("layerY", 0, layer::<1>),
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

/// CSSOM View §8 `pageX` and `pageY`: from the corner of the page.
fn page<const AXIS: usize>(s: &mut Step<'_, '_>) -> Next {
    let at = need!(on_page(s, AXIS));
    let is_whole = !is_of_pointer(s.interpreter.store, s.mem, s.object(B));
    Next::Return(Value::number(if is_whole { at.floor() } else { at }))
}

/// Chrome 159 knows of no page for an event that a script gave no `view`, whose place is that in the window.
fn on_page(s: &mut Step<'_, '_>, axis: usize) -> Early<f64> {
    let this = s.object(B);
    let own = member(s.mem, this, Home::MouseEvent, ["clientX", "clientY"][axis]);
    let own = own.as_number().expect("a coordinate is a number");
    let view = member(s.mem, this, Home::UIEvent, "view");
    Ok(match view.as_object() {
        Some(_) => own + view::window_at(s)?[axis],
        None => own,
    })
}

/// Where a person's pointer comes from, or goes to with `goes`: of an event that leaves, the target is the former.
fn beside(call: &Call<'_, '_>, goes: bool) -> Value {
    const LEAVES: [&str; 2] = ["mouseout", "mouseleave"];
    let r = this(call);
    let store = call.interpreter.store;
    let of = call.mem.get(event::of(call.mem, r));
    let kind = Name(of.kind.as_name().expect("a type is a name"));
    let leaves = LEAVES.iter().any(|name| store.name(name) == kind);
    let found = if leaves == goes {
        mouse(call, "relatedTarget")
    } else {
        of.target
    };
    let node = found.as_object().filter(|r| call.mem.get(*r).is_node());
    node.map_or(Value::NULL, Value::object)
}

/// CSSOM View §8 `offsetX` and `offsetY`: from the corner of the target's padding box, without a part of a pixel but for a pointer's own events. In Chrome 159 the content of
/// a line counts from the box around it.
fn offset<const AXIS: usize>(s: &mut Step<'_, '_>) -> Next {
    let r = s.object(B);
    let at = member(s.mem, r, Home::MouseEvent, ["clientX", "clientY"][AXIS]);
    let at = at.as_number().expect("a coordinate is a number");
    let target = s.mem.get(event::of(s.mem, r)).target.as_object();
    let target = target.filter(|r| s.mem.get(*r).is_node() && s.mem.get(*r).is_a(Kind::Element));
    let corner = match target {
        Some(target) => need!(view::padding_corner(s, target)),
        None => None,
    };
    let corner = corner.map_or(0.0, |corner| corner[AXIS]);
    let at = at - corner;
    let is_whole = !is_of_pointer(s.interpreter.store, s.mem, r);
    Next::Return(Value::number(if is_whole { at.round() + 0.0 } else { at }))
}

/// UI Events §B.2.1 `layerX` and `layerY`, which it does not define: in Chrome 159 from the corner of the nearest box around the target that
/// is positioned or makes a stacking context, on the page, and of an event for the document from that of the page.
fn layer<const AXIS: usize>(s: &mut Step<'_, '_>) -> Next {
    let at = need!(on_page(s, AXIS));
    let r = s.object(B);
    let target = s.mem.get(event::of(s.mem, r)).target.as_object();
    let corner = match target.filter(|r| s.mem.get(*r).is_node()) {
        Some(target) => need!(view::layer_corner(s, target)),
        None => None,
    };
    let corner = corner.map_or(0.0, |corner| corner[AXIS]);
    // What the numbers of a zoom lose takes no pixel away.
    let by = f64::from((at - corner) as f32);
    Next::Return(Value::number(by.trunc() + 0.0))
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
    let list = event::list(call, place).copied(call.mem);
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

/// Gives a click that another event made the place, the keys and the pointer of that one, as Chrome 159 does for the control of a label.
pub fn follow(store: &Store, mem: &mut Mem, click: Ref<Object>, other: Ref<Object>) {
    let of_mouse = [
        "screenX", "screenY", "clientX", "clientY", "ctrlKey", "shiftKey", "altKey", "metaKey",
    ];
    let of_pointer = ["detail", "pointerId", "pointerType", "isPrimary"];
    let is_pointer = platform::implements(store, mem, other, Home::PointerEvent);
    let home = if is_pointer {
        Home::PointerEvent
    } else {
        Home::MouseEvent
    };
    let more = if is_pointer { &of_pointer[..] } else { &[] };
    for name in of_mouse.iter().chain(more) {
        let value = member(mem, other, home, name);
        event::set_member(mem, click, Home::PointerEvent, name, value);
    }
    let is_trusted = mem.get(event::of(mem, other)).flags & event::flag::TRUSTED != 0;
    if is_trusted {
        let click = event::of(mem, click);
        mem.edit(click).flags |= event::flag::TRUSTED;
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
