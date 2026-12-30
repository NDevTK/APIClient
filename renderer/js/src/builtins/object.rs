//! ECMAScript §20.1 Object Objects.

use crate::assumed::Assumed;
use crate::builtins::{Call, Native, Role, now, quick, steps, typed_array};
use crate::bytes::Window;
use crate::convert::{Unary, descriptor_of, from_descriptor};
use crate::keys::{self, ALL, SYMBOLS, TEXTS, VISIBLE};
use crate::machine::native::{A, B, C, CALLEE, NEW_TARGET, OWN, THIS};
use crate::machine::{Early, Machine, Next, Step};
use crate::map::Map;
use crate::need;
use crate::object::{Class, Object, ObjectValue, Row, flag};
use crate::operate::{self, Kind};
use crate::property::{Descriptor, Got, Key};
use crate::proxy;
use crate::realm::Intrinsic::{
    self, ObjectConstructor as OF, ObjectPrototype as PROTOTYPE, ObjectToText,
};
use crate::spot::{Sort, Spot};
use crate::store::{ENUMERABLE, Name, PLAIN};
use crate::text;
use crate::unknown::{self, Question, as_unknown};
use renderer_content::code::Compare;
use renderer_heap::{List, Ref, Value};

pub const NATIVES: &[Native] = &[
    quick(
        Intrinsic::Global,
        "Object",
        1,
        |call| {
            let v = call.argument(0);
            let is_own = [Value::UNDEFINED, Value::object(call.callee)].contains(&call.new_target)
                && call.interpreter.spend(0);
            if is_own && [Value::UNDEFINED, Value::NULL].contains(&v) {
                let above = call.mem.get(call.interpreter.realm).object_prototype;
                return Some(Value::object(call.interpreter.new_object(call.mem, above)));
            }
            v.as_object().filter(|_| is_own).map(Value::object)
        },
        1,
        construct,
    )
    .constructor(OF, PROTOTYPE),
    steps(OF, "assign", 2, 3, assign),
    steps(OF, "create", 2, 1, create),
    steps(OF, "defineProperties", 2, 4, define_properties),
    steps(OF, "defineProperty", 3, 1, define_property),
    steps(OF, "entries", 1, 5, entries),
    steps(OF, "freeze", 1, 1, freeze),
    steps(OF, "fromEntries", 1, 5, from_entries),
    steps(OF, "getOwnPropertyDescriptor", 2, 1, own_property),
    steps(OF, "getOwnPropertyDescriptors", 1, 4, own_properties),
    steps(OF, "getOwnPropertyNames", 1, 2, own_names),
    steps(OF, "getOwnPropertySymbols", 1, 2, own_symbols),
    steps(OF, "getPrototypeOf", 1, 1, prototype_of),
    steps(OF, "groupBy", 2, 7, group_by),
    steps(OF, "hasOwn", 2, 1, has_own),
    now(OF, "is", 2, |call| {
        let (a, b) = (call.argument(0), call.argument(1));
        let is_open = |v: Value| unknown::known(call.mem, v).is_none();
        // §7.2.9 SameValue ( x, y ) is another question than === for 0 and NaN alone.
        let is_plain = |v: Value| match unknown::sort(call.mem, v) {
            Some(sort) => sort != Sort::Number,
            None if is_open(v) => false,
            None => true,
        };
        let differs = |v: Value| {
            let number = unknown::known(call.mem, v).and_then(Value::as_number);
            number.is_some_and(|v| v == 0.0 || v.is_nan())
        };
        if a == b {
            return Ok(Value::TRUE);
        }
        if is_open(a) || is_open(b) {
            let known = [a, b].into_iter().find(|v| !is_open(*v));
            let is_same_question = match known {
                Some(known) => !differs(known),
                None => is_plain(a) || is_plain(b),
            };
            if !is_same_question {
                Assumed::Compared.mark(call.mem, call.interpreter.path);
            }
            let same = Question::Compare(Compare::StrictEqual, a, b);
            return Ok(unknown::answer(
                call.interpreter.store,
                call.mem,
                same,
                false,
            ));
        }
        let (a, b) = (call.known(a)?, call.known(b)?);
        Ok(Value::boolean(operate::same_value(
            call.interpreter.store,
            call.mem,
            a,
            b,
        )))
    }),
    steps(OF, "isExtensible", 1, 1, is_extensible),
    steps(OF, "isFrozen", 1, 1, is_frozen),
    steps(OF, "isSealed", 1, 1, is_sealed),
    steps(OF, "keys", 1, 5, keys),
    steps(OF, "preventExtensions", 1, 1, prevent_extensions),
    steps(OF, "seal", 1, 1, seal),
    steps(OF, "setPrototypeOf", 2, 1, set_prototype_of),
    steps(OF, "values", 1, 5, values),
    quick(
        PROTOTYPE,
        "hasOwnProperty",
        1,
        has_own_quickly,
        1,
        has_own_property,
    ),
    steps(PROTOTYPE, "isPrototypeOf", 1, 1, is_prototype_of),
    steps(PROTOTYPE, "propertyIsEnumerable", 1, 1, is_enumerable),
    steps(PROTOTYPE, "toLocaleString", 0, 1, to_locale_text),
    quick(PROTOTYPE, "toString", 0, to_text_quickly, 2, to_text).is(ObjectToText),
    steps(PROTOTYPE, "valueOf", 0, 0, |s| {
        let r = need!(s.to_object(s.frame[THIS]));
        Next::Return(Value::object(r))
    }),
    steps(PROTOTYPE, "__proto__", 0, 1, get_proto).getter(),
    steps(PROTOTYPE, "__proto__", 1, 1, set_proto).role(Role::Setter),
    steps(PROTOTYPE, "__defineGetter__", 2, 0, define_getter),
    steps(PROTOTYPE, "__defineSetter__", 2, 0, define_setter),
    steps(PROTOTYPE, "__lookupGetter__", 1, 1, look_up_getter),
    steps(PROTOTYPE, "__lookupSetter__", 1, 1, look_up_setter),
];

/// §20.1.1.1 Object ( [ value ] ).
fn construct(s: &mut Step<'_, '_>) -> Next {
    let (new_target, value) = (s.at(NEW_TARGET), s.at(A));
    if new_target != Value::UNDEFINED && new_target != s.at(CALLEE) {
        return match s.stage() {
            0 => s.get_name(new_target, Name::PROTOTYPE, OWN, 1),
            _ => {
                let above = s.class_above(OWN);
                Next::Return(Value::object(s.interpreter.new_object(s.mem, above)))
            }
        };
    }
    if value == Value::UNDEFINED || value == Value::NULL {
        let above = s.mem.get(s.interpreter.realm).object_prototype;
        return Next::Return(Value::object(s.interpreter.new_object(s.mem, above)));
    }
    Next::Return(Value::object(need!(s.to_object(value))))
}

/// §20.1.2.1 Object.assign ( target, ...sources ).
fn assign(s: &mut Step<'_, '_>) -> Next {
    const SOURCE: usize = OWN;
    const KEYS: usize = OWN + 1;
    const NOW: usize = OWN + 2;
    // The stage counts the sources and the keys of one, three stages for each.
    match s.stage() {
        0 => {
            let r = need!(s.to_object(s.frame[A]));
            s.set(A, Value::object(r));
            s.set(SOURCE, Value::int(1));
            s.to(1)
        }
        1 => {
            let at = s.number(SOURCE) as usize;
            if at >= s.count() {
                return Next::Return(s.at(A));
            }
            let from = s.argument(at);
            if from == Value::UNDEFINED || from == Value::NULL {
                s.set_number(SOURCE, at as f64 + 1.0);
                return Next::More;
            }
            let from = need!(s.to_object(from));
            s.set(NOW, Value::object(from));
            let target = s.object(A);
            keys::covers(s, target, from);
            let wanted = if s.mem.get(from).is(Class::Proxy) {
                ALL
            } else {
                ALL | VISIBLE
            };
            s.run(
                Machine::Keys,
                [Value::object(from), Value::int(i32::from(wanted))],
                KEYS,
                2,
            )
        }
        2 => {
            let given = [s.at(A), s.at(NOW), s.at(KEYS)];
            s.run(Machine::AssignKeys, given, KEYS, 3)
        }
        _ => {
            let next = s.number(SOURCE) + 1.0;
            s.set_number(SOURCE, next);
            s.to(1)
        }
    }
}

/// The turn of one source of Object.assign: the target, the source and a `Row` of its keys.
pub fn assign_keys(s: &mut Step<'_, '_>) -> Next {
    use crate::machine::{A, B, C, D, OWN};
    let (target, from) = (s.object(A), s.object(B));
    let at = s.at(D).as_int().unwrap_or(0) as u32;
    let Some(kept) = s.mem.get(s.row(C)).cells.get(s.mem, at) else {
        return Next::Return(Value::UNDEFINED);
    };
    let key = Key::from_kept(kept);
    s.work.charge(1);
    match s.stage() {
        0 => {
            if s.mem.get(from).is(Class::Proxy) {
                return proxy::own_of(s, s.frame[B], kept, OWN, 1);
            }
            match s
                .interpreter
                .own(s.mem, from, key)
                .filter(|own| own.has(ENUMERABLE))
            {
                None => {
                    s.set(D, Value::int(at as i32 + 1));
                    s.to(0)
                }
                Some(own) if !own.is_accessor() => s.give(OWN, own.value, 2),
                Some(_) => s.get(s.at(B), key, OWN, 2),
            }
        }
        1 => {
            let own = s.at(OWN);
            if own == Value::UNDEFINED || descriptor_of(s.mem, own).enumerable != Some(true) {
                s.set(D, Value::int(at as i32 + 1));
                return s.to(0);
            }
            s.get(s.at(B), key, OWN, 2)
        }
        _ => {
            s.set(D, Value::int(at as i32 + 1));
            let v = s.at(OWN);
            s.put(target, key, v, 0)
        }
    }
}

/// §20.1.2.2 Object.create ( O, Properties ).
fn create(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => {
            need!(s.take_sort(A, false, Assumed::Prototype));
            let above = s.at(A);
            if above.as_object().is_none() && above != Value::NULL {
                let v = s.show(above);
                return s.type_error(&format!(
                    "Object prototype may only be an Object or null: {v}"
                ));
            }
            let above = above.as_object().unwrap_or_default();
            let r = s.interpreter.new_object(s.mem, above);
            s.set(OWN, Value::object(r));
            if s.at(B) == Value::UNDEFINED {
                return Next::Return(s.at(OWN));
            }
            s.run(Machine::DefineAll, [s.at(OWN), s.at(B)], OWN, 1)
        }
        _ => Next::Return(s.at(OWN)),
    }
}

/// §20.1.2.3 Object.defineProperties ( O, Properties ).
fn define_properties(s: &mut Step<'_, '_>) -> Next {
    if s.stage() == 1 {
        return Next::Return(s.at(A));
    }
    if s.at(A).as_object().is_none() {
        return s.type_error("Object.defineProperties called on non-object");
    }
    s.run(Machine::DefineAll, [s.at(A), s.at(B)], OWN, 1)
}

/// §20.1.2.3.1 ObjectDefineProperties ( O, Properties ): every descriptor is read before the first is defined.
pub fn define_all(s: &mut Step<'_, '_>) -> Next {
    use crate::machine::{A, B, C, D, OWN};
    const KEYS: usize = C;
    const FOUND: usize = D;
    const AT: usize = OWN;
    const NOW: usize = OWN + 1;
    let at = s.at(AT).as_int().unwrap_or(0) as u32;
    let key = |s: &Step<'_, '_>, at| s.mem.get(s.row(KEYS)).cells.get(s.mem, at);
    match s.stage() {
        0 => {
            let from = need!(s.to_object(s.frame[B]));
            s.set(B, Value::object(from));
            let found = Row::of(s.mem, List::default());
            s.set(FOUND, Row::value(found));
            let wanted = if s.mem.get(from).is(Class::Proxy) {
                ALL
            } else {
                ALL | VISIBLE
            };
            s.run(
                Machine::Keys,
                [Value::object(from), Value::int(i32::from(wanted))],
                KEYS,
                1,
            )
        }
        1 => match key(s, at) {
            Some(kept) => proxy::own_of(s, s.frame[B], kept, NOW, 2),
            None => {
                s.set(AT, Value::int(0));
                s.to(5)
            }
        },
        2 => {
            let own = s.at(NOW);
            if own == Value::UNDEFINED || descriptor_of(s.mem, own).enumerable != Some(true) {
                s.set(AT, Value::int(at as i32 + 1));
                return s.to(1);
            }
            let key = Key::from_kept(key(s, at).expect("just read"));
            s.get(s.at(B), key, NOW, 3)
        }
        3 => s.run(Machine::ToDescriptor, [s.at(NOW)], NOW, 4),
        4 => {
            let (kept, found) = (key(s, at).expect("just read"), s.row(FOUND));
            Row::push(s.mem, found, kept);
            let to = s.at(NOW);
            Row::push(s.mem, found, to);
            s.set(AT, Value::int(at as i32 + 1));
            s.to(1)
        }
        _ => {
            let found = *s.mem.get(s.row(FOUND)).cells;
            let (Some(kept), Some(to)) = (found.get(s.mem, at), found.get(s.mem, at + 1)) else {
                return Next::Return(s.at(A));
            };
            s.set(AT, Value::int(at as i32 + 2));
            let to = descriptor_of(s.mem, to);
            s.define(s.object(A), Key::from_kept(kept), to, 5)
        }
    }
}

/// §20.1.2.4 Object.defineProperty ( O, P, Attributes ).
fn define_property(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => {
            need!(s.take_sort(A, false, Assumed::Defined));
            need!(s.take_examples(&[B], Assumed::Defined));
            if s.at(A).as_object().is_none() {
                return s.type_error("Object.defineProperty called on non-object");
            }
            s.convert(Unary::Key, B, 1)
        }
        1 => s.run(Machine::ToDescriptor, [s.at(C)], OWN, 2),
        2 => {
            let (key, to) = (s.key(B), descriptor_of(s.mem, s.at(OWN)));
            s.define(s.object(A), key, to, 3)
        }
        _ => Next::Return(s.at(A)),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Wanted {
    Keys,
    Values,
    Entries,
}

/// §7.3.24 EnumerableOwnProperties ( O, kind ).
fn enumerable(s: &mut Step<'_, '_>, wanted: Wanted) -> Next {
    const KEYS: usize = OWN;
    const OUT: usize = OWN + 1;
    const AT: usize = OWN + 2;
    const NOW: usize = OWN + 3;
    const FROM: usize = OWN + 4;
    match s.stage() {
        0 => {
            let r = need!(s.to_object(s.frame[A]));
            s.set(FROM, Value::object(r));
            s.set(AT, Value::int(0));
            let of = Value::int(i32::from(TEXTS | VISIBLE));
            // Of a proxy each key is asked for when its turn comes, but for `keys`, which asks for nothing else.
            let of = if s.mem.get(r).is(Class::Proxy) && wanted != Wanted::Keys {
                Value::int(i32::from(TEXTS))
            } else {
                of
            };
            s.run(Machine::Keys, [Value::object(r), of], KEYS, 1)
        }
        1 => {
            let out = s.array(List::default());
            s.give(OUT, out, 2)
        }
        2 => {
            let at = s.number(AT) as u32;
            let Some(kept) = s.mem.get(s.row(KEYS)).cells.get(s.mem, at) else {
                return Next::Return(s.at(OUT));
            };
            s.work.charge(1);
            let (key, from, out) = (Key::from_kept(kept), s.object(FROM), s.object(OUT));
            if wanted == Wanted::Keys {
                s.set_number(AT, f64::from(at + 1));
                let key = s.interpreter.name_in(s.mem, s.frame[FROM], key);
                s.interpreter.push(s.mem, out, key);
                return Next::More;
            }
            if s.mem.get(from).is(Class::Proxy) {
                return proxy::own_of(s, s.frame[FROM], kept, NOW, 3);
            }
            if s.interpreter.reads_own(s.mem, from, key).is_some() {
                return s.get(s.at(FROM), key, NOW, 4);
            }
            match s
                .interpreter
                .own(s.mem, from, key)
                .filter(|own| own.has(ENUMERABLE))
            {
                None => {
                    s.set_number(AT, f64::from(at + 1));
                    Next::More
                }
                Some(own) if !own.is_accessor() => s.give(NOW, own.value, 4),
                Some(_) => s.get(s.at(FROM), key, NOW, 4),
            }
        }
        3 => {
            let (at, own) = (s.number(AT) as u32, s.at(NOW));
            if own == Value::UNDEFINED || descriptor_of(s.mem, own).enumerable != Some(true) {
                s.set_number(AT, f64::from(at + 1));
                return s.to(2);
            }
            let kept = s.mem.get(s.row(KEYS)).cells.get(s.mem, at);
            s.get(s.at(FROM), Key::from_kept(kept.expect("just read")), NOW, 4)
        }
        _ => {
            let (at, mut v, out) = (s.number(AT) as u32, s.at(NOW), s.object(OUT));
            if wanted == Wanted::Entries {
                let kept = s.mem.get(s.row(KEYS)).cells.get(s.mem, at);
                let key = Key::from_kept(kept.expect("just read"));
                let key = s.interpreter.name_in(s.mem, s.frame[FROM], key);
                let list = List::default().extend(s.mem, [key, v]);
                v = s.array(list);
            }
            s.interpreter.push(s.mem, out, v);
            s.set_number(AT, f64::from(at + 1));
            s.to(2)
        }
    }
}

fn keys(s: &mut Step<'_, '_>) -> Next {
    enumerable(s, Wanted::Keys)
}

fn values(s: &mut Step<'_, '_>) -> Next {
    enumerable(s, Wanted::Values)
}

fn entries(s: &mut Step<'_, '_>) -> Next {
    enumerable(s, Wanted::Entries)
}

/// §20.1.2.6 Object.freeze ( O ) and its like: what is no object is given back.
fn restrict(s: &mut Step<'_, '_>, level: i32, text: &str) -> Next {
    match s.stage() {
        0 if s.at(A).as_object().is_none() => Next::Return(s.at(A)),
        0 => s.run(
            Machine::Integrity,
            [s.at(A), Value::int(level), Value::FALSE],
            OWN,
            1,
        ),
        _ if s.at(OWN) == Value::FALSE && s.mem.get(s.object(A)).is(Class::Proxy) => {
            s.type_error("'preventExtensions' on proxy: trap returned falsish")
        }
        _ if s.at(OWN) == Value::FALSE => s.type_error(text),
        // §7.3.14 step 5 redefines each element, which §10.4.5.3 refuses.
        _ if typed_array::typed(s.mem, s.frame[A]).is_some_and(|r| {
            Window::of(s.mem, r)
                .now(s.mem)
                .is_some_and(|length| length > 0)
        }) =>
        {
            s.type_error(&format!("{text} array buffer views with elements"))
        }
        _ => Next::Return(s.at(A)),
    }
}

fn freeze(s: &mut Step<'_, '_>) -> Next {
    restrict(s, 2, "Cannot freeze")
}

fn seal(s: &mut Step<'_, '_>) -> Next {
    restrict(s, 1, "Cannot seal")
}

fn prevent_extensions(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 if s.at(A).as_object().is_none() => Next::Return(s.at(A)),
        0 => s.run(Machine::ProxyPreventExtensions, [s.at(A)], OWN, 1),
        _ if s.at(OWN) == Value::FALSE => {
            let proxy = s.mem.get(s.object(A)).is(Class::Proxy);
            s.type_error(if proxy {
                "'preventExtensions' on proxy: trap returned falsish"
            } else {
                "Cannot prevent extensions"
            })
        }
        _ => Next::Return(s.at(A)),
    }
}

fn is_restricted(s: &mut Step<'_, '_>, level: i32) -> Next {
    match s.stage() {
        0 if s.at(A).as_object().is_none() => Next::Return(Value::TRUE),
        0 => s.run(
            Machine::Integrity,
            [s.at(A), Value::int(level), Value::TRUE],
            OWN,
            1,
        ),
        _ => Next::Return(s.at(OWN)),
    }
}

fn is_frozen(s: &mut Step<'_, '_>) -> Next {
    is_restricted(s, 2)
}

fn is_sealed(s: &mut Step<'_, '_>) -> Next {
    is_restricted(s, 1)
}

fn is_extensible(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 if s.at(A).as_object().is_none() => Next::Return(Value::FALSE),
        0 => proxy::extensible(s, s.frame[A], OWN, 1),
        _ => Next::Return(s.at(OWN)),
    }
}

/// §20.1.2.7 Object.fromEntries ( iterable ).
fn from_entries(s: &mut Step<'_, '_>) -> Next {
    const OUT: usize = OWN;
    if s.stage() == 1 {
        return Next::Return(s.at(OUT));
    }
    if s.at(A) == Value::UNDEFINED || s.at(A) == Value::NULL {
        let v = s.show(s.at(A));
        return s.type_error(&format!("{v} is not iterable"));
    }
    let above = s.mem.get(s.interpreter.realm).object_prototype;
    let out = Value::object(s.interpreter.new_object(s.mem, above));
    s.set(OUT, out);
    s.run(Machine::AddEntries, [out, s.at(A), Value::HOLE], OWN + 1, 1)
}

/// §20.1.2.8 Object.getOwnPropertyDescriptor ( O, P ).
fn own_property(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => {
            let r = need!(s.to_object(s.frame[A]));
            s.set(A, Value::object(r));
            s.name_among(A, B, Machine::OwnNameIn, Assumed::In, 3)
                .unwrap_or_else(|| s.convert(Unary::Key, B, 1))
        }
        3 if s.at(B) == Value::HOLE => Next::Return(Value::UNDEFINED),
        3 => s.to(1),
        1 => {
            let kept = s.key(B).kept();
            proxy::own_of(s, s.frame[A], kept, OWN, 2)
        }
        _ => {
            let own = s.at(OWN);
            if own == Value::UNDEFINED {
                return Next::Return(own);
            }
            let own = descriptor_of(s.mem, own);
            Next::Return(from_descriptor(s.interpreter, s.mem, &own))
        }
    }
}

/// §20.1.2.9 Object.getOwnPropertyDescriptors ( O ).
fn own_properties(s: &mut Step<'_, '_>) -> Next {
    const KEYS: usize = OWN;
    const OUT: usize = OWN + 1;
    const AT: usize = OWN + 2;
    const NOW: usize = OWN + 3;
    match s.stage() {
        0 => {
            let r = need!(s.to_object(s.frame[A]));
            s.set(A, Value::object(r));
            let above = s.mem.get(s.interpreter.realm).object_prototype;
            let out = Value::object(s.interpreter.new_object(s.mem, above));
            s.set(OUT, out);
            s.set(AT, Value::int(0));
            s.run(
                Machine::Keys,
                [Value::object(r), Value::int(i32::from(ALL))],
                KEYS,
                1,
            )
        }
        1 => {
            let at = s.number(AT) as u32;
            match s.mem.get(s.row(KEYS)).cells.get(s.mem, at) {
                Some(kept) => proxy::own_of(s, s.frame[A], kept, NOW, 2),
                None => Next::Return(s.at(OUT)),
            }
        }
        _ => {
            let at = s.number(AT) as u32;
            s.set_number(AT, f64::from(at + 1));
            let kept = s
                .mem
                .get(s.row(KEYS))
                .cells
                .get(s.mem, at)
                .expect("just read");
            let own = s.at(NOW);
            if own != Value::UNDEFINED {
                let own = descriptor_of(s.mem, own);
                let own = from_descriptor(s.interpreter, s.mem, &own);
                let out = s.object(OUT);
                s.interpreter
                    .define_own(s.mem, out, Key::from_kept(kept), own, PLAIN);
            }
            s.to(1)
        }
    }
}

/// §20.1.2.11.1 GetOwnPropertyKeys ( O, type ): the array of them.
fn own_keys(s: &mut Step<'_, '_>, wanted: u8) -> Next {
    match s.stage() {
        0 => {
            let r = need!(s.to_object(s.frame[A]));
            s.run(
                Machine::Keys,
                [Value::object(r), Value::int(i32::from(wanted))],
                OWN,
                1,
            )
        }
        _ => s.run_last(Machine::KeysArray, [s.at(OWN)]),
    }
}

/// The array of the keys in a `Row`, as script has them.
pub fn keys_array(s: &mut Step<'_, '_>) -> Next {
    use crate::machine::{A, B, C};
    if s.stage() == 0 {
        let out = s.array(List::default());
        s.set(C, Value::int(0));
        return s.give(B, out, 1);
    }
    let (keys, out) = (*s.mem.get(s.row(A)).cells, s.object(B));
    let at = s.number(C) as u32;
    let end = keys.len().min(at + 64);
    for i in at..end {
        let key = Key::from_kept(keys.get(s.mem, i).expect("inside the list")).value(s.mem);
        s.interpreter.push(s.mem, out, key);
    }
    s.work.charge(u64::from(end - at));
    s.set_number(C, f64::from(end));
    if end == keys.len() {
        Next::Return(s.at(B))
    } else {
        Next::More
    }
}

fn own_names(s: &mut Step<'_, '_>) -> Next {
    own_keys(s, TEXTS)
}

fn own_symbols(s: &mut Step<'_, '_>) -> Next {
    own_keys(s, SYMBOLS)
}

/// §20.1.2.12 Object.getPrototypeOf ( O ).
fn prototype_of(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => {
            let r = need!(s.to_object(s.frame[A]));
            proxy::prototype_of(s, Value::object(r), OWN, 1)
        }
        _ => Next::Return(s.at(OWN)),
    }
}

/// §20.1.2.23 Object.setPrototypeOf ( O, proto ).
fn set_prototype_of(s: &mut Step<'_, '_>) -> Next {
    let (of, to) = (s.at(A), s.at(B));
    match s.stage() {
        0 => {
            if of == Value::UNDEFINED || of == Value::NULL {
                return s.type_error("Object.setPrototypeOf called on null or undefined");
            }
            if to.as_object().is_none() && to != Value::NULL {
                let v = s.show(to);
                return s.type_error(&format!(
                    "Object prototype may only be an Object or null: {v}"
                ));
            }
            if of.as_object().is_none() {
                return Next::Return(of);
            }
            s.run(Machine::ProxySetPrototype, [of, to], OWN, 1)
        }
        _ if s.at(OWN) == Value::FALSE => refuse_prototype(s, of),
        _ => Next::Return(of),
    }
}

fn refuse_prototype(s: &mut Step<'_, '_>, of: Value) -> Next {
    let r = of.as_object().expect("an object");
    let object = s.mem.get(r);
    if object.is(Class::Proxy) {
        return s.type_error("'setPrototypeOf' on proxy: trap returned falsish");
    }
    if object.has(flag::FIXED) {
        let v = s.show(of);
        return s.type_error(&format!("{v} is not extensible"));
    }
    if r == s.mem.get(s.interpreter.realm).object_prototype {
        return s.type_error(
            "Immutable prototype object 'Object.prototype' cannot have their prototype set",
        );
    }
    s.type_error("Cyclic __proto__ value")
}

/// §20.1.2.13 Object.groupBy ( items, callback ) and §24.1.2.1 Map.groupBy: §7.3.36 GroupBy ( items, callback, keyCoercion ).
fn group_by(s: &mut Step<'_, '_>) -> Next {
    const GROUPS: usize = OWN;
    match s.stage() {
        0 => {
            let groups = Map::new(s.mem);
            let groups = Value::handle::<{ crate::object::tag::STATE }, _>(groups);
            s.set(GROUPS, groups);
            s.run(
                Machine::Group,
                [s.at(A), s.at(B), groups, Value::TRUE],
                OWN + 1,
                1,
            )
        }
        _ => {
            let map = s
                .at(GROUPS)
                .as_handle::<{ crate::object::tag::STATE }, Map>();
            let map = map.expect("the groups");
            let out = s.interpreter.new_object(s.mem, Default::default());
            // Residual: the object is made of its groups in one step. The diff that keeps the place in a cell lets it rest;
            // until then a million groups take one step.
            for position in 0..s.mem.get(map).end() {
                let entry = Map::entry(s.mem, map, position).expect("nothing was taken out");
                let key = Key::from_kept(entry.key);
                s.interpreter
                    .define_own(s.mem, out, key, entry.value, PLAIN);
            }
            Next::Return(Value::object(out))
        }
    }
}

/// §20.1.2.14 Object.hasOwn ( O, P ).
fn has_own(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => {
            let r = need!(s.to_object(s.frame[A]));
            s.set(A, Value::object(r));
            s.name_among(A, B, Machine::OwnNameIn, Assumed::In, 3)
                .unwrap_or_else(|| s.convert(Unary::Key, B, 1))
        }
        3 if s.at(B) == Value::HOLE => Next::Return(Value::FALSE),
        3 => s.to(1),
        1 => {
            let kept = s.key(B).kept();
            proxy::own_of(s, s.frame[A], kept, OWN, 2)
        }
        _ => s.return_boolean(s.at(OWN) != Value::UNDEFINED),
    }
}

fn has_own_quickly(call: &mut Call<'_, '_>) -> Option<Value> {
    let r = call.this.as_object()?;
    let key = call.argument(0);
    let of = call.mem.get(r);
    if of.is(Class::Proxy)
        || of.is(Class::Namespace)
        || matches!(operate::kind(key), Kind::Object(_) | Kind::Unknown(_))
    {
        return None;
    }
    let key = call.interpreter.key(call.mem, key);
    if call.interpreter.asks_name(call.mem, r, key).is_some() {
        return None;
    }
    let has = call.interpreter.own(call.mem, r, key).is_some();
    (has || !Spot::may_have(call.mem, r, key)).then(|| Value::boolean(has))
}

/// §20.1.3.2 Object.prototype.hasOwnProperty ( V ).
fn has_own_property(s: &mut Step<'_, '_>) -> Next {
    const OF: usize = OWN;
    match s.stage() {
        0 if unknown::known(s.mem, s.at(A)).is_none() => {
            let r = need!(s.to_object(s.frame[THIS]));
            s.set(OF, Value::object(r));
            s.name_among(OF, A, Machine::OwnNameIn, Assumed::In, 3)
                .unwrap_or_else(|| s.convert(Unary::Key, A, 1))
        }
        0 => s.convert(Unary::Key, A, 1),
        3 if s.at(A) == Value::HOLE => Next::Return(Value::FALSE),
        3 => s.to(1),
        1 => {
            let r = need!(s.to_object(s.frame[THIS]));
            let kept = s.key(A).kept();
            proxy::own_of(s, Value::object(r), kept, OWN, 2)
        }
        _ => s.return_boolean(s.at(OWN) != Value::UNDEFINED),
    }
}

/// §20.1.3.4 Object.prototype.propertyIsEnumerable ( V ).
fn is_enumerable(s: &mut Step<'_, '_>) -> Next {
    if s.stage() != 2 {
        return has_own_property(s);
    }
    let own = s.at(OWN);
    let yes = own != Value::UNDEFINED && descriptor_of(s.mem, own).enumerable == Some(true);
    s.return_boolean(yes)
}

/// §20.1.3.3 Object.prototype.isPrototypeOf ( V ).
fn is_prototype_of(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => {
            if s.at(A).as_object().is_none() {
                return Next::Return(Value::FALSE);
            }
            let r = need!(s.to_object(s.frame[THIS]));
            s.give(THIS, Value::object(r), 1)
        }
        1 => {
            s.work.charge(1);
            proxy::prototype_of(s, s.frame[A], A, 2)
        }
        _ if s.at(A) == Value::NULL => Next::Return(Value::FALSE),
        _ if s.at(A) == s.at(THIS) => Next::Return(Value::TRUE),
        _ => s.to(1),
    }
}

/// §20.1.3.5 Object.prototype.toLocaleString ( ).
fn to_locale_text(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => s.get_name(s.at(THIS), Name::TO_STRING, OWN, 1),
        _ => {
            let method = need!(s.callable(s.frame[OWN]));
            super::tail(method, s.at(THIS), crate::call::Args::NONE)
        }
    }
}

/// §7.2.2 IsArray ( argument ) of a proxy.
fn is_array_behind(s: &mut Step<'_, '_>, mut r: Ref<Object>) -> Early<bool> {
    while s.mem.get(r).is(Class::Proxy) {
        let of = s.mem.get(r);
        let target = of.own_cell(0).as_object();
        let Some(target) = target.filter(|_| of.own_cell(1) != Value::NULL) else {
            let why = "Cannot perform 'Object.prototype.toString' on a proxy that has been revoked";
            return Err(s.type_error(why));
        };
        r = target;
        s.work.charge(1);
    }
    Ok(s.mem.get(r).is(Class::Array))
}

/// §20.1.3.6 Object.prototype.toString ( ).
fn to_text(s: &mut Step<'_, '_>) -> Next {
    /// Of a proxy, whether an array is behind it.
    const IS_ARRAY: usize = OWN + 1;
    let this = s.at(THIS);
    let answer = |s: &mut Step<'_, '_>, tag: &str| {
        let text = format!("[object {tag}]");
        Next::Return(text::of_str(s.mem, &text))
    };
    match s.stage() {
        0 => match this {
            Value::UNDEFINED => answer(s, "Undefined"),
            Value::NULL => answer(s, "Null"),
            _ => {
                let r = need!(s.to_object(this));
                s.set(THIS, Value::object(r));
                if s.mem.get(r).is(Class::Proxy) {
                    let is_array = need!(is_array_behind(s, r));
                    s.set(IS_ARRAY, Value::boolean(is_array));
                }
                s.get_name(Value::object(r), Name::TO_STRING_TAG, OWN, 1)
            }
        },
        _ => {
            let tag = s.at(OWN);
            if text::is_text(tag) {
                let (before, after) = (text::of_str(s.mem, "[object "), text::of_str(s.mem, "]"));
                let v = need!(s.join(before, tag));
                return Next::Return(need!(s.join(v, after)));
            }
            let object = s.mem.get(s.object(THIS));
            let name = match object.class() {
                Class::Proxy if s.at(IS_ARRAY) == Value::TRUE => "Array",
                _ => builtin_tag(object),
            };
            answer(s, name)
        }
    }
}

/// The "builtinTag" of an object that is no proxy of an array.
fn builtin_tag(object: &Object) -> &'static str {
    match object.class() {
        Class::Array => "Array",
        _ if object.is_callable() => "Function",
        Class::Arguments => "Arguments",
        Class::Error => "Error",
        Class::Text => "String",
        Class::Date => "Date",
        Class::Regexp => "RegExp",
        Class::Primitive => match operate::kind(object.own_cell(0)) {
            Kind::Number(_) => "Number",
            Kind::Boolean(_) => "Boolean",
            _ => "Object",
        },
        _ => "Object",
    }
}

fn to_text_quickly(call: &mut Call<'_, '_>) -> Option<Value> {
    let r = call.this.as_object()?;
    // An object that nobody gave has another text where this is its own method: see `Interpreter::is_text_of_given`.
    if matches!(call.mem.get(r).class(), Class::Proxy | Class::Json) {
        return None;
    }
    let key = Key::Name(Name::TO_STRING_TAG);
    let tag = match call.interpreter.get(call.mem, r, key) {
        Got::Value(v) if as_unknown(v).is_some() => return None,
        Got::Value(v) if text::is_text(v) => Some(v),
        Got::Value(_) | Got::Absent => None,
        _ => return None,
    };
    call.interpreter.spend(0).then_some(())?;
    let Some(tag) = tag else {
        let text = format!("[object {}]", builtin_tag(call.mem.get(r)));
        return Some(call.text(&text));
    };
    let (before, after) = (call.text("[object "), call.text("]"));
    let v = call.join(before, tag).ok()?;
    call.join(v, after).ok()
}

/// §20.1.3.8.1 get Object.prototype.__proto__.
fn get_proto(s: &mut Step<'_, '_>) -> Next {
    match s.stage() {
        0 => {
            let r = need!(s.to_object(s.frame[THIS]));
            proxy::prototype_of(s, Value::object(r), OWN, 1)
        }
        _ => Next::Return(s.at(OWN)),
    }
}

/// §20.1.3.8.2 set Object.prototype.__proto__.
fn set_proto(s: &mut Step<'_, '_>) -> Next {
    let (this, to) = (s.at(THIS), s.at(A));
    match s.stage() {
        0 => {
            if this == Value::UNDEFINED || this == Value::NULL {
                return s.type_error("Object.prototype.__proto__ called on null or undefined");
            }
            if this.as_object().is_none() || to.as_object().is_none() && to != Value::NULL {
                return Next::Return(Value::UNDEFINED);
            }
            s.run(Machine::ProxySetPrototype, [this, to], OWN, 1)
        }
        _ if s.at(OWN) == Value::FALSE => refuse_prototype(s, this),
        _ => Next::Return(Value::UNDEFINED),
    }
}

fn define_accessor(s: &mut Step<'_, '_>, getter: bool) -> Next {
    match s.stage() {
        0 => {
            let r = need!(s.to_object(s.frame[THIS]));
            s.set(THIS, Value::object(r));
            let v = s.at(B);
            need!(s.callable(v));
            s.convert(Unary::Key, A, 1)
        }
        1 => {
            let f = Some(s.at(B));
            let to = Descriptor {
                get: f.filter(|_| getter),
                set: f.filter(|_| !getter),
                enumerable: Some(true),
                configurable: Some(true),
                ..Descriptor::default()
            };
            s.define(s.object(THIS), s.key(A), to, 2)
        }
        _ => Next::Return(Value::UNDEFINED),
    }
}

fn define_getter(s: &mut Step<'_, '_>) -> Next {
    define_accessor(s, true)
}

fn define_setter(s: &mut Step<'_, '_>) -> Next {
    define_accessor(s, false)
}

/// §20.1.3.9.3 Object.prototype.__lookupGetter__ ( P ) and §20.1.3.9.4: the first object on the way up that has the key.
fn look_up(s: &mut Step<'_, '_>, getter: bool) -> Next {
    match s.stage() {
        0 => {
            let r = need!(s.to_object(s.frame[THIS]));
            s.set(THIS, Value::object(r));
            s.convert(Unary::Key, A, 1)
        }
        1 => {
            let kept = s.key(A).kept();
            proxy::own_of(s, s.frame[THIS], kept, OWN, 2)
        }
        2 => {
            let own = s.at(OWN);
            if own != Value::UNDEFINED {
                let own = descriptor_of(s.mem, own);
                let f = if getter { own.get } else { own.set };
                return Next::Return(f.unwrap_or(Value::UNDEFINED));
            }
            s.work.charge(1);
            proxy::prototype_of(s, s.frame[THIS], THIS, 3)
        }
        _ if s.at(THIS) == Value::NULL => Next::Return(Value::UNDEFINED),
        _ => s.to(1),
    }
}

fn look_up_getter(s: &mut Step<'_, '_>) -> Next {
    look_up(s, true)
}

fn look_up_setter(s: &mut Step<'_, '_>) -> Next {
    look_up(s, false)
}
