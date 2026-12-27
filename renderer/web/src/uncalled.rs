//! A call of a function of the page that nothing in the page was seen to do, for who wants to see what it asks a server for.

use crate::tasks;
use renderer_heap::{List, Value};
use renderer_js::builtins::promise;
use renderer_js::machine::{A, B, C, D, Machine, Next, OWN, Step};
use renderer_js::object::Row;

/// Calls the function in `A` with this `this` in `B` and so many arguments as `D` says, or constructs with it where that is less than none.
/// The arguments are the members `1`, `2` and so on of what the JSON text says that the source of the name in `C` holds, so that any of them
/// may be anything that JSON spells. Nobody hears what it throws or rejects: no listener of the page asked for the call.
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
