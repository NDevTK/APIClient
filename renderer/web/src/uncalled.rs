//! A call of a function of the page that nothing in the page was seen to do, for who wants to see what it asks a server for.

use crate::tasks;
use renderer_heap::{List, Value};
use renderer_js::builtins::promise;
use renderer_js::inside;
use renderer_js::machine::{A, B, C, D, Machine, Next, OWN, Step};
use renderer_js::object::{ObjectValue, Row};
use renderer_js::store::{Name, Store};

/// Calls the function in `A` with this `this` in `B` and so many arguments as `D` says, or constructs with it where that is less than none.
/// The arguments are the members `1`, `2` and so on of what the JSON text says that the source of the name in `C` holds, so that any of them
/// may be anything that JSON spells. Nobody hears what it throws or rejects: no listener of the page asked for the call.
///
/// `B` may be the number of the code of a function that nobody made. Then `A` is any function of the same text, and that one is made beside it,
/// with what the source says for the names around it and its `this`: see `renderer_js::inside`.
///
/// Residual. Not covered: an argument that is a function or an object of the page's, and the class whose method it is where nobody made an
/// object of it. The next diff builds: arguments of the sorts that calls of functions of the same shape were seen to give. Absence shows as:
/// a path of such a call that ends at `is not a function` or at a member of undefined.
pub fn call(s: &mut Step<'_, '_>) -> Next {
    const GIVEN: usize = OWN;
    const LIST: usize = OWN + 1;
    const NEXT: usize = OWN + 2;
    let count = s.at(D).as_int().expect("a number of arguments");
    let (is_class, count) = (count < 0, count.max(-count - 1));
    match s.stage() {
        0 => {
            let none = Value::name(s.interpreter.store.name("{}").0);
            s.run(Machine::ReadSource, [s.at(C), none], GIVEN, 1)
        }
        1 => {
            let list = Row::of(s.mem, List::default());
            s.set(LIST, Row::value(list));
            s.run(Machine::ReadJson, [s.at(GIVEN)], GIVEN, 2)
        }
        2 => {
            if let Some(code) = s.at(B).as_int() {
                let (beside, given) = (s.object(A), s.at(GIVEN));
                let made = s.interpreter.make_inside(s.mem, beside, code as u32, given);
                let this = s.interpreter.store.name("this");
                let this = inside::member(s.interpreter, s.mem, given, this);
                s.set(A, Value::object(made));
                s.set(B, this);
            }
            let list = Row::at(s.at(LIST));
            let has = s.mem.get(list).cells.len() as i32;
            if has < count {
                let name = s.interpreter.store.name(&format!("argument {}", has + 1));
                return s.get_name(s.at(GIVEN), name, NEXT, 3);
            }
            let given = *s.mem.get(list).cells;
            let given: Vec<Value> = (0..given.len())
                .filter_map(|i| given.get(s.mem, i))
                .collect();
            s.catch_at(4);
            match is_class {
                true => s.construct(s.at(A), &given, NEXT, 5),
                false => s.call(s.at(A), s.at(B), &given, NEXT, 5),
            }
        }
        3 => {
            let (list, next) = (Row::at(s.at(LIST)), s.at(NEXT));
            Row::push(s.mem, list, next);
            s.to(2)
        }
        4 => {
            s.caught();
            Next::Return(Value::UNDEFINED)
        }
        _ => {
            let result = s.at(NEXT);
            tasks::gave(s.interpreter, s.mem, result);
            if promise::is_promise(s.mem, result) {
                s.interpreter.handle(s.mem, result);
            }
            Next::Return(Value::UNDEFINED)
        }
    }
}

/// Calls the function in `A` with the `this` in `B` in the place of another that the page was about to call. The `Row` in `D` has the arguments
/// of that call, with a hole for each that the source of the name in `C` says, as for [`call`].
pub fn in_place(s: &mut Step<'_, '_>) -> Next {
    const GIVEN: usize = OWN;
    const LIST: usize = OWN + 1;
    const NEXT: usize = OWN + 2;
    match s.stage() {
        0 => {
            let none = Value::name(s.interpreter.store.name("{}").0);
            s.run(Machine::ReadSource, [s.at(C), none], GIVEN, 1)
        }
        1 => {
            let list = Row::of(s.mem, List::default());
            s.set(LIST, Row::value(list));
            s.run(Machine::ReadJson, [s.at(GIVEN)], GIVEN, 2)
        }
        2 => {
            let (list, all) = (Row::at(s.at(LIST)), *s.mem.get(Row::at(s.at(D))).cells);
            loop {
                let at = s.mem.get(list).cells.len();
                match all.get(s.mem, at) {
                    Some(Value::HOLE) => {
                        let name = s.interpreter.store.name(&format!("argument {}", at + 1));
                        return s.get_name(s.at(GIVEN), name, NEXT, 3);
                    }
                    Some(given) => Row::push(s.mem, list, given),
                    None => {
                        let cells = *s.mem.get(list).cells;
                        let given = (0..at).filter_map(|i| cells.get(s.mem, i));
                        let given: Vec<Value> = given.collect();
                        return s.call(s.at(A), s.at(B), &given, NEXT, 4);
                    }
                }
            }
        }
        3 => {
            let (list, next) = (Row::at(s.at(LIST)), s.at(NEXT));
            Row::push(s.mem, list, next);
            s.to(2)
        }
        4 => {
            let call = Value::name(s.interpreter.store.name(GAVE).0);
            s.run(Machine::Host, [call, s.at(NEXT)], GIVEN, 5)
        }
        _ => Next::Return(s.at(NEXT)),
    }
}

/// The host's call that says what a function gave that was called in the place of another.
const GAVE: &str = "gave";

/// Whether the host's call is that one.
pub fn is_gave(store: &Store, call: Name) -> bool {
    call == store.name(GAVE)
}
