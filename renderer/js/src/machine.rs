//! Built-ins and the engine's own algorithms that call the page or walk what a page can grow, as step machines. A machine
//! has a frame on the world's stack like a function: its operands, how far it is and what it made so far lie there, so
//! a fork copies it, a park keeps it and any thread goes on with it. The interpreter's loop drives it, charges what it
//! says it did and rests when the work given is done.

use crate::interpret::Interpreter;
use crate::object::tag;
use crate::reads;
use crate::store::{Name, Store};
use crate::text::{self, Laying, PIECE};
use crate::unknown::{self, Path, Question};
use renderer_base::Work;
use renderer_content::code::{Compare, Reg};
use renderer_heap::{FRAME, Mem, Ref, Stack, Value};
use std::cmp::Ordering;

/// The cells of a machine's frame that all machines have; the operands follow.
pub mod cell {
    use super::Reg;
    /// Where the machine goes on, a number of its own, 0 at first.
    pub const STAGE: Reg = 1;
    /// What the machine it called returned.
    pub const RESULT: Reg = 2;
    /// Which machine it is, where a function's frame names the function.
    pub const MACHINE: Reg = 3;
    pub const FIRST: Reg = 4;
    /// The code and the place in it of the page's call that ran it, or that ran the machine that called it.
    pub const CODE: Reg = 9;
    pub const AT: Reg = 10;
}

/// What a step came to.
pub enum Next {
    /// There is more to do: another step follows, now or in a later turn.
    More,
    Return(Value),
    /// Runs a machine on these operands, whose result this one finds in `RESULT`.
    Call(Machine, [Value; 3]),
    /// Throws.
    Throw(Value),
    /// Asks what the path has not settled. The step runs again once it has, and finds it settled.
    Ask(Question),
    /// Rests, so that the host does what the native function of this name does with the value. `answer` says what it returns.
    Host {
        call: Name,
        value: Value,
    },
    /// Rests, so that the driver can say what the source holds.
    Source {
        source: Name,
        example: Value,
    },
}

/// A step's hands: the world's records, the machine's frame and the work it has left.
pub struct Step<'a, 's> {
    pub interpreter: &'a mut Interpreter<'s>,
    pub mem: &'a mut Mem,
    pub frame: &'a mut [Value; FRAME],
    pub work: &'a mut Work,
    pub path: Ref<Path>,
}

impl Step<'_, '_> {
    pub fn operands(&self) -> [Value; 3] {
        [self.frame[A], self.frame[B], self.frame[HOW]]
    }

    pub fn set_operand(&mut self, at: usize, value: Value) {
        self.frame[A + at] = value;
    }

    /// The first of the cells that are the machine's own.
    pub fn own(&mut self) -> &mut Value {
        &mut self.frame[AT]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Machine {
    /// Lays the join in `FIRST` flat.
    LayFlat,
    /// Compares the texts in the first two cells: the third says how, by the number of a `Compare`.
    CompareTexts,
    /// The unit of a text at an index, as `Unit` in the third cell says.
    UnitAt,
    /// Reads the source named in the first cell, whose example the second holds.
    ReadSource,
    /// `reads::slice` of the text in the first cell, between the places in the others.
    Slice,
    /// `reads::split` of the text in the first cell at the unit in the second.
    Split,
    /// The host's function that the first cell names, on the value in the second. The third is what the host answered.
    Host,
    /// `reads::decode` of the text in the first cell.
    Decode,
}

/// The form in which a unit is asked for.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Unit {
    /// ECMAScript §10.4.3.5 StringGetOwnProperty ( S, P ): the text of one unit, or undefined past the end.
    Item,
    /// ECMAScript §22.1.3.3 String.prototype.charCodeAt ( pos ): its number, or NaN.
    Code,
}

type Run = fn(&mut Step<'_, '_>) -> Next;
const MACHINES: [(Machine, Run); 8] = [
    (Machine::LayFlat, lay_flat),
    (Machine::CompareTexts, compare_texts),
    (Machine::UnitAt, unit_at),
    (Machine::ReadSource, read_source),
    (Machine::Slice, reads::slice),
    (Machine::Split, reads::split),
    (Machine::Host, host),
    (Machine::Decode, reads::decode),
];

impl Machine {
    /// Cells of the frame: the common ones, three operands, two of its own, and the place of the call.
    pub const CELLS: usize = 11;

    pub fn of(number: i32) -> Machine {
        MACHINES[number as usize].0
    }

    pub fn step(self, step: &mut Step<'_, '_>) -> Next {
        let (machine, run) = MACHINES[self as usize];
        debug_assert_eq!(
            machine, self,
            "the machines stand in another order than their numbers"
        );
        run(step)
    }
}

/// The cells of a machine that begins, its link apart.
pub fn frame(machine: Machine, operands: &[Value; 3]) -> [Value; FRAME] {
    let mut frame = [Value::HOLE; FRAME];
    frame[cell::STAGE as usize] = Value::int(0);
    frame[cell::MACHINE as usize] = Value::int(machine as i32);
    frame[A..A + 3].copy_from_slice(operands);
    frame
}

const A: usize = cell::FIRST as usize;
const B: usize = A + 1;
const HOW: usize = A + 2;
const AT: usize = A + 3;

fn stage(step: &mut Step<'_, '_>) -> i32 {
    step.frame[cell::STAGE as usize]
        .as_int()
        .expect("a machine's stage is a number")
}

fn enter(step: &mut Step<'_, '_>, stage: i32) {
    step.frame[cell::STAGE as usize] = Value::int(stage);
}

fn lay_flat(step: &mut Step<'_, '_>) -> Next {
    let store: &Store = step.interpreter.store;
    let join = step.frame[A];
    if stage(step) == 0 {
        let state = text::lay(store, step.mem, join);
        step.frame[AT] = Value::handle::<{ tag::STATE }, _>(state);
        enter(step, 1);
    }
    let state = step.frame[AT]
        .as_handle::<{ tag::STATE }, Laying>()
        .expect("made in the first stage");
    match text::lay_next(store, step.mem, join, state) {
        Some(units) => {
            step.work.charge(u64::from(units));
            Next::More
        }
        None => Next::Return(join),
    }
}

/// In the first two stages, lays flat what is in pieces.
fn flatten(step: &mut Step<'_, '_>, operand: usize) -> Option<Next> {
    let pieces = text::in_pieces(step.interpreter.store, step.mem, step.frame[operand])?;
    Some(Next::Call(
        Machine::LayFlat,
        [pieces, Value::HOLE, Value::HOLE],
    ))
}

/// Whether two texts in this order compare as `how`, the number of a `Compare`, says.
fn holds(how: i32, order: Ordering) -> bool {
    let is = |compare: Compare| how == compare as i32;
    match order {
        Ordering::Less => {
            is(Compare::Less)
                || is(Compare::LessEqual)
                || is(Compare::NotEqual)
                || is(Compare::StrictNotEqual)
        }
        Ordering::Greater => {
            is(Compare::Greater)
                || is(Compare::GreaterEqual)
                || is(Compare::NotEqual)
                || is(Compare::StrictNotEqual)
        }
        Ordering::Equal => {
            is(Compare::LessEqual)
                || is(Compare::GreaterEqual)
                || is(Compare::Equal)
                || is(Compare::StrictEqual)
        }
    }
}

/// ECMAScript §7.2.13 IsLessThan ( x, y, LeftFirst ), step 3, and the equality of two texts: unit by unit.
fn compare_texts(step: &mut Step<'_, '_>) -> Next {
    let at = stage(step);
    if at < 2 {
        enter(step, at + 1);
        return flatten(step, [A, B][at as usize]).unwrap_or(Next::More);
    }
    let (store, done) = (step.interpreter.store, at as u32 - 2);
    let (a, b) = (step.frame[A], step.frame[B]);
    let (x, y) = (text::len(store, step.mem, a), text::len(store, step.mem, b));
    let count = (PIECE as u32).min(x.min(y) - done) as usize;
    let (mut left, mut right) = ([0; PIECE], [0; PIECE]);
    text::read(store, step.mem, a, done, &mut left[..count]);
    text::read(store, step.mem, b, done, &mut right[..count]);
    step.work.charge(1 + count as u64);
    let order = match left[..count].cmp(&right[..count]) {
        Ordering::Equal if done + count as u32 == x.min(y) => x.cmp(&y),
        Ordering::Equal => {
            enter(step, at + count as i32);
            return Next::More;
        }
        order => order,
    };
    let how = step.frame[HOW].as_int().expect("a comparison's number");
    Next::Return(Value::boolean(holds(how, order)))
}

/// What comes from outside of the page. A driver that asked for it is asked first, and keeps the world as it stands then: the
/// same read goes on from there with another example.
fn read_source(step: &mut Step<'_, '_>) -> Next {
    let source = step.frame[A]
        .as_name()
        .expect("a source is named by a text");
    let source = Name(source);
    if stage(step) == 0 && step.interpreter.asks_sources {
        enter(step, 1);
        return Next::Source {
            source,
            example: step.frame[B],
        };
    }
    Next::Return(unknown::from_outside(
        step.interpreter.store,
        step.mem,
        source,
        step.frame[B],
    ))
}

/// Gives the read of a source that rests on top of the stack another example.
pub fn give(stack: &mut Stack, example: Value) {
    let frame = stack.frame();
    assert_eq!(
        frame[cell::MACHINE as usize],
        Value::int(Machine::ReadSource as i32),
        "an example is given to a read of a source that rests"
    );
    frame[B] = example;
}

/// It asks once with the value and then, where it runs again without an answer, with a hole: a script that the host ran on top
/// of it has ended.
fn host(step: &mut Step<'_, '_>) -> Next {
    let [call, value, answer] = step.operands();
    if answer != Value::HOLE {
        return Next::Return(answer);
    }
    step.set_operand(1, Value::HOLE);
    let call = Name(call.as_name().expect("a function of the host has a name"));
    Next::Host { call, value }
}

/// Says what the host's function on top of the stack returns.
pub fn answer(stack: &mut Stack, value: Value) {
    let frame = stack.frame();
    assert!(
        is_host(frame),
        "an answer goes to a function of the host that rests"
    );
    frame[HOW] = value;
}

/// Whether the frame is that of a function of the host.
pub(crate) fn is_host(frame: &[Value; FRAME]) -> bool {
    frame[cell::MACHINE as usize] == Value::int(Machine::Host as i32)
}

fn unit_at(step: &mut Step<'_, '_>) -> Next {
    if stage(step) == 0 {
        enter(step, 1);
        return flatten(step, A).unwrap_or(Next::More);
    }
    let how = step.frame[HOW].as_int().expect("a form's number");
    let index = step.frame[B].as_int().expect("an index") as u32;
    Next::Return(unit(
        step.interpreter.store,
        step.mem,
        step.frame[A],
        index,
        how == Unit::Code as i32,
    ))
}

/// The unit of a text that is short or flat.
pub fn unit(store: &Store, mem: &mut Mem, v: Value, index: u32, code: bool) -> Value {
    if index >= text::len(store, mem, v) {
        return if code {
            Value::double(f64::NAN)
        } else {
            Value::UNDEFINED
        };
    }
    let mut unit = [0];
    text::read(store, mem, v, index, &mut unit);
    if code {
        Value::int(i32::from(unit[0]))
    } else {
        text::cut(store, mem, v, index, 1)
    }
}
