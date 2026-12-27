//! ECMAScript §27.1.3 Iterator, the methods of its prototype and the objects they make.

use crate::builtins::array;
use crate::builtins::{ConstantOf, Native, Role, now, steps, tag};
use crate::convert::Unary;
use crate::keys::ALL;
use crate::machine::native::{A, B, CALLEE, NEW_TARGET, OWN, THIS};
use crate::machine::{Machine, Next, Step};
use crate::need;
use crate::object::{Class, Object, ObjectValue, Row};
use crate::operate;
use crate::property::Key;
use crate::realm::Intrinsic::*;
use crate::store::{Name, PLAIN};
use crate::text;
use renderer_heap::{List, Ref, Value};

const HERE: crate::realm::Intrinsic = IteratorPrototype;

pub const NATIVES: &[Native] = &[
    // §27.1.4.1 Iterator.prototype.constructor and §27.1.4.14 Iterator.prototype [ %Symbol.toStringTag% ]: accessors, since
    // what is under it was written to before it had them. This one stands before the constructor, which leaves it as it is.
    now(HERE, "constructor", 0, |call| {
        let of = call.interpreter.intrinsic(call.mem, IteratorConstructor);
        Ok(Value::object(of))
    })
    .getter(),
    steps(HERE, "constructor", 1, 1, |s| {
        weird_set(s, Name::CONSTRUCTOR)
    })
    .role(Role::Setter),
    steps(Global, "Iterator", 0, 1, |s| {
        let new = s.at(NEW_TARGET);
        if new == Value::UNDEFINED {
            return s.type_error("Constructor Iterator requires 'new'");
        }
        if s.stage() == 0 {
            if new == s.at(CALLEE) {
                return s.type_error("Abstract class Iterator not directly constructable");
            }
            return s.get_name(new, Name::PROTOTYPE, OWN, 1);
        }
        let above = s.class_above(OWN);
        Next::Return(Value::object(s.interpreter.new_object(s.mem, above)))
    })
    .constructor(IteratorConstructor, IteratorPrototype),
    steps(IteratorConstructor, "from", 1, 3, from),
    steps(IteratorConstructor, "concat", 0, 3, concat),
    steps(IteratorConstructor, "zip", 1, 9, |s| zip(s, false)),
    steps(IteratorConstructor, "zipKeyed", 1, 9, |s| zip(s, true)),
    steps(HERE, "map", 1, 2, |s| lazy(s, MAP)),
    steps(HERE, "filter", 1, 2, |s| lazy(s, FILTER)),
    steps(HERE, "flatMap", 1, 2, |s| lazy(s, FLAT_MAP)),
    steps(HERE, "take", 1, 2, |s| lazy(s, TAKE)),
    steps(HERE, "drop", 1, 2, |s| lazy(s, DROP)),
    steps(HERE, "reduce", 1, 6, |s| eager(s, Eager::Reduce)),
    steps(HERE, "toArray", 0, 6, |s| eager(s, Eager::ToArray)),
    steps(HERE, "forEach", 1, 6, |s| eager(s, Eager::Each)),
    steps(HERE, "some", 1, 6, |s| eager(s, Eager::Some)),
    steps(HERE, "every", 1, 6, |s| eager(s, Eager::Every)),
    steps(HERE, "find", 1, 6, |s| eager(s, Eager::Find)),
    steps(HERE, "join", 1, 5, join),
    steps(HERE, "includes", 1, 3, includes),
    now(HERE, "@@toStringTag", 0, |call| Ok(call.text("Iterator"))).getter(),
    steps(HERE, "@@toStringTag", 1, 1, |s| {
        weird_set(s, Name::TO_STRING_TAG)
    })
    .role(Role::Setter),
    // §27.1.4.13 %Iterator.prototype% [ %Symbol.dispose% ] ( ).
    steps(HERE, "@@dispose", 0, 1, |s| match s.stage() {
        0 => s.get_name(s.at(THIS), Name::RETURN, OWN, 1),
        1 => match need!(s.method(OWN)) {
            Some(method) => s.call(method, s.at(THIS), &[], OWN, 2),
            None => Next::Return(Value::UNDEFINED),
        },
        _ => Next::Return(Value::UNDEFINED),
    }),
    steps(IteratorHelperPrototype, "next", 0, 6, next),
    steps(IteratorHelperPrototype, "return", 0, 1, close),
    steps(WrappedIteratorPrototype, "next", 0, 1, |s| {
        match s.stage() {
            0 => {
                let r = need!(wrapped(s, "next"));
                let (iterator, next) = (s.mem.get(r).own_cell(0), s.mem.get(r).own_cell(1));
                if !operate::is_callable(s.mem, next) {
                    return s.uncallable(next);
                }
                s.call(next, iterator, &[], OWN, 1)
            }
            _ => Next::Return(s.at(OWN)),
        }
    }),
    steps(WrappedIteratorPrototype, "return", 0, 1, |s| {
        let r = need!(wrapped(s, "return"));
        let iterator = s.mem.get(r).own_cell(0);
        match s.stage() {
            0 => s.get_name(iterator, Name::RETURN, OWN, 1),
            1 => match need!(s.method(OWN)) {
                Some(method) => s.call(method, iterator, &[], OWN, 2),
                None => {
                    let undefined = Value::UNDEFINED;
                    Next::Return(s.interpreter.iterator_result(s.mem, undefined, true))
                }
            },
            _ => Next::Return(s.at(OWN)),
        }
    }),
];

pub const CONSTANTS: &[ConstantOf] = &[tag(IteratorHelperPrototype, "Iterator Helper")];

/// The cells of a helper.
const KIND: u32 = 0;
/// What it takes from: the iterator and its `next`.
const ITERATOR: u32 = 1;
const NEXT: u32 = 2;
/// The function it calls.
const FUNCTION: u32 = 3;
/// How many it gave, or how many are left to take or to drop.
const COUNT: u32 = 4;
/// Of `flatMap` and `concat` what it is in now, and of `zip` a `Row` of what it takes from.
const INNER: u32 = 5;
const INNER_NEXT: u32 = 6;
const STATE: u32 = 7;

const MAP: i32 = 0;
const FILTER: i32 = 1;
const FLAT_MAP: i32 = 2;
const TAKE: i32 = 3;
const DROP: i32 = 4;
const CONCAT: i32 = 5;
const ZIP: i32 = 6;

const STARTS: i32 = 0;
const RESTS: i32 = 1;
const RUNS: i32 = 2;
const ENDED: i32 = 3;

const NAMES: [&str; 7] = ["map", "filter", "flatMap", "take", "drop", "concat", "zip"];

/// §27.1.4.14.1 SetterThatIgnoresPrototypeProperties ( this, home, p, v ).
fn weird_set(s: &mut Step<'_, '_>, name: Name) -> Next {
    let key = Key::Name(name);
    let this = s.at(THIS);
    match s.stage() {
        0 => {
            let Some(r) = this.as_object() else {
                let name = if name == Name::CONSTRUCTOR {
                    "constructor"
                } else {
                    "[Symbol.toStringTag]"
                };
                return s.type_error(&format!(
                    "set Iterator.prototype.{name} called on non-object"
                ));
            };
            if r == s.interpreter.intrinsic(s.mem, IteratorPrototype) {
                let name = key.value(s.mem);
                let name = s.show(name);
                return s.type_error(&format!(
                    "Cannot assign to read only property '{name}' of object '[object Object]'"
                ));
            }
            crate::proxy::own_of(s, this, key.kept(), OWN, 1)
        }
        1 if s.at(OWN) == Value::UNDEFINED => s.create(s.object(THIS), key, s.at(A), 2),
        1 => s.put(s.object(THIS), key, s.at(A), 2),
        _ => Next::Return(Value::UNDEFINED),
    }
}

fn wrapped(s: &mut Step<'_, '_>, name: &str) -> Result<Ref<Object>, Next> {
    let r = s.at(THIS).as_object();
    let r = r.filter(|r| s.mem.get(*r).is(Class::WrappedIterator));
    r.ok_or_else(|| {
        let v = s.show(s.at(THIS));
        s.type_error(&format!(
            "Method %WrapForValidIteratorPrototype%.{name} called on incompatible receiver {v}"
        ))
    })
}

/// A helper that takes from an iterator.
fn helper(s: &mut Step<'_, '_>, kind: i32, of: [Value; 4], inner: Value) -> Value {
    let above = s.interpreter.intrinsic(s.mem, IteratorHelperPrototype);
    let [iterator, next, function, count] = of;
    let own = [
        Value::int(kind),
        iterator,
        next,
        function,
        count,
        inner,
        Value::HOLE,
        Value::int(STARTS),
    ];
    Value::object(
        s.interpreter
            .object_of(s.mem, Class::IteratorHelper, above, &own),
    )
}

/// The methods that make a helper: §27.1.4.2 drop, §27.1.4.4 filter, §27.1.4.6 flatMap, §27.1.4.8 map and §27.1.4.11 take. What an
/// argument is refused for closes the iterator.
fn lazy(s: &mut Step<'_, '_>, kind: i32) -> Next {
    const NOW: usize = OWN;
    const ERROR: usize = OWN + 1;
    let this = s.at(THIS);
    let counts = matches!(kind, TAKE | DROP);
    match s.stage() {
        0 => {
            if this.as_object().is_none() {
                let name = NAMES[kind as usize];
                return s.type_error(&format!("Iterator.prototype.{name} called on non-object"));
            }
            s.catch_at(5);
            if counts {
                let v = s.at(A);
                s.set(NOW, v);
                return s.convert(Unary::Number, NOW, 1);
            }
            if !operate::is_callable(s.mem, s.at(A)) {
                return s.uncallable(s.frame[A]);
            }
            s.to(2)
        }
        1 => {
            let count = s.number(NOW);
            if count.is_nan() || count.trunc() < 0.0 {
                let v = s.show(s.at(A));
                return s.range_error(&format!("{v} must be positive"));
            }
            s.set_number(NOW, count.trunc());
            s.to(2)
        }
        2 => {
            s.catch_no_more();
            let count = if counts { s.at(NOW) } else { Value::int(0) };
            s.set(ERROR, count);
            s.get_name(this, Name::NEXT, NOW, 3)
        }
        3 => {
            let of = [this, s.at(NOW), s.at(A), s.at(ERROR)];
            Next::Return(helper(s, kind, of, Value::HOLE))
        }
        5 => {
            let thrown = s.caught();
            s.set(ERROR, thrown);
            s.run(Machine::CloseIterator, [this, Value::TRUE], NOW, 6)
        }
        _ => Next::Throw(s.at(ERROR)),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Eager {
    Reduce,
    ToArray,
    Each,
    Some,
    Every,
    Find,
}

/// The methods that take all: §27.1.4.3 every, §27.1.4.5 find, §27.1.4.7 forEach, §27.1.4.9 reduce, §27.1.4.10 some and
/// §27.1.4.12 toArray.
fn eager(s: &mut Step<'_, '_>, how: Eager) -> Next {
    const NEXT_OF: usize = OWN;
    const NOW: usize = OWN + 1;
    const ANSWER: usize = OWN + 2;
    const AT: usize = OWN + 3;
    const OUT: usize = OWN + 4;
    let this = s.at(THIS);
    let name = match how {
        Eager::Reduce => "reduce",
        Eager::ToArray => "toArray",
        Eager::Each => "forEach",
        Eager::Some => "some",
        Eager::Every => "every",
        Eager::Find => "find",
    };
    match s.stage() {
        0 => {
            if this.as_object().is_none() {
                return s.type_error(&format!("Iterator.prototype.{name} called on non-object"));
            }
            s.set(AT, Value::int(0));
            if how == Eager::ToArray {
                let out = s.array(List::default());
                s.set(OUT, out);
            } else if !operate::is_callable(s.mem, s.at(A)) {
                s.catch_at(8);
                return s.uncallable(s.frame[A]);
            }
            s.get_name(this, Name::NEXT, NEXT_OF, 1)
        }
        1 if how == Eager::Reduce => {
            if s.count() > 1 {
                let v = s.at(B);
                return s.give(OUT, v, 3);
            }
            s.run(Machine::StepIterator, [this, s.at(NEXT_OF)], NOW, 2)
        }
        1 => s.to(3),
        2 => {
            let v = s.at(NOW);
            if v == Value::HOLE {
                return s.type_error("Reduce of a done iterator with no initial value");
            }
            s.set(AT, Value::int(1));
            s.give(OUT, v, 3)
        }
        3 => s.run(Machine::StepIterator, [this, s.at(NEXT_OF)], NOW, 4),
        4 => {
            let v = s.at(NOW);
            if v == Value::HOLE {
                return Next::Return(match how {
                    Eager::Reduce | Eager::ToArray => s.at(OUT),
                    Eager::Each | Eager::Find => Value::UNDEFINED,
                    Eager::Some => Value::FALSE,
                    Eager::Every => Value::TRUE,
                });
            }
            if how == Eager::ToArray {
                let out = s.object(OUT);
                s.interpreter.push(s.mem, out, v);
                return s.to(3);
            }
            let at = s.at(AT);
            s.catch_at(8);
            let undefined = Value::UNDEFINED;
            if how == Eager::Reduce {
                return s.call(s.at(A), undefined, &[s.frame[OUT], v, at], ANSWER, 5);
            }
            s.call(s.at(A), undefined, &[v, at], ANSWER, 5)
        }
        5 => {
            let answer = s.at(ANSWER);
            let asks = matches!(how, Eager::Some | Eager::Every | Eager::Find);
            let yes = asks && need!(s.truth(answer));
            s.catch_no_more();
            let at = s.number(AT) + 1.0;
            s.set_number(AT, at);
            let result = match how {
                Eager::Reduce => return s.give(OUT, answer, 3),
                Eager::Some if yes => Value::TRUE,
                Eager::Every if !yes => Value::FALSE,
                Eager::Find if yes => s.at(NOW),
                _ => return s.to(3),
            };
            s.set(OUT, result);
            s.run(Machine::CloseIterator, [this, Value::FALSE], NOW, 6)
        }
        6 => Next::Return(s.at(OUT)),
        8 => {
            let thrown = s.caught();
            s.set(OUT, thrown);
            s.run(Machine::CloseIterator, [this, Value::TRUE], NOW, 9)
        }
        _ => Next::Throw(s.at(OUT)),
    }
}

/// Iterator.prototype.join ( separator ), which Chrome 159 has of the proposal Iterator.prototype.join.
fn join(s: &mut Step<'_, '_>) -> Next {
    const NEXT_OF: usize = OWN;
    const NOW: usize = OWN + 1;
    const OUT: usize = OWN + 2;
    const FIRST: usize = OWN + 3;
    const ERROR: usize = OWN + 4;
    let this = s.at(THIS);
    match s.stage() {
        0 => {
            if this.as_object().is_none() {
                return s.type_error("Iterator.prototype.join called on non-object");
            }
            s.set(OUT, Value::name(Name::EMPTY.0));
            s.set(FIRST, Value::TRUE);
            if s.at(A) == Value::UNDEFINED {
                let comma = text::of_str(s.mem, ",");
                return s.give(A, comma, 1);
            }
            s.catch_at(8);
            s.text_of(A, 1)
        }
        1 => {
            s.catch_no_more();
            s.get_name(this, Name::NEXT, NEXT_OF, 2)
        }
        2 => s.run(Machine::StepIterator, [this, s.at(NEXT_OF)], NOW, 3),
        3 => {
            let v = s.at(NOW);
            if v == Value::HOLE {
                return Next::Return(s.at(OUT));
            }
            if v == Value::UNDEFINED || v == Value::NULL {
                return s.give(NOW, Value::name(Name::EMPTY.0), 4);
            }
            s.catch_at(8);
            s.text_of(NOW, 4)
        }
        4 => {
            s.catch_no_more();
            let mut out = s.at(OUT);
            if s.at(FIRST) == Value::FALSE {
                out = need!(s.join(out, s.frame[A]));
            }
            s.set(FIRST, Value::FALSE);
            let out = need!(s.join(out, s.frame[NOW]));
            s.give(OUT, out, 2)
        }
        8 => {
            let thrown = s.caught();
            s.set(ERROR, thrown);
            s.run(Machine::CloseIterator, [this, Value::TRUE], NOW, 9)
        }
        _ => Next::Throw(s.at(ERROR)),
    }
}

/// Iterator.prototype.includes ( searchElement [ , skippedElements ] ), which Chrome 159 has of the proposal Iterator Includes.
fn includes(s: &mut Step<'_, '_>) -> Next {
    const NEXT_OF: usize = OWN;
    const NOW: usize = OWN + 1;
    const ERROR: usize = OWN + 2;
    let this = s.at(THIS);
    match s.stage() {
        0 => {
            if this.as_object().is_none() {
                return s.type_error("Iterator.prototype.includes called on non-object");
            }
            if s.at(B) == Value::UNDEFINED {
                s.set(B, Value::int(0));
            }
            s.catch_at(8);
            let count = s.at(B).as_number();
            let Some(count) = count.filter(|v| v.is_infinite() || v.trunc() == *v) else {
                return s.type_error("skippedElements argument must be undefined or an integer");
            };
            if count < 0.0 {
                let count = s.show(s.at(B));
                return s.range_error(&format!("{count} must be positive"));
            }
            s.catch_no_more();
            s.get_name(this, Name::NEXT, NEXT_OF, 1)
        }
        1 => s.run(Machine::StepIterator, [this, s.at(NEXT_OF)], NOW, 2),
        2 => {
            let v = s.at(NOW);
            if v == Value::HOLE {
                return Next::Return(Value::FALSE);
            }
            let left = s.number(B);
            if left > 0.0 {
                s.set_number(B, left - 1.0);
                return s.to(1);
            }
            if !need!(array::is_same(s, v, s.frame[A], true)) {
                return s.to(1);
            }
            s.run(Machine::CloseIterator, [this, Value::FALSE], NOW, 3)
        }
        3 => Next::Return(Value::TRUE),
        8 => {
            let thrown = s.caught();
            s.set(ERROR, thrown);
            s.run(Machine::CloseIterator, [this, Value::TRUE], NOW, 9)
        }
        _ => Next::Throw(s.at(ERROR)),
    }
}

/// §7.4.5 GetIteratorFlattenable ( obj, primitiveHandling ): a `Row` of the iterator and its `next`. With a second cell that is
/// true a text is iterated too, and the third names the method for the error, or has a hole.
pub fn flattenable(s: &mut Step<'_, '_>) -> Next {
    use crate::machine::{A, B, C, OWN};
    const NOW: usize = OWN;
    const ITER: usize = OWN + 1;
    let v = s.at(A);
    match s.stage() {
        0 => {
            if v.as_object().is_none() && !(s.at(B) == Value::TRUE && text::is_text(v)) {
                let text = match s.at(C) {
                    Value::HOLE => format!("{} is not iterable", s.show(v)),
                    name => format!("{} called on non-object", s.show(name)),
                };
                return s.type_error(&text);
            }
            s.get_name(v, Name::ITERATOR, NOW, 1)
        }
        1 => match need!(s.method(NOW)) {
            None => s.give(ITER, v, 2),
            Some(method) => s.call(method, v, &[], ITER, 2),
        },
        2 => {
            if s.at(ITER).as_object().is_none() {
                let v = s.show(v);
                return s.type_error(&format!("{v} is not iterable"));
            }
            let v = s.at(ITER);
            s.get_name(v, Name::NEXT, NOW, 3)
        }
        _ => {
            let list = List::default().extend(s.mem, [s.frame[ITER], s.frame[NOW]]);
            Next::Return(Row::value(Row::of(s.mem, list)))
        }
    }
}

fn text_of(s: &Step<'_, '_>, text: &str) -> Value {
    Value::name(s.interpreter.store.name(text).0)
}

/// §27.1.3.2.2 Iterator.from ( O ).
fn from(s: &mut Step<'_, '_>) -> Next {
    const ROW: usize = OWN;
    const NOW: usize = OWN + 1;
    match s.stage() {
        0 => {
            let name = text_of(s, "Iterator.from");
            s.run(Machine::Flattenable, [s.at(A), Value::TRUE, name], ROW, 1)
        }
        1 => {
            let iterator = s.mem.get(s.row(ROW)).cells.get(s.mem, 0);
            let iterator = iterator.expect("the iterator");
            s.set(NOW, iterator);
            let class = Value::object(s.interpreter.intrinsic(s.mem, IteratorConstructor));
            s.run(Machine::HasInstance, [class, iterator], OWN + 2, 2)
        }
        _ if s.at(OWN + 2) == Value::TRUE => Next::Return(s.at(NOW)),
        _ => {
            let next = s.mem.get(s.row(ROW)).cells.get(s.mem, 1);
            let own = [s.at(NOW), next.expect("its next")];
            let above = s.interpreter.intrinsic(s.mem, WrappedIteratorPrototype);
            let class = Class::WrappedIterator;
            Next::Return(Value::object(
                s.interpreter.object_of(s.mem, class, above, &own),
            ))
        }
    }
}

/// Iterator.concat ( ...items ): each argument with its method is asked for before the first is opened.
fn concat(s: &mut Step<'_, '_>) -> Next {
    const ROW: usize = OWN;
    const AT: usize = OWN + 1;
    const NOW: usize = OWN + 2;
    match s.stage() {
        0 => {
            let row = Row::of(s.mem, List::default());
            s.set(ROW, Row::value(row));
            s.set(AT, Value::int(0));
            s.to(1)
        }
        1 => {
            let at = s.number(AT) as usize;
            if at == s.count() {
                let undefined = Value::UNDEFINED;
                let of = [undefined, undefined, undefined, Value::int(0)];
                let row = s.at(ROW);
                // What is open lies in the cells of the iterator, and what is to come in the row.
                return Next::Return(helper(s, CONCAT, of, row));
            }
            let v = s.argument(at);
            if v.as_object().is_none() {
                return s.type_error("Iterator.concat called on non-object");
            }
            s.get_name(v, Name::ITERATOR, NOW, 2)
        }
        _ => {
            let at = s.number(AT);
            let v = s.argument(at as usize);
            let method = s.at(NOW);
            if !operate::is_callable(s.mem, method) {
                let (shown, v) = (s.show(method), s.show(v));
                let is_absent = method == Value::UNDEFINED || method == Value::NULL;
                return s.type_error(&if is_absent {
                    format!("{v} is not iterable")
                } else {
                    format!(
                        "'{shown}' returned for property 'Symbol(Symbol.iterator)' of object '{v}' is not a function"
                    )
                });
            }
            let row = s.row(ROW);
            Row::push(s.mem, row, v);
            Row::push(s.mem, row, method);
            s.set_number(AT, at + 1.0);
            s.to(1)
        }
    }
}

const SHORTEST: i32 = 0;
const LONGEST: i32 = 1;
const STRICT: i32 = 2;

/// Iterator.zip ( iterables [ , options ] ) and Iterator.zipKeyed ( iterables [ , options ] ).
fn zip(s: &mut Step<'_, '_>, keyed: bool) -> Next {
    const MODE: usize = OWN;
    const PADDING: usize = OWN + 1;
    /// A `Row` of threes: the iterator, a hole once it has ended, its `next`, and what stands for it then.
    const ROW: usize = OWN + 2;
    const KEYS: usize = OWN + 3;
    const NOW: usize = OWN + 4;
    const NEXT_OF: usize = OWN + 5;
    const AT: usize = OWN + 6;
    const SOURCE: usize = OWN + 7;
    const ERROR: usize = OWN + 8;
    let name = if keyed {
        "Iterator.zipKeyed"
    } else {
        "Iterator.zip"
    };
    let (of, options) = (s.at(A), s.at(B));
    match s.stage() {
        0 => {
            if of.as_object().is_none() {
                return s.type_error(&format!("{name} called on non-object"));
            }
            let row = Row::of(s.mem, List::default());
            s.set(ROW, Row::value(row));
            s.set(AT, Value::int(0));
            s.set(PADDING, Value::UNDEFINED);
            if options == Value::UNDEFINED {
                return s.give(MODE, Value::UNDEFINED, 1);
            }
            if options.as_object().is_none() {
                return s.type_error("options called on non-object");
            }
            s.get_name(options, Name::MODE, MODE, 1)
        }
        1 => {
            let mode = s.at(MODE);
            let shown = s.show(mode);
            let mode = match &shown[..] {
                "undefined" if mode == Value::UNDEFINED => SHORTEST,
                "shortest" if text::is_text(mode) => SHORTEST,
                "longest" if text::is_text(mode) => LONGEST,
                "strict" if text::is_text(mode) => STRICT,
                _ => {
                    return s.type_error(&format!(
                        "{name} mode must be 'shortest', 'longest', or 'strict'"
                    ));
                }
            };
            s.set(MODE, Value::int(mode));
            if mode == LONGEST {
                return s.get_name(options, Name::PADDING, PADDING, 2);
            }
            s.to(3)
        }
        2 => {
            let padding = s.at(PADDING);
            if padding != Value::UNDEFINED && padding.as_object().is_none() {
                return s.type_error("padding called on non-object");
            }
            s.to(3)
        }
        3 if keyed => s.run(Machine::Keys, [of, Value::int(i32::from(ALL))], KEYS, 10),
        3 => s.run(Machine::GetIterator, [of, Value::FALSE], SOURCE, 4),
        4 => s.get_name(s.at(SOURCE), Name::NEXT, NEXT_OF, 5),
        // Each iterable of `zip`. What goes wrong with one closes those before it, and the source.
        5 => {
            s.catch_at(30);
            s.run(Machine::StepIterator, [s.at(SOURCE), s.at(NEXT_OF)], NOW, 6)
        }
        6 => {
            let v = s.at(NOW);
            if v == Value::HOLE {
                return s.to(20);
            }
            s.catch_at(31);
            s.run(Machine::Flattenable, [v, Value::FALSE], NOW, 7)
        }
        7 => {
            add(s, ROW, NOW);
            s.to(5)
        }
        // Each property of `zipKeyed`, in the order of the keys.
        10 => {
            let keys = *s.mem.get(s.row(KEYS)).cells;
            let at = s.number(AT) as u32;
            let Some(key) = keys.get(s.mem, at) else {
                s.set(AT, Value::int(0));
                return s.to(20);
            };
            s.catch_at(30);
            crate::proxy::own_of(s, of, key, NOW, 11)
        }
        11 => {
            let shown = match s.at(NOW) {
                Value::UNDEFINED => false,
                row => crate::convert::descriptor_of(s.mem, row).enumerable == Some(true),
            };
            if !shown {
                return s.to(14);
            }
            let keys = *s.mem.get(s.row(KEYS)).cells;
            let key = keys.get(s.mem, s.number(AT) as u32).expect("a key");
            s.get(of, Key::from_kept(key), NOW, 12)
        }
        12 if s.at(NOW) == Value::UNDEFINED => s.to(14),
        12 => {
            let v = s.at(NOW);
            s.run(Machine::Flattenable, [v, Value::FALSE], NOW, 13)
        }
        13 => {
            add(s, ROW, NOW);
            let at = s.number(AT);
            s.set_number(AT, at + 1.0);
            s.to(10)
        }
        14 => {
            // A key without an iterable is none of the result's.
            let row = s.row(KEYS);
            let (cells, at) = (*s.mem.get(row).cells, s.number(AT) as u32);
            let left: Vec<Value> = (0..cells.len())
                .filter(|i| *i != at)
                .filter_map(|i| cells.get(s.mem, i))
                .collect();
            let list = List::default().extend(s.mem, left);
            s.mem.edit(row).cells = list;
            s.to(10)
        }
        // The padding: of `longest`, one value for each.
        20 => {
            let count = s.mem.get(s.row(ROW)).cells.len() / 3;
            if s.at(PADDING) == Value::UNDEFINED || count == 0 && keyed {
                return s.to(29);
            }
            s.catch_at(30);
            if keyed {
                return s.to(25);
            }
            s.run(
                Machine::GetIterator,
                [s.at(PADDING), Value::FALSE],
                SOURCE,
                21,
            )
        }
        21 => s.get_name(s.at(SOURCE), Name::NEXT, NEXT_OF, 22),
        22 => {
            let count = s.mem.get(s.row(ROW)).cells.len() / 3;
            if s.number(AT) >= f64::from(count) {
                return s.run(
                    Machine::CloseIterator,
                    [s.at(SOURCE), Value::FALSE],
                    NOW,
                    29,
                );
            }
            s.run(
                Machine::StepIterator,
                [s.at(SOURCE), s.at(NEXT_OF)],
                NOW,
                23,
            )
        }
        23 => {
            let v = s.at(NOW);
            if v == Value::HOLE {
                return s.to(29);
            }
            pad(s, ROW, AT, v);
            s.to(22)
        }
        25 => {
            let keys = *s.mem.get(s.row(KEYS)).cells;
            let Some(key) = keys.get(s.mem, s.number(AT) as u32) else {
                return s.to(29);
            };
            s.get(s.at(PADDING), Key::from_kept(key), NOW, 26)
        }
        26 => {
            let v = s.at(NOW);
            pad(s, ROW, AT, v);
            s.to(25)
        }
        29 => {
            s.catch_no_more();
            let keys = if keyed { s.at(KEYS) } else { Value::HOLE };
            let row = s.at(ROW);
            Next::Return(helper(
                s,
                ZIP,
                [Value::HOLE, Value::HOLE, keys, s.frame[MODE]],
                row,
            ))
        }
        // The error closes what is open, and the source behind it where one of its values was wrong.
        stage @ (30 | 31) => {
            let thrown = s.caught();
            s.set(ERROR, thrown);
            let then = if stage == 31 { 32 } else { 33 };
            s.run(Machine::CloseAll, [s.at(ROW), Value::TRUE], NOW, then)
        }
        32 => s.run(Machine::CloseIterator, [s.at(SOURCE), Value::TRUE], NOW, 33),
        _ => Next::Throw(s.at(ERROR)),
    }
}

/// Adds an iterator that `flattenable` gave.
fn add(s: &mut Step<'_, '_>, row: usize, from: usize) {
    let cells = *s.mem.get(s.row(from)).cells;
    let (iterator, next) = (cells.get(s.mem, 0), cells.get(s.mem, 1));
    let row = s.row(row);
    for v in [iterator, next, Some(Value::UNDEFINED)] {
        Row::push(s.mem, row, v.expect("the iterator and its next"));
    }
}

fn pad(s: &mut Step<'_, '_>, row: usize, at: usize, v: Value) {
    let i = s.number(at);
    let cells = *s.mem.get(s.row(row)).cells;
    cells.set(s.mem, i as u32 * 3 + 2, v);
    s.set_number(at, i + 1.0);
}

/// §7.4.15 IteratorCloseAll ( iters, completion ): the last first, of a `Row` of threes. With a second cell that is true what they
/// throw is not heard, and otherwise the first throw is the result's.
pub fn close_all(s: &mut Step<'_, '_>) -> Next {
    use crate::machine::{A, B, C, OWN};
    const ERROR: usize = OWN;
    const NOW: usize = OWN + 1;
    match s.stage() {
        0 => {
            let count = s.mem.get(s.row(A)).cells.len() / 3;
            s.set(C, Value::int(count as i32));
            s.to(1)
        }
        1 => {
            let at = s.number(C) - 1.0;
            if at < 0.0 {
                return match s.at(ERROR) {
                    Value::HOLE => Next::Return(Value::UNDEFINED),
                    thrown => Next::Throw(thrown),
                };
            }
            s.set_number(C, at);
            let cells = *s.mem.get(s.row(A)).cells;
            let iterator = cells.get(s.mem, at as u32 * 3).expect("three for each");
            if iterator == Value::HOLE {
                return Next::More;
            }
            cells.set(s.mem, at as u32 * 3, Value::HOLE);
            let quiet = s.at(B) == Value::TRUE || s.at(ERROR) != Value::HOLE;
            s.catch_at(2);
            s.run(
                Machine::CloseIterator,
                [iterator, Value::boolean(quiet)],
                NOW,
                3,
            )
        }
        2 => {
            let thrown = s.caught();
            s.set(ERROR, thrown);
            s.to(1)
        }
        _ => {
            s.catch_no_more();
            s.to(1)
        }
    }
}

fn receiver(s: &mut Step<'_, '_>, name: &str) -> Result<Ref<Object>, Next> {
    let r = s.at(THIS).as_object();
    let r = r.filter(|r| s.mem.get(*r).is(Class::IteratorHelper));
    r.ok_or_else(|| {
        let v = s.show(s.at(THIS));
        s.type_error(&format!(
            "Method Iterator Helper.prototype.{name} called on incompatible receiver {v}"
        ))
    })
}

/// §27.1.2.1.1 %IteratorHelperPrototype%.next ( ): the bodies of the closures that the methods give, as one machine.
fn next(s: &mut Step<'_, '_>) -> Next {
    const VALUE: usize = OWN;
    const ANSWER: usize = OWN + 1;
    const ERROR: usize = OWN + 2;
    /// Of `zip`: the values, which one is next, and how many have ended.
    const VALUES: usize = OWN + 3;
    const AT: usize = OWN + 4;
    const OVER: usize = OWN + 5;
    let r = need!(receiver(s, "next"));
    let part = |s: &Step<'_, '_>, cell: u32| s.mem.get(r).own_cell(cell);
    let kind = part(s, KIND).as_int().expect("a helper's kind");
    let source = [part(s, ITERATOR), part(s, NEXT)];
    let inner = [part(s, INNER), part(s, INNER_NEXT)];
    let count = part(s, COUNT);
    // The iterators themselves end the helper by what they throw, and are not closed for it.
    let finish = |s: &mut Step<'_, '_>, v: Value, done: bool| {
        let state = if done { ENDED } else { RESTS };
        s.mem.edit(r).set_own_cell(STATE, Value::int(state));
        Next::Return(s.interpreter.iterator_result(s.mem, v, done))
    };
    let counted = |s: &mut Step<'_, '_>, by: f64| {
        let count = part(s, COUNT).as_number().expect("a count") + by;
        s.mem.edit(r).set_own_cell(COUNT, Value::number(count));
    };
    match s.stage() {
        0 => {
            match part(s, STATE).as_int().expect("a helper's state") {
                RUNS => return s.type_error("Generator is already running"),
                ENDED => {
                    let undefined = Value::UNDEFINED;
                    return Next::Return(s.interpreter.iterator_result(s.mem, undefined, true));
                }
                _ => {}
            }
            s.mem.edit(r).set_own_cell(STATE, Value::int(RUNS));
            s.catch_at(90);
            match kind {
                ZIP => s.to(40),
                CONCAT if source[0] == Value::UNDEFINED => s.to(30),
                FLAT_MAP if inner[0] != Value::HOLE => s.to(22),
                TAKE if count.as_number() == Some(0.0) => {
                    s.run(Machine::CloseIterator, [source[0], Value::FALSE], ANSWER, 3)
                }
                TAKE => {
                    if count.as_number() != Some(f64::INFINITY) {
                        counted(s, -1.0);
                    }
                    s.to(1)
                }
                _ => s.to(1),
            }
        }
        1 => s.run(Machine::StepIterator, source, VALUE, 2),
        2 => {
            let v = s.at(VALUE);
            if v == Value::HOLE {
                if kind == CONCAT {
                    s.mem.edit(r).set_own_cell(ITERATOR, Value::UNDEFINED);
                    return s.to(30);
                }
                return finish(s, Value::UNDEFINED, true);
            }
            match kind {
                TAKE | CONCAT => finish(s, v, false),
                DROP if count.as_number() == Some(0.0) => finish(s, v, false),
                DROP => {
                    if count.as_number() != Some(f64::INFINITY) {
                        counted(s, -1.0);
                    }
                    s.to(1)
                }
                _ => {
                    // What the function throws closes the iterator.
                    s.catch_at(91);
                    let function = part(s, FUNCTION);
                    s.call(function, Value::UNDEFINED, &[v, count], ANSWER, 10)
                }
            }
        }
        3 => finish(s, Value::UNDEFINED, true),
        10 => {
            let answer = s.at(ANSWER);
            match kind {
                MAP => {
                    counted(s, 1.0);
                    finish(s, answer, false)
                }
                FILTER => {
                    let yes = need!(s.truth(answer));
                    counted(s, 1.0);
                    if yes {
                        return finish(s, s.frame[VALUE], false);
                    }
                    s.catch_at(90);
                    s.to(1)
                }
                _ => {
                    let name = text_of(s, "Iterator.prototype.flatMap");
                    let given = [answer, Value::FALSE, name];
                    s.run(Machine::Flattenable, given, ANSWER, 21)
                }
            }
        }
        21 => {
            let cells = *s.mem.get(s.row(ANSWER)).cells;
            let parts = [0, 1].map(|i| cells.get(s.mem, i).expect("the iterator and its next"));
            let object = s.mem.edit(r);
            object.set_own_cell(INNER, parts[0]);
            object.set_own_cell(INNER_NEXT, parts[1]);
            s.to(22)
        }
        22 => {
            s.catch_at(91);
            s.run(Machine::StepIterator, inner, VALUE, 23)
        }
        23 => {
            let v = s.at(VALUE);
            if v != Value::HOLE {
                return finish(s, v, false);
            }
            s.mem.edit(r).set_own_cell(INNER, Value::HOLE);
            counted(s, 1.0);
            s.catch_at(90);
            s.to(1)
        }
        // The next iterable of `concat`.
        30 => {
            let items = *s.mem.get(Row::at(inner[0])).cells;
            let at = count.as_number().expect("a count") as u32;
            let Some((v, method)) = items.get(s.mem, at).zip(items.get(s.mem, at + 1)) else {
                return finish(s, Value::UNDEFINED, true);
            };
            counted(s, 2.0);
            s.call(method, v, &[], VALUE, 31)
        }
        31 => {
            let v = s.at(VALUE);
            if v.as_object().is_none() {
                let v = s.show(v);
                return s.type_error(&format!("{v} is not iterable"));
            }
            s.get_name(v, Name::NEXT, ANSWER, 32)
        }
        32 => {
            let (iterator, next) = (s.at(VALUE), s.at(ANSWER));
            let object = s.mem.edit(r);
            object.set_own_cell(ITERATOR, iterator);
            object.set_own_cell(NEXT, next);
            s.to(1)
        }
        // §7.4.16 and the closure of IteratorZip: one value of each.
        40 => {
            let values = Row::of(s.mem, List::default());
            s.set(VALUES, Row::value(values));
            s.set(AT, Value::int(0));
            s.set(OVER, Value::int(0));
            if s.mem.get(Row::at(inner[0])).cells.is_empty() {
                return finish(s, Value::UNDEFINED, true);
            }
            s.to(41)
        }
        41 => {
            let of = *s.mem.get(Row::at(inner[0])).cells;
            let at = s.number(AT) as u32 * 3;
            if at >= of.len() {
                return s.to(45);
            }
            let part = [0, 1, 2].map(|i| of.get(s.mem, at + i).expect("three for each"));
            if part[0] == Value::HOLE {
                let (values, v) = (s.row(VALUES), part[2]);
                Row::push(s.mem, values, v);
                let next = s.number(AT) + 1.0;
                s.set_number(AT, next);
                return Next::More;
            }
            s.catch_at(92);
            s.run(Machine::StepIterator, [part[0], part[1]], VALUE, 42)
        }
        42 => {
            let of = *s.mem.get(Row::at(inner[0])).cells;
            let at = s.number(AT) as u32;
            let mode = count.as_int().expect("a mode");
            let v = s.at(VALUE);
            let mut value = v;
            if v == Value::HOLE {
                of.set(s.mem, at * 3, Value::HOLE);
                let over = s.number(OVER) + 1.0;
                s.set_number(OVER, over);
                if mode == SHORTEST {
                    s.catch_at(90);
                    return s.run(Machine::CloseAll, [inner[0], Value::FALSE], ANSWER, 3);
                }
                if mode == STRICT && at > 0 {
                    return uneven(s, inner[0]);
                }
                let left = (0..of.len() / 3).any(|i| of.get(s.mem, i * 3) != Some(Value::HOLE));
                if mode == STRICT {
                    s.set(AT, Value::int(1));
                    return s.to(43);
                }
                if !left {
                    return finish(s, Value::UNDEFINED, true);
                }
                value = of.get(s.mem, at * 3 + 2).expect("the padding");
            }
            let values = s.row(VALUES);
            Row::push(s.mem, values, value);
            s.set_number(AT, f64::from(at) + 1.0);
            s.to(41)
        }
        // The first of `strict` has ended: every other has to end now.
        43 => {
            let of = *s.mem.get(Row::at(inner[0])).cells;
            let at = s.number(AT) as u32 * 3;
            if at >= of.len() {
                return finish(s, Value::UNDEFINED, true);
            }
            let part = [0, 1, 2].map(|i| of.get(s.mem, at + i).expect("three for each"));
            s.catch_at(92);
            s.run(Machine::StepIterator, [part[0], part[1]], VALUE, 44)
        }
        44 => {
            if s.at(VALUE) != Value::HOLE {
                return uneven(s, inner[0]);
            }
            let of = *s.mem.get(Row::at(inner[0])).cells;
            let at = s.number(AT);
            of.set(s.mem, at as u32 * 3, Value::HOLE);
            s.set_number(AT, at + 1.0);
            s.to(43)
        }
        45 => {
            let row = s.row(VALUES);
            let values = *s.mem.get(row).cells;
            let v = match part(s, FUNCTION) {
                Value::HOLE => {
                    let values = std::mem::take(&mut s.mem.edit(row).cells);
                    s.array(values)
                }
                keys => {
                    let keys = *s.mem.get(Row::at(keys)).cells;
                    let made = s.interpreter.new_object(s.mem, Ref::NONE);
                    for i in 0..keys.len() {
                        let key = Key::from_kept(keys.get(s.mem, i).expect("a key"));
                        let v = values.get(s.mem, i).expect("a value for each");
                        s.interpreter.define_own(s.mem, made, key, v, PLAIN);
                    }
                    Value::object(made)
                }
            };
            finish(s, v, false)
        }
        // A throw: the helper has ended, and what is open is closed unless it threw itself.
        stage @ (90..=92) => {
            let thrown = s.caught();
            s.set(ERROR, thrown);
            s.mem.edit(r).set_own_cell(STATE, Value::int(ENDED));
            match stage {
                91 => s.run(Machine::CloseIterator, [source[0], Value::TRUE], ANSWER, 95),
                92 => {
                    let of = *s.mem.get(Row::at(inner[0])).cells;
                    of.set(s.mem, s.number(AT) as u32 * 3, Value::HOLE);
                    s.run(Machine::CloseAll, [inner[0], Value::TRUE], ANSWER, 95)
                }
                _ => s.to(95),
            }
        }
        _ => Next::Throw(s.at(ERROR)),
    }
}

/// The TypeError of `strict`, behind which the others are closed.
fn uneven(s: &mut Step<'_, '_>, of: Value) -> Next {
    const ANSWER: usize = OWN + 1;
    const ERROR: usize = OWN + 2;
    let text = "Iterators passed to Iterator.zip in 'strict' mode must have the same length";
    let error = s.interpreter.type_error(s.mem, text);
    s.set(ERROR, error);
    s.catch_at(90);
    let r = s.object(THIS);
    s.mem.edit(r).set_own_cell(STATE, Value::int(ENDED));
    s.run(Machine::CloseAll, [of, Value::TRUE], ANSWER, 95)
}

/// §27.1.2.1.2 %IteratorHelperPrototype%.return ( ).
fn close(s: &mut Step<'_, '_>) -> Next {
    const NOW: usize = OWN;
    let r = need!(receiver(s, "return"));
    let part = |s: &Step<'_, '_>, cell: u32| s.mem.get(r).own_cell(cell);
    let kind = part(s, KIND).as_int().expect("a helper's kind");
    let (source, inner) = (part(s, ITERATOR), part(s, INNER));
    match s.stage() {
        0 => {
            let state = part(s, STATE).as_int().expect("a helper's state");
            if state == RUNS {
                return s.type_error("Generator is already running");
            }
            if state == ENDED {
                return s.to(9);
            }
            // One that has given a value runs while it closes what it takes from.
            let now = if state == RESTS { RUNS } else { ENDED };
            s.mem.edit(r).set_own_cell(STATE, Value::int(now));
            s.catch_at(4);
            match kind {
                ZIP => s.run(Machine::CloseAll, [inner, Value::FALSE], NOW, 9),
                CONCAT if source == Value::UNDEFINED => s.to(9),
                FLAT_MAP if inner != Value::HOLE => {
                    s.catch_at(2);
                    s.run(Machine::CloseIterator, [inner, Value::FALSE], NOW, 1)
                }
                _ => s.run(Machine::CloseIterator, [source, Value::FALSE], NOW, 9),
            }
        }
        1 => {
            s.catch_at(4);
            s.run(Machine::CloseIterator, [source, Value::FALSE], NOW, 9)
        }
        // The inner one threw: the outer is closed without a hearing.
        2 => {
            let thrown = s.caught();
            s.set(CALLEE, thrown);
            s.run(Machine::CloseIterator, [source, Value::TRUE], NOW, 3)
        }
        3 => {
            s.mem.edit(r).set_own_cell(STATE, Value::int(ENDED));
            Next::Throw(s.at(CALLEE))
        }
        4 => {
            let thrown = s.caught();
            s.mem.edit(r).set_own_cell(STATE, Value::int(ENDED));
            Next::Throw(thrown)
        }
        _ => {
            s.mem.edit(r).set_own_cell(STATE, Value::int(ENDED));
            let undefined = Value::UNDEFINED;
            Next::Return(s.interpreter.iterator_result(s.mem, undefined, true))
        }
    }
}
