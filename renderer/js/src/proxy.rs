//! ECMAScript §10.5 Proxy Object Internal Methods and Internal Slots. Each begins with the trap of its handler, and without
//! one does the same to the target.

use crate::bytes::Window;
use crate::call::{Args, Invoke};
use crate::convert::{Unary, descriptor_of, descriptor_row, from_descriptor};
use crate::keys::ALL;
use crate::machine::{A, B, C, D, Early, Machine, Next, OWN, Step};
use crate::need;
use crate::object::{Class, Object, ObjectValue, Row, flag};
use crate::operate;
use crate::property::{Descriptor, Key};
use crate::spot::Sort;
use crate::store::Name;
use crate::unknown;
use renderer_heap::{List, Ref, Value};

/// The cell of the machine with the trap, and then with what it returned.
const TRAP: usize = OWN;
const NOW: usize = OWN + 1;
const MORE: usize = OWN + 2;
/// The stage at which what the target answered is in `TRAP`.
const FORWARDED: i32 = 99;

/// The target, the handler and the trap: §10.5.14 ValidateNonRevokedProxy ( proxy ) and GetMethod. The first stage reads
/// the trap; from the second on it is none where the handler has none, and undefined matters no more.
fn trap(s: &mut Step<'_, '_>, name: &str) -> Early<(Value, Value, Option<Value>)> {
    let proxy = s.mem.get(s.object(A));
    let (target, handler) = (proxy.own_cell(0), proxy.own_cell(1));
    match s.stage() {
        0 => {
            if handler == Value::NULL {
                let text = format!("Cannot perform '{name}' on a proxy that has been revoked");
                return Err(s.type_error(&text));
            }
            // The two stay for this call whatever the trap revokes.
            let name = s.interpreter.store.name(name);
            Err(s.get_name(handler, name, TRAP, 1))
        }
        1 => {
            let method = s.at(TRAP);
            if method == Value::UNDEFINED || method == Value::NULL {
                return Ok((target, handler, None));
            }
            if operate::is_callable(s.mem, method) {
                return Ok((target, handler, Some(method)));
            }
            let (method, of) = (s.show(method), s.show(handler));
            Err(s.type_error(&format!(
                "'{method}' returned for property '{name}' of object '{of}' is not a function"
            )))
        }
        FORWARDED => Err(Next::Return(s.at(TRAP))),
        _ => Ok((target, handler, None)),
    }
}

/// The key as script has it.
fn key_value(s: &mut Step<'_, '_>) -> Value {
    s.key(B).value(s.mem)
}

fn object(v: Value) -> Ref<Object> {
    v.as_object().expect("a proxy's target is an object")
}

/// The own property of an object, as a `Row` or undefined.
pub fn own_of(s: &mut Step<'_, '_>, of: Value, kept: Value, into: usize, then: i32) -> Next {
    let r = object(of);
    if s.mem.get(r).is(Class::Proxy) {
        return s.run(Machine::ProxyGetOwn, [of, kept], into, then);
    }
    let key = s.interpreter.key(s.mem, kept);
    if s.interpreter.is_early(s.mem, r, key) {
        let name = key.value(s.mem);
        let text = format!("{} is not defined", s.interpreter.show(s.mem, name));
        let of = crate::realm::Intrinsic::ReferenceErrorPrototype;
        return Next::Throw(s.interpreter.error(s.mem, of, &text));
    }
    if let Some(question) = s.interpreter.asks_name(s.mem, r, key) {
        return Next::Ask(question);
    }
    let mut own = s.interpreter.own_descriptor(s.mem, r, key);
    if own.is_none() && !need!(s.lacks(r, key)) {
        own = s.interpreter.own_descriptor(s.mem, r, key);
    }
    let own = own.map_or(Value::UNDEFINED, |own| descriptor_row(s.mem, &own));
    s.give(into, own, then)
}

pub fn extensible(s: &mut Step<'_, '_>, of: Value, into: usize, then: i32) -> Next {
    let r = object(of);
    if s.mem.get(r).is(Class::Proxy) {
        return s.run(Machine::ProxyIsExtensible, [of], into, then);
    }
    let open = !s.mem.get(r).has(flag::FIXED);
    s.give(into, Value::boolean(open), then)
}

/// The [[GetPrototypeOf]] of any object: an object or null.
pub fn prototype_of(s: &mut Step<'_, '_>, of: Value, into: usize, then: i32) -> Next {
    let r = object(of);
    if s.mem.get(r).is(Class::Proxy) {
        return s.run(Machine::ProxyGetPrototype, [of], into, then);
    }
    let above = s.mem.get(r).prototype.some();
    s.give(into, above.map_or(Value::NULL, Value::object), then)
}

/// The own property of the target that `NOW` has, if there is one.
fn target_own(s: &Step<'_, '_>) -> Option<Descriptor> {
    let own = s.at(NOW);
    (own != Value::UNDEFINED).then(|| descriptor_of(s.mem, own))
}

/// Whether a value differs from that of a property that can neither be configured nor written.
fn differs(s: &Step<'_, '_>, own: &Descriptor, v: Value) -> bool {
    let is = own.value.unwrap_or(Value::UNDEFINED);
    own.writable == Some(false) && !operate::same_value(s.interpreter.store, s.mem, v, is)
}

const TRUISH: &str = "trap returned truish for property";
const ADDS: &str = "trap returned truish for adding property";
const FIXES: &str = "trap returned truish for defining non-configurable property";
const OPEN: &str = " which is either non-existent or configurable in the proxy target";

/// The TypeError of what a trap answered for the key, with what is said around that.
fn refuse_key(s: &mut Step<'_, '_>, trap: &str, before: &str, behind: &str) -> Next {
    let key = key_value(s);
    let key = s.show(key);
    s.type_error(&format!("'{trap}' on proxy: {before} '{key}'{behind}"))
}

/// §10.5.8 [[Get]] ( P, Receiver ).
pub fn get(s: &mut Step<'_, '_>) -> Next {
    let (target, handler, method) = need!(trap(s, "get"));
    match s.stage() {
        1 => {
            let Some(method) = method else {
                let key = s.key(B);
                return s.get_with(target, key, s.at(C), TRAP, FORWARDED);
            };
            let (key, receiver) = (key_value(s), s.at(C));
            s.call(method, handler, &[target, key, receiver], TRAP, 2)
        }
        2 => own_of(s, target, s.at(B), NOW, 3),
        _ => {
            let v = s.at(TRAP);
            if let Some(own) = target_own(s)
                && own.configurable == Some(false)
            {
                if differs(s, &own, v) {
                    let is = own.value.unwrap_or(Value::UNDEFINED);
                    let (is, v) = (s.show(is), s.show(v));
                    let behind = format!(
                        " is a read-only and non-configurable data property on the proxy target but the proxy did not return its actual value (expected '{is}' but got '{v}')"
                    );
                    return refuse_key(s, "get", "property", &behind);
                }
                if own.get == Some(Value::UNDEFINED) && v != Value::UNDEFINED {
                    let v = s.show(v);
                    let behind = format!(
                        " is a non-configurable accessor property on the proxy target and does not have a getter function, but the trap did not return 'undefined' (got '{v}')"
                    );
                    return refuse_key(s, "get", "property", &behind);
                }
            }
            Next::Return(v)
        }
    }
}

/// §10.5.9 [[Set]] ( P, V, Receiver ).
pub fn set(s: &mut Step<'_, '_>) -> Next {
    let (target, handler, method) = need!(trap(s, "set"));
    match s.stage() {
        1 => {
            let (kept, v, receiver) = (s.at(B), s.at(C), s.at(D));
            let Some(method) = method else {
                let given = [target, kept, v, Value::FALSE, receiver];
                return s.run(Machine::PutValue, given, TRAP, FORWARDED);
            };
            let key = key_value(s);
            s.call(method, handler, &[target, key, v, receiver], TRAP, 2)
        }
        2 if !need!(s.truth(s.frame[TRAP])) => Next::Return(Value::FALSE),
        2 => own_of(s, target, s.at(B), NOW, 3),
        _ => {
            if let Some(own) = target_own(s)
                && own.configurable == Some(false)
            {
                let differs = differs(s, &own, s.at(C));
                if differs || own.set == Some(Value::UNDEFINED) {
                    let behind = if differs {
                        " which exists in the proxy target as a non-configurable and non-writable data property with a different value"
                    } else {
                        " which exists in the proxy target as a non-configurable and non-writable accessor property without a setter"
                    };
                    return refuse_key(s, "set", TRUISH, behind);
                }
            }
            Next::Return(Value::TRUE)
        }
    }
}

/// §10.5.7 [[HasProperty]] ( P ).
pub fn has(s: &mut Step<'_, '_>) -> Next {
    let (target, handler, method) = need!(trap(s, "has"));
    match s.stage() {
        1 => {
            let Some(method) = method else {
                return s.has(object(target), s.key(B), TRAP, FORWARDED);
            };
            let key = key_value(s);
            s.call(method, handler, &[target, key], TRAP, 2)
        }
        2 if need!(s.truth(s.frame[TRAP])) => Next::Return(Value::TRUE),
        2 => own_of(s, target, s.at(B), NOW, 3),
        3 => match target_own(s) {
            None => Next::Return(Value::FALSE),
            Some(own) if own.configurable == Some(false) => refuse_key(
                s,
                "has",
                "trap returned falsish for property",
                " which exists in the proxy target as non-configurable",
            ),
            Some(_) => extensible(s, target, NOW, 4),
        },
        _ if s.at(NOW) == Value::FALSE => {
            let behind = " but the proxy target is not extensible";
            refuse_key(s, "has", "trap returned falsish for property", behind)
        }
        _ => Next::Return(Value::FALSE),
    }
}

/// §10.5.10 [[Delete]] ( P ).
pub fn delete(s: &mut Step<'_, '_>) -> Next {
    let (target, handler, method) = need!(trap(s, "deleteProperty"));
    match s.stage() {
        1 => {
            let key = key_value(s);
            let Some(method) = method else {
                let given = [target, key, Value::FALSE];
                return s.run(Machine::Delete, given, TRAP, FORWARDED);
            };
            s.call(method, handler, &[target, key], TRAP, 2)
        }
        2 if !need!(s.truth(s.frame[TRAP])) => Next::Return(Value::FALSE),
        2 => own_of(s, target, s.at(B), NOW, 3),
        3 => match target_own(s) {
            None => Next::Return(Value::TRUE),
            Some(own) if own.configurable == Some(false) => refuse_key(
                s,
                "deleteProperty",
                TRUISH,
                " which is non-configurable in the proxy target",
            ),
            Some(_) => extensible(s, target, NOW, 4),
        },
        _ if s.at(NOW) == Value::FALSE => refuse_key(
            s,
            "deleteProperty",
            TRUISH,
            " but the proxy target is non-extensible",
        ),
        _ => Next::Return(Value::TRUE),
    }
}

/// §10.1.6.2 IsCompatiblePropertyDescriptor ( Extensible, Desc, Current ).
fn is_compatible(
    s: &Step<'_, '_>,
    open: bool,
    to: &Descriptor,
    current: Option<&Descriptor>,
) -> bool {
    let Some(current) = current else {
        return open;
    };
    if current.configurable != Some(false) {
        return true;
    }
    let same = |a: Option<Value>, b: Option<Value>| match (a, b) {
        (Some(a), Some(b)) => operate::same_value(s.interpreter.store, s.mem, a, b),
        (Some(_), None) => false,
        (None, _) => true,
    };
    let changes = to.enumerable.is_some_and(|v| Some(v) != current.enumerable);
    if to.configurable == Some(true) || changes {
        return false;
    }
    if current.is_accessor() {
        return !to.is_data() && same(to.get, current.get) && same(to.set, current.set);
    }
    if to.is_accessor() {
        return false;
    }
    current.writable == Some(true) || to.writable != Some(true) && same(to.value, current.value)
}

/// §10.5.6 [[DefineOwnProperty]] ( P, Desc ): the descriptor as a `Row`.
pub fn define(s: &mut Step<'_, '_>) -> Next {
    let (target, handler, method) = need!(trap(s, "defineProperty"));
    let to = descriptor_of(s.mem, s.at(C));
    match s.stage() {
        1 => {
            let Some(method) = method else {
                let given = [target, s.at(B), s.at(C), Value::TRUE];
                return s.run(Machine::Define, given, TRAP, FORWARDED);
            };
            let key = key_value(s);
            let to = from_descriptor(s.interpreter, s.mem, &to);
            s.call(method, handler, &[target, key, to], TRAP, 2)
        }
        2 if !need!(s.truth(s.frame[TRAP])) => Next::Return(Value::FALSE),
        2 => own_of(s, target, s.at(B), NOW, 3),
        3 => extensible(s, target, MORE, 4),
        _ => {
            let own = target_own(s);
            let fixes = to.configurable == Some(false);
            let open = s.at(MORE) == Value::TRUE;
            let is_fixed = |own: &Descriptor| own.configurable == Some(false);
            let hides = own.as_ref().is_some_and(|own| {
                let writes = own.is_data() && own.writable == Some(true);
                is_fixed(own) && writes && to.writable == Some(false)
            });
            let (before, behind) = if own.is_none() && !open {
                (ADDS, "  to the non-extensible proxy target")
            } else if fixes && !own.as_ref().is_some_and(is_fixed) {
                (FIXES, OPEN)
            } else if !is_compatible(s, open, &to, own.as_ref()) {
                (
                    ADDS,
                    "  that is incompatible with the existing property in the proxy target",
                )
            } else if hides {
                (
                    FIXES,
                    " which cannot be non-writable, unless there exists a corresponding non-configurable, non-writable own property of the target object.",
                )
            } else {
                return Next::Return(Value::TRUE);
            };
            refuse_key(s, "defineProperty", before, behind)
        }
    }
}

/// §10.5.5 [[GetOwnProperty]] ( P ): a descriptor as a `Row`, or undefined.
pub fn get_own(s: &mut Step<'_, '_>) -> Next {
    const NAME: &str = "getOwnPropertyDescriptor";
    let (target, handler, method) = need!(trap(s, NAME));
    match s.stage() {
        1 => {
            let Some(method) = method else {
                return own_of(s, target, s.at(B), TRAP, FORWARDED);
            };
            let key = key_value(s);
            s.call(method, handler, &[target, key], TRAP, 2)
        }
        2 => {
            if s.at(TRAP) != Value::UNDEFINED && s.at(TRAP).as_object().is_none() {
                let before = "trap returned neither object nor undefined for property";
                return refuse_key(s, NAME, before, "");
            }
            own_of(s, target, s.at(B), NOW, 3)
        }
        3 => extensible(s, target, MORE, 4),
        4 => {
            if s.at(TRAP) != Value::UNDEFINED {
                return s.run(Machine::ToDescriptor, [s.at(TRAP)], TRAP, 5);
            }
            let behind = match target_own(s) {
                Some(own) if own.configurable == Some(false) => {
                    " which is non-configurable in the proxy target"
                }
                Some(_) if s.at(MORE) == Value::FALSE => {
                    " which exists in the non-extensible proxy target"
                }
                _ => return Next::Return(Value::UNDEFINED),
            };
            refuse_key(s, NAME, "trap returned undefined for property", behind)
        }
        _ => {
            let mut result = descriptor_of(s.mem, s.at(TRAP));
            // §6.2.6.6 CompletePropertyDescriptor ( Desc ).
            if result.is_accessor() {
                result.get = result.get.or(Some(Value::UNDEFINED));
                result.set = result.set.or(Some(Value::UNDEFINED));
            } else {
                result.value = result.value.or(Some(Value::UNDEFINED));
                result.writable = result.writable.or(Some(false));
            }
            result.enumerable = result.enumerable.or(Some(false));
            result.configurable = result.configurable.or(Some(false));
            let (own, open) = (target_own(s), s.at(MORE) == Value::TRUE);
            let is_fixed = |own: &Descriptor| own.configurable == Some(false);
            let writes = own.as_ref().is_some_and(|own| own.writable == Some(true));
            let (before, behind) = if !is_compatible(s, open, &result, own.as_ref()) {
                (
                    "trap returned descriptor for property",
                    " that is incompatible with the existing property in the proxy target",
                )
            } else if !is_fixed(&result) {
                return Next::Return(descriptor_row(s.mem, &result));
            } else if !own.as_ref().is_some_and(is_fixed) {
                ("trap reported non-configurability for property", OPEN)
            } else if result.writable == Some(false) && writes {
                (
                    "trap reported non-configurable and non-writable for property",
                    " which is non-configurable, writable in the proxy target",
                )
            } else {
                return Next::Return(descriptor_row(s.mem, &result));
            };
            refuse_key(s, NAME, before, behind)
        }
    }
}

/// §10.5.11 [[OwnPropertyKeys]] ( ): a `Row` of keys as they are kept.
pub fn keys(s: &mut Step<'_, '_>) -> Next {
    const OUT: usize = OWN + 3;
    const AT: usize = OWN + 4;
    const OPEN: usize = OWN + 5;
    let (target, handler, method) = need!(trap(s, "ownKeys"));
    let all = Value::int(i32::from(ALL));
    match s.stage() {
        1 => {
            let Some(method) = method else {
                return s.run(Machine::Keys, [target, all], TRAP, FORWARDED);
            };
            s.call(method, handler, &[target], TRAP, 2)
        }
        // §7.3.18 CreateListFromArrayLike ( obj, validElementTypes ).
        2 => {
            if s.at(TRAP).as_object().is_none() {
                return s.type_error("CreateListFromArrayLike called on non-object");
            }
            let out = Row::of(s.mem, List::default());
            s.set(OUT, Row::value(out));
            s.set(AT, Value::int(0));
            s.get_name(s.at(TRAP), Name::LENGTH, NOW, 3)
        }
        3 => s.convert(Unary::Length, NOW, 4),
        4 => {
            let at = s.number(AT);
            if at == s.number(NOW) {
                return extensible(s, target, OPEN, 6);
            }
            s.get(s.at(TRAP), Key::Index(at as u32), MORE, 5)
        }
        5 => {
            let v = s.at(MORE);
            let is_open =
                unknown::known(s.mem, v).is_none() && unknown::sort(s.mem, v) == Some(Sort::Text);
            if !crate::text::is_text(v) && v.as_symbol().is_none() && !is_open {
                let v = s.show(v);
                return s.type_error(&format!("{v} is not a valid property name"));
            }
            let kept = s.interpreter.key(s.mem, v).kept();
            let out = s.row(OUT);
            // Residual: each key is looked for among those before it. The diff that checks them by a map is due once a page
            // has a trap that gives many; until then n keys take n^2 steps that are charged.
            let list = *s.mem.get(out).cells;
            s.work.charge(1 + u64::from(list.len()));
            if (0..list.len()).any(|i| list.get(s.mem, i) == Some(kept)) {
                return s.type_error("'ownKeys' on proxy: trap returned duplicate entries");
            }
            Row::push(s.mem, out, kept);
            let next = s.number(AT) + 1.0;
            s.set_number(AT, next);
            s.to(4)
        }
        6 => s.run(Machine::Keys, [target, all], NOW, 7),
        7 => {
            s.set(AT, Value::int(0));
            s.to(8)
        }
        // Every key of the target that is not configurable has to be there, and with a target that takes no more keys every
        // key, and no other.
        8 => {
            let keys = *s.mem.get(s.row(NOW)).cells;
            let at = s.number(AT) as u32;
            let Some(key) = keys.get(s.mem, at) else {
                let given = s.mem.get(s.row(OUT)).cells.len();
                if s.at(OPEN) == Value::FALSE && given != keys.len() {
                    return s.type_error(
                        "'ownKeys' on proxy: trap returned extra keys but proxy target is non-extensible",
                    );
                }
                return Next::Return(s.at(OUT));
            };
            own_of(s, target, key, MORE, 9)
        }
        _ => {
            let at = s.number(AT) as u32;
            let key = s.mem.get(s.row(NOW)).cells.get(s.mem, at);
            let key = key.expect("just read");
            s.set_number(AT, f64::from(at + 1));
            let own = s.at(MORE);
            let fixed =
                own != Value::UNDEFINED && descriptor_of(s.mem, own).configurable == Some(false);
            if fixed || s.at(OPEN) == Value::FALSE {
                let list = *s.mem.get(s.row(OUT)).cells;
                s.work.charge(1 + u64::from(list.len()));
                if !(0..list.len()).any(|i| list.get(s.mem, i) == Some(key)) {
                    let key = Key::from_kept(key).value(s.mem);
                    let key = s.show(key);
                    let text = format!("'ownKeys' on proxy: trap result did not include '{key}'");
                    return s.type_error(&text);
                }
            }
            s.to(8)
        }
    }
}

/// §10.5.1 [[GetPrototypeOf]] ( ).
pub fn get_prototype(s: &mut Step<'_, '_>) -> Next {
    let (target, handler, method) = need!(trap(s, "getPrototypeOf"));
    match s.stage() {
        1 => match method {
            None => prototype_of(s, target, TRAP, FORWARDED),
            Some(method) => s.call(method, handler, &[target], TRAP, 2),
        },
        2 => {
            if s.at(TRAP).as_object().is_none() && s.at(TRAP) != Value::NULL {
                return s.type_error(
                    "'getPrototypeOf' on proxy: trap returned neither object nor null",
                );
            }
            extensible(s, target, NOW, 3)
        }
        3 if s.at(NOW) == Value::TRUE => Next::Return(s.at(TRAP)),
        3 => prototype_of(s, target, NOW, 4),
        _ if s.at(NOW) != s.at(TRAP) => s.type_error(
            "'getPrototypeOf' on proxy: proxy target is non-extensible but the trap did not return its actual prototype",
        ),
        _ => Next::Return(s.at(TRAP)),
    }
}

/// §10.5.2 [[SetPrototypeOf]] ( V ), and §10.1.2.1 OrdinarySetPrototypeOf ( O, V ) of what is no proxy.
pub fn set_prototype(s: &mut Step<'_, '_>) -> Next {
    let r = s.object(A);
    if !s.mem.get(r).is(Class::Proxy) {
        return set_ordinary_prototype(s, r);
    }
    let (target, handler, method) = need!(trap(s, "setPrototypeOf"));
    let to = s.at(B);
    match s.stage() {
        1 => match method {
            None => s.run(Machine::ProxySetPrototype, [target, to], TRAP, FORWARDED),
            Some(method) => s.call(method, handler, &[target, to], TRAP, 2),
        },
        2 if !need!(s.truth(s.frame[TRAP])) => Next::Return(Value::FALSE),
        2 => extensible(s, target, NOW, 3),
        3 if s.at(NOW) == Value::TRUE => Next::Return(Value::TRUE),
        3 => prototype_of(s, target, NOW, 4),
        _ if s.at(NOW) != to => s.type_error(
            "'setPrototypeOf' on proxy: trap returned truish for setting a new prototype on the non-extensible proxy target",
        ),
        _ => Next::Return(Value::TRUE),
    }
}

/// The object is looked for among those above its new prototype, one a step. §10.4.7.1 SetImmutablePrototype ( O, V ) is
/// that of %Object.prototype%.
fn set_ordinary_prototype(s: &mut Step<'_, '_>, r: Ref<Object>) -> Next {
    let to = s.at(B).as_object().unwrap_or(Ref::NONE);
    if s.stage() == 0 {
        let object = s.mem.get(r);
        if object.prototype == to {
            return Next::Return(Value::TRUE);
        }
        let immutable = r == s.mem.get(s.interpreter.realm).object_prototype;
        if object.has(flag::FIXED) || immutable {
            return Next::Return(Value::FALSE);
        }
        return s.give(TRAP, s.at(B), 1);
    }
    match s.at(TRAP).as_object() {
        Some(at) if at == r => Next::Return(Value::FALSE),
        Some(at) if !s.mem.get(at).is(Class::Proxy) => {
            s.work.charge(1);
            let above = s.mem.get(at).prototype.some();
            s.give(TRAP, above.map_or(Value::NULL, Value::object), 1)
        }
        _ => {
            s.mem.edit(r).prototype = to;
            Next::Return(Value::TRUE)
        }
    }
}

/// §10.5.3 [[IsExtensible]] ( ).
pub fn is_extensible(s: &mut Step<'_, '_>) -> Next {
    let (target, handler, method) = need!(trap(s, "isExtensible"));
    match s.stage() {
        1 => match method {
            None => extensible(s, target, TRAP, FORWARDED),
            Some(method) => s.call(method, handler, &[target], TRAP, 2),
        },
        2 => extensible(s, target, NOW, 3),
        _ => {
            let yes = need!(s.truth(s.frame[TRAP]));
            if Value::boolean(yes) != s.at(NOW) {
                return s.type_error(&format!(
                    "'isExtensible' on proxy: trap result does not reflect extensibility of proxy target (which is '{}')",
                    !yes
                ));
            }
            s.return_boolean(yes)
        }
    }
}

/// §10.5.4 [[PreventExtensions]] ( ), and that of what is no proxy.
pub fn prevent_extensions(s: &mut Step<'_, '_>) -> Next {
    let r = s.object(A);
    if !s.mem.get(r).is(Class::Proxy) {
        if !Window::may_be_fixed(s.mem, r) || s.interpreter.has_names(s.mem, r) {
            return Next::Return(Value::FALSE);
        }
        s.mem.edit(r).raise(flag::FIXED);
        return Next::Return(Value::TRUE);
    }
    let (target, handler, method) = need!(trap(s, "preventExtensions"));
    match s.stage() {
        1 => match method {
            None => s.run(Machine::ProxyPreventExtensions, [target], TRAP, FORWARDED),
            Some(method) => s.call(method, handler, &[target], TRAP, 2),
        },
        2 if !need!(s.truth(s.frame[TRAP])) => Next::Return(Value::FALSE),
        2 => extensible(s, target, NOW, 3),
        _ if s.at(NOW) == Value::TRUE => s.type_error(
            "'preventExtensions' on proxy: trap returned truish but the proxy target is extensible",
        ),
        _ => Next::Return(Value::TRUE),
    }
}

/// §10.5.12 [[Call]] ( thisArgument, argumentsList ) and §10.5.13 [[Construct]] ( argumentsList, newTarget ): the proxy,
/// `this`, new.target and a `Row` of the arguments.
pub fn call(s: &mut Step<'_, '_>) -> Next {
    let constructs = s.at(C) != Value::UNDEFINED;
    if constructs && s.mem.get(s.object(A)).own_cell(2) != Value::int(3) {
        let v = s.show(s.at(A));
        return s.type_error(&format!("{v} is not a constructor"));
    }
    let name = if constructs { "construct" } else { "apply" };
    let (target, handler, method) = need!(trap(s, name));
    match s.stage() {
        1 => {
            let arguments = Args::of_row(s.mem, s.at(D));
            let (this, new_target) = (s.at(B), s.at(C));
            let Some(method) = method else {
                return Next::Tail(Invoke {
                    callee: target,
                    this: if constructs { Value::HOLE } else { this },
                    new_target,
                    arguments,
                });
            };
            // The array is the page's to change, and the row may be another's.
            let list = *s.mem.get(s.row(D)).cells;
            let copy: Vec<_> = (0..list.len()).filter_map(|i| list.get(s.mem, i)).collect();
            let list = List::default().extend(s.mem, copy);
            let array = s.array(list);
            if constructs {
                return s.call(method, handler, &[target, array, new_target], TRAP, 2);
            }
            s.call(method, handler, &[target, this, array], TRAP, 3)
        }
        2 if s.at(TRAP).as_object().is_none() => {
            let v = s.show(s.at(TRAP));
            s.type_error(&format!(
                "'construct' on proxy: trap returned non-object ('{v}')"
            ))
        }
        _ => Next::Return(s.at(TRAP)),
    }
}
