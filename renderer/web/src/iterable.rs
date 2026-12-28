//! Web IDL §3.7.10 Iterable declarations and §3.7.10.2 Default iterator objects, of the interfaces whose declaration has pairs.

use crate::member::web;
use crate::{event_timing, fonts, form_data, headers, layout_map, platform, search_params};
use renderer_dom::node::prototype_home;
use renderer_heap::{List, Mem, Ref, Value};
use renderer_idl::Home;
use renderer_js::builtins::{self, Call, Constant, Made, Native, Role, Run, Stop, Tables};
use renderer_js::interpret::Interpreter;
use renderer_js::machine::native::{A, B, COUNT, OWN, THIS};
use renderer_js::machine::{Machine, Next, Step};
use renderer_js::object::{Class, Object, ObjectValue, Row, tag};
use renderer_js::operate;
use renderer_js::property::Key;
use renderer_js::realm::{Intrinsic, Realm};
use renderer_js::store::{CONFIGURABLE, HIDDEN, Name, PLAIN, Store};

/// What an iterator gives of a pair.
const KEY: u16 = 0;
const VALUE: u16 = 1;
const BOTH: u16 = 2;

/// The machine that has to run before the pairs of an object are there.
fn ready(store: &Store, mem: &Mem, home: Home, r: Ref<Object>) -> Option<(Machine, Value)> {
    match home {
        Home::URLSearchParams => search_params::ready(store, mem, r),
        _ => None,
    }
}

/// "The value pairs to iterate over": the one with this number.
fn pair_at(
    interpreter: &Interpreter<'_>,
    mem: &mut Mem,
    home: Home,
    r: Ref<Object>,
    i: u32,
) -> Option<[Value; 2]> {
    let store = interpreter.store;
    match home {
        Home::EventCounts => event_timing::pair_at(interpreter, mem, i),
        Home::Headers => headers::pair_at(store, mem, r, i),
        Home::URLSearchParams => search_params::pair_at(mem, r, i),
        Home::FormData => form_data::pair_at(mem, r, i),
        Home::FontFaceSet => fonts::pair_at(mem, r, i),
        Home::KeyboardLayoutMap => layout_map::pair_at(store, i),
        _ => unreachable!("an interface of pairs says here what they are"),
    }
}

/// A built-in's number of the interface and of what it gives.
fn data(home: Home, kind: u16) -> u16 {
    (home as u16) << 2 | kind
}

fn read_data(data: u16) -> (Home, u16) {
    (Home::number(usize::from(data >> 2)), data & 3)
}

/// The members that the declaration gives the interface. The result is the object that its iterators have as their prototype.
pub fn members(tables: &mut Tables, home: Home) -> builtins::Home {
    let object = prototype_home(home);
    let iterator = tables.homes.len() as builtins::Home;
    tables.homes.push(Made {
        class: Class::Ordinary,
        above: Some(Intrinsic::IteratorPrototype as builtins::Home),
    });
    let mut native = |of, name, length, kind, run| {
        let mut native = Native::of(of, name, length, run).role(Role::Fixed(PLAIN));
        native.data = data(home, kind);
        tables.natives.push(native);
    };
    native(object, "entries", 0, BOTH, Run::Now(iterate));
    native(object, "forEach", 1, BOTH, Run::Steps(3, for_each));
    native(object, "keys", 0, KEY, Run::Now(iterate));
    native(object, "values", 0, VALUE, Run::Now(iterate));
    native(iterator, "next", 0, BOTH, Run::Steps(1, next));
    let is_set = home.interface().special.is_set;
    let same = if is_set { "values" } else { "entries" };
    let tag = TAGS.iter().find(|of| of.0 == home);
    let tag = Constant::Text(tag.expect("an interface of pairs").1);
    tables.constants.extend([
        (object, "@@iterator", Constant::SameAs(object, same), HIDDEN),
        (iterator, "@@toStringTag", tag, CONFIGURABLE),
    ]);
    iterator
}

/// The names of the iterators' own prototypes.
const TAGS: [(Home, &str); 6] = [
    (Home::EventCounts, "EventCounts Iterator"),
    (Home::FontFaceSet, "FontFaceSet Iterator"),
    (Home::FormData, "FormData Iterator"),
    (Home::Headers, "Headers Iterator"),
    (Home::KeyboardLayoutMap, "KeyboardLayoutMap Iterator"),
    (Home::URLSearchParams, "URLSearchParams Iterator"),
];

/// Checks `this`: Web IDL §3.7.7 Operations.
fn implements(store: &Store, mem: &Mem, this: Value, home: Home) -> Option<Ref<Object>> {
    let r = this.as_object()?;
    platform::implements(store, mem, r, home).then_some(r)
}

/// `entries`, `keys` and `values`: an iterator of the interface's own.
fn iterate(call: &mut Call<'_, '_>) -> Result<Value, Stop> {
    let (home, kind) = read_data(call.data());
    if implements(call.store(), call.mem, call.this, home).is_none() {
        return Err(call.type_error("Illegal invocation"));
    }
    let own = [call.this, Value::int(kind.into()), Value::int(0)];
    let state = List::default().extend(call.mem, own);
    let state = Row::value(Row::of(call.mem, state));
    let prototypes = &web(call.interpreter.store).iterators;
    let prototype = prototypes.iter().find(|of| of.0 == home);
    let prototype = prototype.expect("an interface of pairs").1;
    let above = Realm::home(call.mem, call.interpreter.realm, prototype);
    // It is an object of the web and of no interface.
    let cells = [Value::UNDEFINED, state];
    Ok(Value::object(call.interpreter.object_of(
        call.mem,
        Class::Platform,
        above,
        &cells,
    )))
}

/// Web IDL §3.7.10.2 Iterator prototype object: its `next`.
fn next(s: &mut Step<'_, '_>) -> Next {
    let (home, _) = read_data(s.data());
    let store = s.interpreter.store;
    let this = s.at(THIS).as_object();
    let this = this.filter(|r| s.mem.get(*r).is(Class::Platform));
    let this = this.filter(|r| platform::interface_of(store, s.mem, *r).is_none());
    let state = this.and_then(|r| platform::state(s.mem, r).as_handle::<{ tag::STATE }, Row>());
    let Some(state) = state else {
        return s.type_error("Illegal invocation");
    };
    let cells = *s.mem.get(state).cells;
    let cell = |i| cells.get(s.mem, i).expect("an iterator's own");
    let Some(of) = implements(store, s.mem, cell(0), home) else {
        return s.type_error("Illegal invocation");
    };
    if let Some((machine, v)) = ready(store, s.mem, home, of) {
        return s.run(machine, [v], OWN, 1);
    }
    let (kind, at) = (cell(1).as_int(), cell(2).as_int().expect("a number"));
    let pair = pair_at(s.interpreter, s.mem, home, of, at as u32);
    let result = match pair {
        None => (Value::UNDEFINED, true),
        Some([key, value]) => {
            cells.set(s.mem, 2, Value::int(at + 1));
            let v = match kind.expect("a kind") as u16 {
                KEY => key,
                VALUE => value,
                _ => {
                    let pair = List::default().extend(s.mem, [key, value]);
                    s.array(pair)
                }
            };
            (v, false)
        }
    };
    Next::Return(iterator_result(s, result.0, result.1))
}

/// Web IDL §3.7.10.2 "iterator result", whose properties Chrome 159 makes the other way round than ECMAScript's.
pub fn iterator_result(s: &mut Step<'_, '_>, value: Value, done: bool) -> Value {
    let above = s.interpreter.intrinsic(s.mem, Intrinsic::ObjectPrototype);
    let r = s.interpreter.new_object(s.mem, above);
    for (name, value) in [(Name::DONE, Value::boolean(done)), (Name::VALUE, value)] {
        s.interpreter.add(s.mem, r, Key::Name(name), value, PLAIN);
    }
    Value::object(r)
}

fn for_each(s: &mut Step<'_, '_>) -> Next {
    const AT: usize = OWN + 1;
    let (home, _) = read_data(s.data());
    let store = s.interpreter.store;
    let Some(of) = implements(store, s.mem, s.at(THIS), home) else {
        return s.type_error("Illegal invocation");
    };
    if s.stage() == 0 {
        let why = match s.number(COUNT) {
            0.0 => "1 argument required, but only 0 present.",
            _ if !operate::is_callable(s.mem, s.at(A)) => "parameter 1 is not of type 'Function'.",
            _ => {
                s.set_number(AT, 0.0);
                return s.to(1);
            }
        };
        let name = home.interface().name;
        return s.type_error(&format!("Failed to execute 'forEach' on '{name}': {why}"));
    }
    if let Some((machine, v)) = ready(store, s.mem, home, of) {
        return s.run(machine, [v], OWN, 1);
    }
    let at = s.number(AT);
    let Some([key, value]) = pair_at(s.interpreter, s.mem, home, of, at as u32) else {
        return Next::Return(Value::UNDEFINED);
    };
    s.set_number(AT, at + 1.0);
    s.work.charge(1);
    s.call(s.at(A), s.at(B), &[value, key, s.at(THIS)], OWN, 1)
}
