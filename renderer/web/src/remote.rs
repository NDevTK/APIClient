//! HTML §7.2.1 Security: the WindowProxy and the Location of a frame whose document is none of this world, as the windows of the page's
//! origin see them (§7.2.1.3 "cross-origin objects"). Each is a proxy whose traps are functions of this file, so what asks for a property
//! in any way finds what is here or a SecurityError.
//!
//! Residual. Not covered: `blur` does nothing. The next diff builds: the focus that goes to nothing of the page. Absence shows as: a window that
//! a script has let go of the focus, and that says it has it.

use crate::address::{self, Resolved};
use crate::auxiliary;
use crate::exception;
use crate::frames::{self, Frame};
use crate::given::Given;
use crate::history;
use crate::member::web;
use crate::others;
use crate::request::Aim;
use crate::window;
use renderer_base::Text;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_js::builtins::{Call, Native, Role, Run, Stop, Tables};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::{Machine, operands};
use renderer_js::object::{Class, Object, ObjectValue, Row, function};
use renderer_js::property::Key;
use renderer_js::realm::Intrinsic;
use renderer_js::store::{Name, PLAIN, ShapeId};
use renderer_js::text;

/// The names of §7.2.1.3.1 CrossOriginProperties ( O ), in the order in which Chrome 159 lists them: of a window and of its location.
const WINDOW: [&str; 13] = [
    "window",
    "self",
    "location",
    "closed",
    "frames",
    "length",
    "top",
    "opener",
    "parent",
    "blur",
    "close",
    "focus",
    "postMessage",
];
const LOCATION: [&str; 2] = ["href", "replace"];
/// And those that every such object has for scripts that ask what it is, all undefined.
const SYMBOLS: [Name; 3] = [
    Name::TO_STRING_TAG,
    Name::HAS_INSTANCE,
    Name::IS_CONCAT_SPREADABLE,
];

type Trap = fn(&mut Call<'_, '_>) -> Result<Value, Stop>;

/// The traps by their names in a handler, each with that of its function in the tables.
const TRAPS: &[(&str, &str, Trap)] = &[
    ("get", "cross-origin get", |call| {
        let key = call.given(1);
        read(call, key)
    }),
    ("set", "cross-origin set", set),
    ("has", "cross-origin has", |call| {
        let key = call.given(1);
        match name_of(call, key).is_some() || child(call, key).is_some() {
            true => Ok(Value::TRUE),
            false => Err(refused(call, "", "")),
        }
    }),
    ("deleteProperty", "cross-origin deleteProperty", |call| {
        Err(refused(call, "", ""))
    }),
    ("defineProperty", "cross-origin defineProperty", |call| {
        Err(refused(call, "", ""))
    }),
    (
        "preventExtensions",
        "cross-origin preventExtensions",
        |call| Err(refused(call, "", "")),
    ),
    ("getPrototypeOf", "cross-origin getPrototypeOf", |_| {
        Ok(Value::NULL)
    }),
    ("setPrototypeOf", "cross-origin setPrototypeOf", |call| {
        Err(refused(call, "", ""))
    }),
    (
        "getOwnPropertyDescriptor",
        "cross-origin getOwnPropertyDescriptor",
        described,
    ),
    ("ownKeys", "cross-origin ownKeys", |call| {
        let names: &[&str] = if part(call, IS_LOCATION) == Value::TRUE {
            &LOCATION
        } else {
            &WINDOW
        };
        let store = call.interpreter.store;
        let names = names.iter().chain(&["then"]);
        let names = names.map(|name| Value::name(store.name(name).0));
        let count = if part(call, IS_LOCATION) == Value::TRUE {
            0
        } else {
            below(call).len()
        };
        let all: Vec<Value> = (0..count)
            .map(|i| Value::name(store.name(&i.to_string()).0))
            .chain(names)
            .chain(SYMBOLS.map(|name| Value::name(name.0)))
            .collect();
        let all = List::default().extend(call.mem, all);
        Ok(call.interpreter.array(call.mem, all))
    }),
];

/// What a trap is made with, a `Row`: the frame, whether it is of the location, the proxy itself, that of the other, and from `METHODS` on the
/// function that stands for each method, or a hole.
const FRAME: u32 = 0;
const IS_LOCATION: u32 = 1;
const OWN: u32 = 2;
const OTHER: u32 = 3;
const METHODS: u32 = 4;
const METHOD: [&str; 5] = ["blur", "close", "focus", "postMessage", "replace"];

/// Adds the functions to the tables.
pub fn functions(tables: &mut Tables) {
    let mut add = |name, run| {
        let native = Native::of(0, name, 0, Run::Now(run)).role(Role::Loose);
        tables.natives.push(native);
    };
    for (_, name, run) in TRAPS {
        add(name, *run);
    }
    add("cross-origin getter", |call| {
        let cells = *call.mem.get(Row::at(call.with)).cells;
        let [state, key] = [0, 1].map(|i| cells.get(call.mem, i).expect("made with both"));
        call.with = state;
        read(call, key)
    });
    add("cross-origin method", method);
}

/// The WindowProxy of the frame, which will be the object `stays` if there is one.
pub fn window(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    frame: Ref<Frame>,
    stays: Option<Ref<Object>>,
) -> Ref<Object> {
    let (own, location) = (proxy(interpreter, mem), proxy(interpreter, mem));
    let shown = stays.unwrap_or(own);
    let both = [
        (own, false, [shown, location]),
        (location, true, [location, shown]),
    ];
    for (r, is_location, [me, other]) in both {
        let state = [
            frames::value(frame),
            Value::boolean(is_location),
            Value::object(me),
            Value::object(other),
        ];
        let state =
            List::default().extend(mem, state.into_iter().chain(METHOD.map(|_| Value::HOLE)));
        let state = Row::value(Row::of(mem, state));
        let handler = mem.get(r).own_cell(1).as_object().expect("made just now");
        for (name, trap, _) in TRAPS {
            let trap = interpreter.loose(mem, trap, state);
            // Each script that is refused gets an error of its own realm: §7.2.1.3.5 CrossOriginGet ( O, P, Receiver ).
            let r = trap.as_object().expect("a function");
            Interpreter::has_no_realm(mem, r);
            let key = Key::Name(interpreter.store.name(name));
            interpreter.define_own(mem, handler, key, trap, PLAIN);
        }
    }
    own
}

fn proxy(interpreter: &mut Interpreter<'_>, mem: &mut Mem) -> Ref<Object> {
    let above = mem.get(interpreter.realm).object_prototype;
    let [target, handler] = [0, 1].map(|_| interpreter.new_object(mem, above));
    let shape = ShapeId::root(Class::Proxy.own());
    // As large as a global object, since the two exchange what they are where the frame navigates.
    let (r, new) = Object::make(
        mem,
        Class::Proxy,
        shape,
        Ref::NONE,
        renderer_js::realm::GLOBAL_ROOM,
    );
    new.set_own_cell(0, Value::object(target));
    new.set_own_cell(1, Value::object(handler));
    new.set_own_cell(2, Value::int(0));
    r
}

fn part(call: &Call<'_, '_>, part: u32) -> Value {
    let cells = *call.mem.get(Row::at(call.with)).cells;
    cells.get(call.mem, part).expect("each part of the state")
}

/// The frame whose window this is, if it is one of this file.
pub fn frame_of(
    interpreter: &mut Interpreter<'_>,
    mem: &mut Mem,
    r: Ref<Object>,
) -> Option<Ref<Frame>> {
    if !mem.get(r).is(Class::Proxy) {
        return None;
    }
    // Its handler's functions are known by their numbers, and no page has one of them.
    let handler = mem.get(r).own_cell(1).as_object()?;
    let (name, trap, _) = &TRAPS[0];
    let found = interpreter.own_name(mem, handler, interpreter.store.name(name))?;
    let trap = interpreter.store.tables.number_of(trap);
    let found = found
        .value
        .as_object()
        .filter(|r| mem.get(*r).is(Class::Native))?;
    if mem.get(found).own_cell(function::CODE).as_int() != Some(trap as i32) {
        return None;
    }
    let cells = *mem
        .get(Row::at(mem.get(found).own_cell(function::ENVIRONMENT)))
        .cells;
    let is_window = cells.get(mem, IS_LOCATION) == Some(Value::FALSE);
    cells.get(mem, FRAME).filter(|_| is_window).map(frames::at)
}

/// The windows in the document that the window shows.
fn below(call: &Call<'_, '_>) -> Vec<Ref<Frame>> {
    others::below(call.interpreter, call.mem, frames::at(part(call, FRAME)))
}

/// §7.2.2.3 "Named access on the Window object" and its indices, as far as another renderer's window has them: the child by its place, or the
/// first of the name, and whether by its place.
fn child(call: &mut Call<'_, '_>, key: Value) -> Option<(Ref<Frame>, bool)> {
    if part(call, IS_LOCATION) == Value::TRUE || key.as_symbol().is_some() {
        return None;
    }
    let all = below(call);
    if let Key::Index(index) = call.interpreter.key(call.mem, key) {
        return Some((*all.get(index as usize)?, true));
    }
    let key = text::whole(call.interpreter.store, call.mem, key).to_string();
    let mut all = all.into_iter();
    let is_one = |of: &Ref<Frame>| frames::target_name(call.interpreter, call.mem, *of) == key;
    let found = all.find(is_one).filter(|_| !key.is_empty());
    Some((found?, false))
}

/// The key's text if it is one that a script may ask for, empty for one that is always undefined.
fn name_of(call: &Call<'_, '_>, key: Value) -> Option<&'static str> {
    if let Some(symbol) = key.as_symbol() {
        return SYMBOLS.contains(&Name(symbol)).then_some("");
    }
    let key = text::whole(call.interpreter.store, call.mem, key);
    let is = |name: &&&str| key == Text::from(**name);
    let own = if part(call, IS_LOCATION) == Value::TRUE {
        LOCATION.iter().find(is)
    } else {
        WINDOW.iter().find(is)
    };
    own.copied().or((key == Text::from("then")).then_some(""))
}

/// The SecurityError. `did`: what was refused, with the key's name if it has one.
fn refused(call: &mut Call<'_, '_>, did: &str, preposition: &str) -> Stop {
    let store = call.interpreter.store;
    let of = match part(call, IS_LOCATION) == Value::TRUE {
        true => "Location",
        false => "Window",
    };
    let origin = window::origin(call.interpreter, call.mem);
    let origin = text::whole(store, call.mem, origin);
    let key = if did.is_empty() {
        Value::name(Name::EMPTY.0)
    } else {
        call.given(1)
    };
    let index = match call.interpreter.key(call.mem, key) {
        Key::Index(index) if !did.is_empty() => Some(index),
        _ => None,
    };
    let key = match key
        .as_symbol()
        .map(|symbol| store.symbol(Name(symbol)).description)
    {
        None => format!("'{}' ", text::whole(store, call.mem, key)),
        // Chrome 159 names no key where an object is made a text or a number.
        Some(Some(of)) if store.text(of).to_string() != "Symbol.toPrimitive" => {
            format!("'[{}]' ", store.text(of))
        }
        Some(_) => String::new(),
    };
    let before = match did {
        "" => String::new(),
        did if index.is_some() => {
            let index = index.unwrap_or_default();
            format!("Failed to {did} an indexed property [{index}] {preposition} '{of}': ")
        }
        did => format!("Failed to {did} a named property {key}{preposition} '{of}': "),
    };
    let why = format!(
        "{before}Blocked a frame with origin \"{origin}\" from accessing a cross-origin frame."
    );
    let error = exception::object(call.interpreter, call.mem, "SecurityError", &why);
    Stop::Throw(Value::object(error))
}

/// §7.2.1.3.5 CrossOriginGet ( O, P, Receiver ).
fn read(call: &mut Call<'_, '_>, key: Value) -> Result<Value, Stop> {
    let Some(name) = name_of(call, key) else {
        return match child(call, key) {
            Some((child, _)) => Ok(frames::global(call.interpreter, call.mem, child)),
            None => Err(refused(call, "read", "from")),
        };
    };
    let frame = frames::at(part(call, FRAME));
    let (interpreter, mem) = (&mut *call.interpreter, &mut *call.mem);
    Ok(match name {
        "window" | "self" | "frames" => part(call, OWN),
        "location" => part(call, OTHER),
        "closed" => Value::boolean(frames::is_closed(mem, frame)),
        "length" => Value::int(others::below(interpreter, mem, frame).len() as i32),
        "top" | "parent" if frames::is_gone(mem, frame) => Value::NULL,
        "top" => {
            let top = frames::outermost_of(mem, frame);
            frames::global(interpreter, mem, top)
        }
        "parent" => {
            let above = frames::parent(mem, frame);
            frames::global(interpreter, mem, above)
        }
        "opener" => auxiliary::opener(interpreter, mem, frame),
        "blur" | "close" | "focus" | "postMessage" | "replace" => {
            let at = METHOD.iter().position(|of| *of == name);
            let at = METHODS + at.expect("it is a method") as u32;
            let kept = part(call, at);
            if kept != Value::HOLE {
                return Ok(kept);
            }
            let state = List::default().extend(call.mem, [call.with, key]);
            let state = Row::value(Row::of(call.mem, state));
            let made = call
                .interpreter
                .loose(call.mem, "cross-origin method", state);
            let cells = *call.mem.get(Row::at(call.with)).cells;
            cells.set(call.mem, at, made);
            made
        }
        "href" => return Err(refused(call, "read", "from")),
        _ => Value::UNDEFINED,
    })
}

/// The methods: `replace` of a location and `postMessage` of a window. That is the function of the window that asks, called on what this is.
fn method(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let cells = *call.mem.get(Row::at(call.with)).cells;
    let [state, key] = [0, 1].map(|i| cells.get(call.mem, i).expect("made with both"));
    call.with = state;
    match name_of(call, key) {
        Some("replace") => {
            let to = call.given(0);
            goes(call, to, true, "execute 'replace' on 'Location'")?;
        }
        Some("close") => {
            let frame = frames::at(part(call, FRAME));
            auxiliary::closes(call.interpreter, call.mem, frame);
        }
        Some("focus") => {
            let views = web(call.interpreter.store).views_focus;
            let by = frames::value(frames::current(call.interpreter, call.mem));
            return Err(Stop::Run(views, operands([part(call, FRAME), by])));
        }
        Some("postMessage") => {
            let (interpreter, mem) = (&mut *call.interpreter, &mut *call.mem);
            let posts = interpreter.intrinsic(mem, Intrinsic::Global);
            let posts = interpreter.own_name(mem, posts, interpreter.store.name("postMessage"));
            let given = List::default().extend(mem, call.arguments.iter().copied());
            let given = interpreter.array(mem, given);
            let posts = posts.map_or(Value::UNDEFINED, |posts| posts.value);
            let given = operands([posts, call.this, given]);
            return Err(Stop::Run(Machine::CallWith, given));
        }
        _ => {}
    }
    Ok(Value::UNDEFINED)
}

/// §7.2.1.3.6 CrossOriginSet ( O, P, V, Receiver ).
fn set(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let is_location = part(call, IS_LOCATION) == Value::TRUE;
    match (name_of(call, call.given(1)), is_location) {
        (Some("location"), false) | (Some("href"), true) => {
            let to = call.given(2);
            goes(call, to, false, "set a named property 'href' on 'Location'")?;
            Ok(Value::TRUE)
        }
        _ => Err(refused(call, "set", "on")),
    }
}

/// The frame navigates to the address, against the base of the document that asks. `did`: what a script did for that, for the message.
fn goes(call: &mut Call<'_, '_>, to: Value, replaces: bool, did: &str) -> Result<(), Stop> {
    let frame = frames::at(part(call, FRAME));
    let to = match text::is_text(to) {
        true => to,
        false => {
            let shown = call.interpreter.show(call.mem, to);
            call.text(&shown)
        }
    };
    let document = window::document(call.interpreter, call.mem);
    let Resolved::Is(to) = address::resolve(call.interpreter, call.mem, document, to) else {
        let why = "The URL provided is not valid.";
        let error = exception::object(call.interpreter, call.mem, "SyntaxError", why);
        return Err(Stop::Throw(Value::object(error)));
    };
    if frames::is_alive(call.mem, frame) {
        if !frames::may_go(call.interpreter, call.mem, frame, to) {
            let store = call.interpreter.store;
            let to = text::whole(store, call.mem, to);
            let why = format!(
                "Failed to {did}: The current window does not have permission to navigate the target frame to '{to}'."
            );
            let error = exception::object(call.interpreter, call.mem, "SecurityError", &why);
            return Err(Stop::Throw(Value::object(error)));
        }
        // §7.2.4 "location-object navigate": the entry of a document that is still loading is not kept.
        let aim = Aim {
            replaces: replaces || frames::is_new(call.mem, frame),
            ..Aim::default()
        };
        let r = history::request(call.interpreter, call.mem, to, &aim);
        frames::navigate(call.interpreter, call.mem, frame, r);
    }
    Ok(())
}

/// §7.2.1.3.4 CrossOriginGetOwnPropertyHelper ( O, P ).
fn described(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let key = call.given(1);
    let name = name_of(call, key);
    let child = match name {
        Some(_) => None,
        None => child(call, key),
    };
    if name.is_none() && child.is_none() {
        return Err(refused(call, "read", "from"));
    }
    let is_value = name.is_none_or(|name| name.is_empty() || METHOD.contains(&name));
    let is_enumerable = Value::boolean(child.is_some_and(|(_, is_index)| is_index));
    let mut parts = vec![("enumerable", is_enumerable), ("configurable", Value::TRUE)];
    if is_value {
        parts.extend([("value", read(call, key)?), ("writable", Value::FALSE)]);
    } else {
        let state = List::default().extend(call.mem, [call.with, key]);
        let state = Row::value(Row::of(call.mem, state));
        let getter = call
            .interpreter
            .loose(call.mem, "cross-origin getter", state);
        parts.extend([("get", getter), ("set", Value::UNDEFINED)]);
    }
    let above = call.mem.get(call.interpreter.realm).object_prototype;
    let r = call.interpreter.new_object(call.mem, above);
    for (name, value) in parts {
        let key = Key::Name(call.interpreter.store.name(name));
        call.interpreter.define_own(call.mem, r, key, value, PLAIN);
    }
    Ok(Value::object(r))
}
