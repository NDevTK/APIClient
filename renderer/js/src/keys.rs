//! The own keys of objects and what walks them: ECMAScript §10.1.11.1 OrdinaryOwnPropertyKeys ( O ), §7.3.25
//! CopyDataProperties and §14.7.5.9 EnumerateObjectProperties ( O ).

use crate::assumed::Assumed;
use crate::builtins::Names;
use crate::convert::descriptor_of;
use crate::interpret::Interpreter;
use crate::machine::{A, B, C, Machine, Next, OWN, Step};
use crate::map::Map;
use crate::need;
use crate::object::{Class, Object, ObjectValue, Row};
use crate::property::{Got, Key, elements, names_of, reaches, shared, shared_end};
use crate::spot::{self, Sort, Spot};
use crate::store::{DICTIONARY, ENUMERABLE, Name, PLAIN, WRITABLE};
use crate::unknown::{as_unknown, known};
use renderer_heap::{List, Mem, Ref, Value};

/// Which keys are asked for.
pub const TEXTS: u8 = 1;
pub const SYMBOLS: u8 = 2;
/// Only those of enumerable properties.
pub const VISIBLE: u8 = 4;
pub const ALL: u8 = TEXTS | SYMBOLS;

/// Keys a step looks at.
const PIECE: u32 = 128;

impl Interpreter<'_> {
    /// Whether a key of a class is of those asked for.
    fn wants(&self, wanted: u8, name: Name, symbols: bool, attributes: u8) -> bool {
        name.is_symbol() == symbols
            && (wanted & VISIBLE == 0 || attributes & ENUMERABLE != 0)
            && !(symbols && self.is_private(name))
    }

    /// The keys a shape names, texts or symbols, in the order they were added.
    fn shape_keys(&self, mem: &Mem, r: Ref<Object>, wanted: u8, symbols: bool) -> Vec<Value> {
        let keys = self.store.keys(mem.get(r).shape());
        let wants = |key: &(Name, u32, u8)| self.wants(wanted, key.0, symbols, key.2);
        let mut keys: Vec<_> = keys.filter(wants).map(|key| Value::name(key.0.0)).collect();
        keys.reverse();
        keys
    }
}

/// The keys the class itself gives an object: the units of a text, the elements of a typed array.
fn computed(s: &mut Step<'_, '_>, r: Ref<Object>) -> u32 {
    let object = s.mem.get(r);
    match object.class() {
        Class::Platform | Class::NamedElement => {
            let indices = s.interpreter.store.tables.exotic.indices;
            indices(s.interpreter, s.mem, r)
        }
        Class::Text => {
            let length = known(s.mem, object.own_cell(1)).and_then(Value::as_number);
            length.expect("of an unknown text the units were asked for") as u32
        }
        Class::TypedArray => crate::builtins::typed_array::length(s.mem, r).unwrap_or(0) as u32,
        _ => 0,
    }
}

/// The keys as they are kept, in a `Row`: the object and which are wanted.
pub fn keys(s: &mut Step<'_, '_>) -> Next {
    const OUT: usize = OWN;
    const AT: usize = OWN + 1;
    const ALL_OF_PROXY: usize = OWN + 2;
    const NOW: usize = OWN + 3;
    let r = s.object(A);
    let wanted = s.at(B).as_int().expect("which keys") as u8;
    let at = s.at(AT).as_int().unwrap_or(0) as u32;
    let push = |s: &mut Step<'_, '_>, keys: &[Value]| {
        let out = s.row(OUT);
        let cells = std::mem::take(&mut s.mem.edit(out).cells).extend(s.mem, keys.iter().copied());
        s.mem.edit(out).cells = cells;
        s.work.charge(1 + keys.len() as u64);
    };
    match s.stage() {
        0 => {
            need!(s.ask_end(r));
            let out = Row::of(s.mem, List::default());
            s.set(OUT, Row::value(out));
            s.set(AT, Value::int(0));
            if s.mem.get(r).is(Class::Proxy) {
                return s.run(Machine::ProxyKeys, [s.at(A)], ALL_OF_PROXY, 10);
            }
            if wanted & TEXTS == 0 {
                return s.to(5);
            }
            // One that computes no key goes on with its elements, or without those with what its shape says.
            let is_plain = matches!(
                s.mem.get(r).class(),
                Class::Ordinary | Class::Array | Class::Function
            );
            let has_rows = s.mem.get(r).is(Class::Array) || elements(s.mem, r).is_some();
            s.to(match (is_plain, has_rows) {
                (true, true) => 2,
                (true, false) => 4,
                (false, _) => 1,
            })
        }
        // §10.4.6.11 [[OwnPropertyKeys]] ( ) of a module's namespace: the exports in their order.
        1 if s.mem.get(r).is(Class::Namespace) => {
            let map = crate::modules::exports_of(s.mem, r);
            let store = s.interpreter.store;
            let name = |position| Map::entry(s.mem, map, position).and_then(|e| e.key.as_name());
            let names = (0..s.mem.get(map).end()).filter_map(name);
            let keys: Vec<_> = names.map(|name| Key::of(store, Name(name))).collect();
            // Whether a key is shown is asked of its property.
            for key in keys.iter().filter(|_| wanted & VISIBLE != 0) {
                if s.interpreter.is_early(s.mem, r, *key) {
                    let name = key.value(s.mem);
                    return Next::Throw(s.interpreter.early(s.mem, name));
                }
            }
            let keys: Vec<_> = keys.into_iter().map(Key::kept).collect();
            push(s, &keys);
            s.to(5)
        }
        // The units of an unknown text, of which the path is asked one by one whether it goes on.
        1 if s.mem.get(r).is(Class::Text) && known(s.mem, s.mem.get(r).own_cell(1)).is_none() => {
            if need!(s.ask_whether(reaches(s.mem.get(r).own_cell(1), at))) {
                push(s, &[Key::Index(at).kept()]);
                s.set(AT, Value::number(f64::from(at + 1)));
                return Next::More;
            }
            s.set(AT, Value::int(0));
            s.to(6)
        }
        // What the class computes.
        1 => {
            let end = computed(s, r);
            if at < end {
                let to = end.min(at + PIECE);
                let keys: Vec<_> = (at..to).map(|i| Key::Index(i).kept()).collect();
                push(s, &keys);
                s.set(AT, Value::int(to as i32));
                return Next::More;
            }
            s.set(AT, Value::int(0));
            s.to(6)
        }
        // The names it gives them.
        6 => {
            let names = s.interpreter.store.tables.exotic.names;
            let is_platform = s.mem.get(r).class().is_exotic();
            let names = is_platform.then(|| names(s.interpreter, s.mem, r));
            let map = match names.flatten() {
                Some(Names::Of(map)) => map,
                Some(Names::Hidden(_)) if wanted & VISIBLE != 0 => return s.to(2),
                Some(Names::Are(names) | Names::Hidden(names)) => {
                    let store = s.interpreter.store;
                    let keys = names.into_iter().map(|name| Key::of(store, name).kept());
                    let keys: Vec<_> = keys.collect();
                    push(s, &keys);
                    return s.to(2);
                }
                None => return s.to(2),
            };
            let end = s.mem.get(map).end();
            let to = end.min(at + PIECE);
            let store = s.interpreter.store;
            let keys: Vec<_> = (at..to)
                .filter_map(|position| Map::entry(s.mem, map, position)?.key.as_name())
                .map(|name| Key::of(store, Name(name)).kept())
                .collect();
            push(s, &keys);
            let ended = to == end;
            s.set(AT, Value::int(if ended { 0 } else { to as i32 }));
            if ended { s.to(2) } else { Next::More }
        }
        2 => {
            let Some(of) = elements(s.mem, r) else {
                return s.to(3);
            };
            let is_shared = |mem: &Mem, index| {
                let of = shared(mem, r, index);
                of.is_some_and(|of| wanted & VISIBLE == 0 || of.attributes & ENUMERABLE != 0)
            };
            if let Some(map) = s.mem.get(of).sparse.some() {
                // Residual: the elements that lie far apart are put in order in one step. The diff that sorts a list by a
                // machine without a comparison of the page's takes it; until then a million such keys take one step.
                let mut found: Vec<u32> = (0..s.mem.get(map).end())
                    .filter_map(|position| {
                        let entry = Map::entry(s.mem, map, position)?;
                        let shown = entry.beside.as_int()? as u8 & ENUMERABLE != 0;
                        let index = entry.key.as_number()? as u32;
                        (wanted & VISIBLE == 0 || shown).then_some(index)
                    })
                    .collect();
                found.extend((0..shared_end(s.mem, r)).filter(|i| is_shared(s.mem, *i)));
                found.sort_unstable();
                let keys: Vec<_> = found.into_iter().map(|i| Key::Index(i).kept()).collect();
                push(s, &keys);
                return s.to(3);
            }
            let list = *s.mem.get(of).list;
            let to = list.len().min(at + PIECE);
            let keys: Vec<_> = (at..to)
                .filter(|i| list.get(s.mem, *i) != Some(Value::HOLE) || is_shared(s.mem, *i))
                .map(|i| Key::Index(i).kept())
                .collect();
            push(s, &keys);
            let ended = to == list.len();
            s.set(AT, Value::int(if ended { 0 } else { to as i32 }));
            if ended { s.to(3) } else { Next::More }
        }
        // The length of an array or a text comes before the keys that were added.
        3 => {
            let length = matches!(s.mem.get(r).class(), Class::Array | Class::Text);
            if length && wanted & VISIBLE == 0 {
                push(s, &[Value::name(Name::LENGTH.0)]);
            }
            s.to(4)
        }
        stage @ (4 | 5) => {
            let symbols = stage == 5;
            if symbols && wanted & SYMBOLS == 0 {
                return Next::Return(s.at(OUT));
            }
            let mut ended = true;
            if s.mem.get(r).shape() == DICTIONARY {
                let map = names_of(s.mem, r);
                let end = s.mem.get(map).end();
                let to = end.min(at + PIECE);
                let keys: Vec<_> = (at..to)
                    .filter_map(|position| Map::entry(s.mem, map, position))
                    .filter(|entry| {
                        if as_unknown(entry.key).is_some() {
                            let attributes = entry.beside.as_int().expect("attributes") as u8;
                            return !symbols
                                && (wanted & VISIBLE == 0 || attributes & ENUMERABLE != 0);
                        }
                        let name = entry.key.as_name().or(entry.key.as_symbol());
                        let name = Name(name.expect("a name's entry"));
                        let attributes = entry.beside.as_int().expect("attributes") as u8;
                        s.interpreter.wants(wanted, name, symbols, attributes)
                    })
                    .map(|entry| match as_unknown(entry.key) {
                        Some(_) => s.interpreter.key(s.mem, entry.key).kept(),
                        None => entry.key,
                    })
                    .collect();
                push(s, &keys);
                ended = to == end;
                s.set(AT, Value::int(if ended { 0 } else { to as i32 }));
            } else {
                let keys = s.interpreter.shape_keys(s.mem, r, wanted, symbols);
                push(s, &keys);
            }
            match (ended, symbols) {
                (false, _) => Next::More,
                (true, false) if s.mem.get(r).is(Class::Json) => s.to(7),
                (true, false) => s.to(5),
                (true, true) => Next::Return(s.at(OUT)),
            }
        }
        // The members that another text has there. Some of those that the path was given before are among the names already.
        7 => {
            let out = *s.mem.get(s.row(OUT)).cells;
            let known: Vec<Value> = (0..out.len()).filter_map(|i| out.get(s.mem, i)).collect();
            s.work.charge(spot::price_of_further(s.mem, r, known.len()));
            let given = spot::further(s.interpreter, s.mem, r, &known).map_err(Next::Ask);
            let mut keys: Vec<Value> = need!(given);
            keys.retain(|key| !known.contains(key));
            push(s, &keys);
            s.to(5)
        }
        // The keys a proxy's handler gave: those of the kind asked for, and whether each is enumerable.
        10 => {
            let all = *s.mem.get(s.row(ALL_OF_PROXY)).cells;
            let Some(key) = all.get(s.mem, at) else {
                return Next::Return(s.at(OUT));
            };
            let kind = if key.as_symbol().is_some() {
                SYMBOLS
            } else {
                TEXTS
            };
            if wanted & kind != 0 && wanted & VISIBLE != 0 {
                return s.run(Machine::ProxyGetOwn, [s.at(A), key], NOW, 11);
            }
            if wanted & kind != 0 {
                push(s, &[key]);
            }
            s.set(AT, Value::int(at as i32 + 1));
            Next::More
        }
        _ => {
            let all = *s.mem.get(s.row(ALL_OF_PROXY)).cells;
            let key = all.get(s.mem, at).expect("just read");
            let own = s.at(NOW);
            if own != Value::UNDEFINED && descriptor_of(s.mem, own).enumerable == Some(true) {
                push(s, &[key]);
            }
            s.set(AT, Value::int(at as i32 + 1));
            s.to(10)
        }
    }
}

/// The keys a `for`-`in` visits: those of the object, and of each prototype those that nothing below it has.
pub fn enumerate(s: &mut Step<'_, '_>) -> Next {
    const OUT: usize = OWN;
    const LEVEL: usize = OWN + 1;
    const KEYS: usize = OWN + 2;
    const AT: usize = OWN + 3;
    const ABOVE: usize = OWN + 4;
    match s.stage() {
        0 => {
            need!(s.take_for(A, Sort::Members));
            need!(s.take_sort(A, false, Assumed::ForIn));
            let v = s.at(A);
            let out = Row::of(s.mem, List::default());
            s.set(OUT, Row::value(out));
            if v == Value::UNDEFINED || v == Value::NULL {
                return Next::Return(s.at(OUT));
            }
            let r = need!(s.to_object(v));
            s.set(A, Value::object(r));
            s.give(LEVEL, Value::object(r), 1)
        }
        1 => {
            s.set(AT, Value::int(0));
            let wanted = Value::int(i32::from(TEXTS | VISIBLE));
            s.run(Machine::Keys, [s.at(LEVEL), wanted], KEYS, 2)
        }
        2 => {
            let (keys, out) = (s.row(KEYS), s.row(OUT));
            if s.at(LEVEL) == s.at(A) {
                // Nothing lies below the object itself.
                s.mem.edit(out).cells = std::mem::take(&mut s.mem.edit(keys).cells);
                return s.to(3);
            }
            let keys = *s.mem.get(keys).cells;
            let (level, mut at) = (s.object(LEVEL), s.number(AT) as u32);
            let end = keys.len().min(at + PIECE);
            while at < end {
                let kept = keys.get(s.mem, at).expect("inside the list");
                at += 1;
                s.work.charge(1);
                let mut below = s.object(A);
                let mut hidden = false;
                // Residual: a proxy below hides nothing. The diff that asks its [[GetOwnProperty]] here makes the trap run;
                // until then a key that a proxy and its prototype both have is visited twice.
                while below != level && !hidden && !s.mem.get(below).is(Class::Proxy) {
                    hidden = s
                        .interpreter
                        .own(s.mem, below, Key::from_kept(kept))
                        .is_some();
                    match s.mem.get(below).prototype.some() {
                        Some(above) => below = above,
                        None => break,
                    }
                }
                if !hidden {
                    Row::push(s.mem, out, kept);
                }
            }
            s.set(AT, Value::int(at as i32));
            if at < keys.len() { Next::More } else { s.to(3) }
        }
        3 => {
            let r = s.object(LEVEL);
            if s.mem.get(r).is(Class::Proxy) {
                return s.run(Machine::ProxyGetPrototype, [Value::object(r)], ABOVE, 4);
            }
            let above = s.mem.get(r).prototype.some();
            s.give(ABOVE, above.map_or(Value::NULL, Value::object), 4)
        }
        _ => {
            let above = s.at(ABOVE);
            if above == Value::NULL {
                return Next::Return(s.at(OUT));
            }
            s.give(LEVEL, above, 1)
        }
    }
}

/// An object that a text of JSON spells is copied over another. What the text lacks stays as the target has it, and another text has it: what the
/// target has as nothing yet or as a true or false, such as the settings that a page begins with, is that member's from now on. Any other value
/// is what the page has to say, as the address of a request that it copies a caller's options over, and is taken not to be covered. What the
/// page's own code gives a function covers nothing: `{ dry: true, ...given }` is there for who does not say it.
///
/// Residual. Not covered: an object or an array of the target, and a target that is a dictionary. The next diff builds: the same for an object,
/// whose members are then those of the text's. Absence shows as: a page that keeps its settings in groups, of which no path has another.
pub fn covers(s: &mut Step<'_, '_>, target: Ref<Object>, from: Ref<Object>) {
    if !s.mem.get(from).is(Class::Json) || s.mem.get(target).shape() == DICTIONARY {
        return;
    }
    let source = spot::source(s.interpreter.store, s.mem, Value::object(from));
    if source.is_some_and(|name| spot::is_of_code(&name)) {
        return;
    }
    for kept in (s.interpreter).shape_keys(s.mem, target, ALL | VISIBLE, false) {
        s.work.charge(1);
        let key = Key::from_kept(kept);
        let own = s.interpreter.own(s.mem, target, key);
        let Some(own) = own.filter(|own| own.has(WRITABLE) && !own.is_accessor()) else {
            continue;
        };
        let is_open = [Value::NULL, Value::UNDEFINED, Value::TRUE, Value::FALSE];
        if is_open.contains(&own.value)
            && s.interpreter.own(s.mem, from, key).is_none()
            && let Some(v) = Spot::covers(s.interpreter.store, s.mem, from, key, own.value)
        {
            s.interpreter.define_own(s.mem, target, key, v, PLAIN);
        }
    }
}

/// ECMAScript §7.3.25 CopyDataProperties ( target, source, excludedItems ): the last a `Row` of keys as they are kept.
pub fn copy_properties(s: &mut Step<'_, '_>) -> Next {
    const KEYS: usize = OWN;
    const AT: usize = OWN + 1;
    const NOW: usize = OWN + 2;
    let target = s.object(A);
    match s.stage() {
        0 => {
            need!(s.take_for(B, Sort::Members));
            need!(s.take_sort(B, false, Assumed::Copied));
            let from = s.at(B);
            if from == Value::UNDEFINED || from == Value::NULL {
                return Next::Return(s.at(A));
            }
            let r = need!(s.to_object(from));
            s.set(B, Value::object(r));
            s.set(AT, Value::int(0));
            // A proxy says of each key only when its turn comes whether it is enumerable.
            let wanted = if s.mem.get(r).is(Class::Proxy) {
                ALL
            } else {
                ALL | VISIBLE
            };
            let given = [Value::object(r), Value::int(i32::from(wanted))];
            covers(s, target, r);
            s.run(Machine::Keys, given, KEYS, 1)
        }
        1 => {
            let (keys, from) = (*s.mem.get(s.row(KEYS)).cells, s.object(B));
            let mut at = s.number(AT) as u32;
            let end = at + PIECE;
            while let Some(kept) = keys.get(s.mem, at) {
                if at == end {
                    s.set(AT, Value::int(at as i32));
                    return Next::More;
                }
                s.work.charge(1);
                at += 1;
                if s.at(C) != Value::HOLE {
                    let left_out = *s.mem.get(s.row(C)).cells;
                    if (0..left_out.len()).any(|i| left_out.get(s.mem, i) == Some(kept)) {
                        continue;
                    }
                }
                let key = Key::from_kept(kept);
                if s.mem.get(from).is(Class::Proxy) {
                    s.set(AT, Value::int(at as i32));
                    return s.run(Machine::ProxyGetOwn, [Value::object(from), kept], NOW, 2);
                }
                if let Some(reads) = s.interpreter.reads_own(s.mem, from, key) {
                    s.set(AT, Value::int(at as i32));
                    return s.call(reads, Value::object(from), &[], NOW, 3);
                }
                // A getter that ran for a key before may have changed this one.
                let own = s.interpreter.own(s.mem, from, key);
                let Some(own) = own.filter(|own| own.has(ENUMERABLE)) else {
                    continue;
                };
                match crate::property::got(s.mem, own) {
                    Got::Value(v) if matches!(key, Key::Open(_)) => {
                        s.set(AT, Value::int(at as i32));
                        return s.create(target, key, v, 1);
                    }
                    Got::Value(v) => s.interpreter.define_own(s.mem, target, key, v, PLAIN),
                    Got::Getter(getter) => {
                        s.set(AT, Value::int(at as i32));
                        return s.call(getter, Value::object(from), &[], NOW, 3);
                    }
                    got => unreachable!("an own property gave {got:?}"),
                }
            }
            Next::Return(s.at(A))
        }
        stage => {
            let at = s.number(AT) as u32 - 1;
            let kept = s.mem.get(s.row(KEYS)).cells.get(s.mem, at);
            let key = Key::from_kept(kept.expect("just read"));
            if stage == 2 {
                let own = s.at(NOW);
                if own == Value::UNDEFINED || descriptor_of(s.mem, own).enumerable != Some(true) {
                    return s.to(1);
                }
                return s.get(s.at(B), key, NOW, 3);
            }
            let v = s.at(NOW);
            s.create(target, key, v, 1)
        }
    }
}
