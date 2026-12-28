//! From the operand stack to registers: the instructions of a function while it is read.
//!
//! An operand has a register of its own by its height, which it only takes where it has to: one that is a local or a constant is read
//! from there. Whatever two ways of the code come to has every operand in its register.

use crate::module::{Catch, Caught, Function, Handler};
use crate::op::{Op, Row, What};
use crate::types::Type;

/// Where an operand is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Is {
    There,
    Local(u16),
    Constant(u64),
}

#[derive(Clone, Copy, Debug)]
struct Operand {
    row: Row,
    /// Whether it is a vector, which has two registers.
    is_wide: bool,
    /// Its own register, or the first.
    slot: u16,
    is: Is,
}

/// What a call names its function by.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum By {
    Number,
    /// The element on top of the stack.
    Table,
    /// The reference on top of the stack, to a function of this type.
    Reference(u32),
}

/// What has to be told where a label is once that is known.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Fix {
    Op(usize),
    Table(usize, usize),
    /// One of the catches of a handler.
    Catch(usize, usize),
}

/// A place that branches go to: with so many operands below it, and so many that a branch brings.
#[derive(Clone, Debug)]
pub(crate) struct Label {
    height: usize,
    brings: usize,
    /// Where it is, if that is known: a loop's beginning.
    at: Option<u32>,
    fixes: Vec<Fix>,
}

/// A frame has more registers than an instruction names.
#[derive(Debug)]
pub(crate) struct TooMany;

pub(crate) struct Emitter {
    ops: Vec<Op>,
    tables: Vec<Box<[u32]>>,
    handlers: Vec<Handler>,
    stack: Vec<Operand>,
    /// The operands below this one are in their registers.
    settled: usize,
    /// The first register of each row that no operand has, and the most that there were.
    free: [u32; 2],
    most: [u32; 2],
    /// The type and the register of each local, and the operands that may be read from it.
    locals: Vec<(Type, u16)>,
    readers: Vec<Vec<usize>>,
    /// The instructions before this one stay as they are: a label may stand here.
    barrier: usize,
    params: [u16; 2],
}

impl Operand {
    fn width(self) -> u32 {
        1 + u32::from(self.is_wide)
    }
}

fn row_of(of: Type) -> Row {
    if of.is_reference() {
        Row::References
    } else {
        Row::Numbers
    }
}

impl Emitter {
    pub fn new(params: &[Type]) -> Emitter {
        let mut emitter = Emitter {
            ops: Vec::new(),
            tables: Vec::new(),
            handlers: Vec::new(),
            stack: Vec::new(),
            settled: 0,
            free: [0; 2],
            most: [0; 2],
            locals: Vec::new(),
            readers: Vec::new(),
            barrier: 0,
            params: [0; 2],
        };
        params.iter().for_each(|of| emitter.local(*of));
        emitter.params = emitter.free.map(|count| count as u16);
        emitter
    }

    pub fn local(&mut self, of: Type) {
        let row = row_of(of);
        let free = &mut self.free[row as usize];
        // Past 2^16 `finish` refuses the function.
        self.locals.push((of, *free as u16));
        *free += of.width();
        self.most[row as usize] = *free;
        self.readers.push(Vec::new());
    }

    fn put(&mut self, what: What, at: [u16; 3], k: u64) {
        self.ops.push(Op::new(what, at, k));
    }

    fn push(&mut self, of: Type, is: Is) -> u16 {
        let row = row_of(of);
        let free = &mut self.free[row as usize];
        let slot = *free as u16;
        *free += of.width();
        let most = &mut self.most[row as usize];
        *most = (*most).max(*free);
        self.stack.push(Operand {
            row,
            is_wide: of == Type::V128,
            slot,
            is,
        });
        slot
    }

    /// The register that a result goes to.
    fn result(&mut self, of: Type) -> u16 {
        self.push(of, Is::There)
    }

    fn pop(&mut self) -> Operand {
        let operand = self.stack.pop().expect("validation counted it");
        self.free[operand.row as usize] -= operand.width();
        self.settled = self.settled.min(self.stack.len());
        operand
    }

    /// Writes an operand that is elsewhere into the register.
    fn bring(&mut self, operand: Operand, to: u16) {
        let what = match operand.row {
            Row::Numbers if operand.is_wide => What::MoveVector,
            Row::Numbers => What::Move,
            Row::References => What::MoveReference,
        };
        match operand.is {
            Is::There if operand.slot == to => {}
            Is::There => self.put(what, [to, operand.slot, 0], 0),
            Is::Local(from) => self.put(what, [to, from, 0], 0),
            Is::Constant(k) => self.put(What::Constant, [to, 0, 0], k),
        }
    }

    /// The register that an operand is read from, which was just taken from the stack.
    fn register(&mut self, operand: Operand) -> u16 {
        match operand.is {
            Is::There => operand.slot,
            Is::Local(from) => from,
            Is::Constant(k) => {
                self.put(What::Constant, [operand.slot, 0, 0], k);
                operand.slot
            }
        }
    }

    fn read(&mut self) -> u16 {
        let operand = self.pop();
        self.register(operand)
    }

    fn settle_one(&mut self, at: usize) {
        let operand = self.stack[at];
        if operand.is != Is::There {
            self.bring(operand, operand.slot);
            self.stack[at].is = Is::There;
        }
    }

    /// Puts every operand into its register.
    fn settle(&mut self) {
        for at in self.settled..self.stack.len() {
            self.settle_one(at);
        }
        self.settled = self.stack.len();
    }

    pub fn constant(&mut self, k: u64) {
        self.push(Type::I64, Is::Constant(k));
    }

    pub fn constant_vector(&mut self, low: u64, high: u64) {
        let to = self.result(Type::V128);
        self.put(What::Constant, [to, 0, 0], low);
        self.put(What::Constant, [to + 1, 0, 0], high);
    }

    /// An instruction that reads so many operands and writes this. A third one has its register above the number in `k`.
    pub fn vector(&mut self, what: What, count: usize, result: Type, k: u64) {
        let mut at = [0; 3];
        for i in (0..count).rev() {
            at[i] = self.read();
        }
        let to = self.result(result);
        self.put(what, [to, at[0], at[1]], k | u64::from(at[2]) << 32);
    }

    /// `i8x16.shuffle`, by the bytes that name its lanes.
    pub fn shuffle(&mut self, lanes: [u32; 4]) {
        let table = self.tables.len() as u64;
        self.tables.push(Box::new(lanes));
        self.vector(What::VectorShuffle, 2, Type::V128, table);
    }

    pub fn drop(&mut self) {
        self.pop();
    }

    /// The last instruction where nothing goes to behind it and it is the one that made this operand.
    fn maker(&self, operand: Operand) -> Option<Op> {
        let last = self.ops.last().filter(|_| self.ops.len() > self.barrier)?;
        let is_of_it = match operand.is_wide {
            true => last.what.writes_vector(),
            false => last.what.writes() == Some(operand.row),
        };
        let is_it = operand.is == Is::There && last.a == operand.slot && is_of_it;
        is_it.then_some(*last)
    }

    pub fn get_local(&mut self, index: u32) {
        let (of, register) = self.locals[index as usize];
        self.readers[index as usize].push(self.stack.len());
        self.push(of, Is::Local(register));
    }

    /// `local.set`, or with `keeps` `local.tee`.
    pub fn set_local(&mut self, index: u32, keeps: bool) {
        let (of, register) = self.locals[index as usize];
        let row = row_of(of);
        let operand = self.pop();
        let maker = self.maker(operand);
        if maker.is_some() {
            self.ops.pop();
        }
        // What was read of the local before has its old value.
        for at in std::mem::take(&mut self.readers[index as usize]) {
            let is_one = |of: &Operand| of.row == row && of.is == Is::Local(register);
            if self.stack.get(at).is_some_and(is_one) {
                self.settle_one(at);
            }
        }
        match maker {
            Some(op) => self.ops.push(Op { a: register, ..op }),
            None if operand.is == Is::Local(register) => {}
            None => self.bring(Operand { ..operand }, register),
        }
        if keeps {
            self.get_local(index);
        }
    }

    pub fn two(&mut self, what: What, with: What, result: Type) {
        let (second, first);
        let operand = self.pop();
        if let Is::Constant(k) = operand.is {
            first = self.read();
            let to = self.result(result);
            return self.put(with, [to, first, 0], k);
        }
        second = self.register(operand);
        first = self.read();
        let to = self.result(result);
        self.put(what, [to, first, second], 0);
    }

    /// An instruction of one operand, or of none that has registers, with this constant.
    pub fn one(&mut self, what: What, result: Type, k: u64) {
        let from = self.read();
        let to = self.result(result);
        self.put(what, [to, from, 0], k);
    }

    /// An instruction that reads one operand or two.
    pub fn reads(&mut self, what: What, count: usize, result: Type, k: u64) {
        debug_assert!(count <= 2, "a third one has no place");
        self.vector(what, count, result, k);
    }

    /// One that reads so many operands from their registers, and gives a reference.
    pub fn gathers(&mut self, what: What, count: usize, k: u64) {
        let [numbers, references] = self.arguments(count);
        let to = self.result(Type::EXTERN);
        self.put(what, [to, numbers, references], k);
    }

    /// One that reads so many numbers from their registers, the first of which it names, and gives a number, or nothing.
    pub fn atomics(&mut self, what: What, count: usize, result: Option<Type>, k: u64) {
        let [numbers, _] = self.arguments(count);
        let to = result.map_or(0, |result| self.result(result));
        self.put(what, [to, numbers, 0], k);
    }

    /// One that writes no register, and has those that it reads in a table with these numbers behind them.
    pub fn lists(&mut self, what: What, count: usize, with: &[u32]) {
        let mut all: Vec<u32> = (0..count).map(|_| self.read().into()).collect();
        all.reverse();
        all.extend(with);
        self.tables.push(all.into());
        self.put(what, [0; 3], self.tables.len() as u64 - 1);
    }

    /// Asks this of the reference on top of the stack, which stays there: the answer, or with `not` the other one, is behind it.
    pub fn asks(&mut self, what: What, k: u64, not: bool) {
        let operand = *self.stack.last().expect("validation counted it");
        let from = self.register(operand);
        self.none(what, Type::I32, k);
        self.ops.last_mut().expect("just put there").b = from;
        if not {
            self.one(What::I32Eqz, Type::I32, 0);
        }
    }

    /// `br_on_null`: the reference on top of the stack stays there where it is none, and does not go with the branch.
    pub fn branch_on_null(&mut self, label: &mut Label) {
        self.asks(What::IsNull, 0, false);
        let asked = self.pop();
        let of = self.pop();
        self.stack.push(asked);
        self.free[asked.row as usize] += asked.width();
        self.branch_if(label);
        self.stack.push(of);
        self.free[of.row as usize] += of.width();
    }

    pub fn none(&mut self, what: What, result: Type, k: u64) {
        let to = self.result(result);
        self.put(what, [to, 0, 0], k);
    }

    /// One that reads so many operands and writes nothing: the last of them in `c`, the one before it in `b`, and that before in `a`.
    pub fn takes(&mut self, what: What, count: usize, k: u64) {
        let mut at = [0; 3];
        for i in 0..count {
            at[2 - i] = self.read();
        }
        self.put(what, at, k);
    }

    /// The operand with so many above it, a number of 64 bits, becomes one of 32: see `What::Narrow`.
    pub fn narrow(&mut self, depth: usize, how: u16, k: u64) {
        let at = self.stack.len() - 1 - depth;
        let operand = self.stack[at];
        let from = self.register(operand);
        self.put(What::Narrow, [operand.slot, from, how], k);
        self.stack[at].is = Is::There;
    }

    /// The last instruction is one of this memory.
    pub fn of_memory(&mut self, memory: u32) {
        if memory != 0 {
            let last = self.ops.pop().expect("it was just put there");
            self.put(What::Memory, [0; 3], memory.into());
            self.ops.push(last);
            self.put(What::Memory, [0; 3], 0);
        }
    }

    /// `table.grow`: a reference and a number, and a number comes of it.
    pub fn grow(&mut self, k: u64) {
        let count = self.read();
        let of = self.read();
        let to = self.result(Type::I32);
        self.put(What::TableGrow, [to, of, count], k);
    }

    pub fn select(&mut self) {
        let asked = self.read();
        let second = self.read();
        let first = self.pop();
        let Operand { row, is_wide, .. } = first;
        let first = self.register(first);
        let what = match row {
            Row::Numbers if is_wide => What::SelectVector,
            Row::Numbers => What::Select,
            Row::References => What::SelectReference,
        };
        let to = self.result(match row {
            Row::Numbers if is_wide => Type::V128,
            Row::Numbers => Type::I64,
            Row::References => Type::EXTERN,
        });
        self.put(what, [to, first, second], asked.into());
    }

    /// `throw`, whose values stand in their registers.
    pub fn throw(&mut self, tag: u32, params: usize) {
        let [numbers, references] = self.arguments(params);
        self.put(What::Throw, [numbers, 0, references], tag.into());
    }

    /// `rethrow` of the exception in this register, and `throw_ref`.
    pub fn throw_again(&mut self, exception: Option<u16>) {
        let from = exception.unwrap_or_else(|| self.read());
        self.put(What::ThrowReference, [0, from, 0], 0);
    }

    /// What is thrown from here on is this handler's, which stands in so many blocks: its number.
    pub fn guard(&mut self, depth: u32) -> usize {
        let from = self.here();
        self.handlers.push(Handler {
            from,
            to: u32::MAX,
            depth,
            catches: Vec::new(),
        });
        self.handlers.len() - 1
    }

    /// The handler guards nothing from here on, if it did so far.
    pub fn guards_no_more(&mut self, handler: usize) {
        let here = self.here();
        let to = &mut self.handlers[handler].to;
        *to = (*to).min(here);
    }

    /// `catch` and `catch_all` of the block with the label, the values on the stack behind the exception, whose register it gives. `runs`: the
    /// part before comes to its end.
    pub fn catches(
        &mut self,
        label: &mut Label,
        handler: usize,
        (of, values): (Caught, &[Type]),
        runs: bool,
    ) -> u16 {
        if runs {
            self.jump(label);
        }
        self.guards_no_more(handler);
        let to = self.here();
        self.stands(label, &[]);
        let exception = self.result(Type::EXN);
        let at = self.free.map(|free| free as u16);
        values.iter().for_each(|of| {
            self.result(*of);
        });
        self.settled = self.stack.len();
        self.handlers[handler].catches.push(Catch {
            of,
            to,
            at,
            exception: Some(exception),
        });
        exception
    }

    /// `delegate`, behind which its block ends.
    pub fn delegates(&mut self, handler: usize, depth: u32) {
        self.handlers[handler].catches.push(Catch {
            of: Caught::Outside(depth),
            to: 0,
            at: [0; 2],
            exception: None,
        });
    }

    /// A catch of `try_table`, which goes to the label with the values, and with `keeps` with the exception behind them.
    pub fn catches_to(
        &mut self,
        label: &mut Label,
        handler: usize,
        (of, values): (Caught, &[Type]),
        keeps: bool,
    ) {
        let at = self.frees(label.height).map(|free| free as u16);
        let references = values.iter().filter(|of| of.is_reference()).count();
        let exception = keeps.then_some(at[1] + references as u16);
        // A frame has room for them, whatever the label's own code takes.
        let numbers = values.iter().filter(|of| !of.is_reference());
        let numbers = numbers.map(|of| of.width()).sum::<u32>();
        let ends = [numbers, references as u32 + u32::from(keeps)];
        for ((most, at), end) in self.most.iter_mut().zip(at).zip(ends) {
            *most = (*most).max(u32::from(at) + end);
        }
        self.handlers[handler].catches.push(Catch {
            of,
            to: 0,
            at,
            exception,
        });
        let nth = self.handlers[handler].catches.len() - 1;
        self.goes(label, Fix::Catch(handler, nth));
    }

    pub fn trap(&mut self) {
        self.put(What::Trap, [0; 3], 0);
    }

    /// Takes the condition from the stack and writes the branch on it, taken where it holds, or with `not` where it does not. With
    /// `settles` all others are in their registers before it. Its place among the instructions.
    fn branch(&mut self, not: bool, settles: bool) -> usize {
        let operand = self.pop();
        let mut not = not;
        let mut asked = None;
        let mut operand = operand;
        while let Some(op) = self.maker(operand) {
            if op.what == What::I32Eqz {
                self.ops.pop();
                not = !not;
                if op.b == operand.slot {
                    continue;
                }
                operand.is = Is::Local(op.b);
                break;
            }
            if let Some(what) = op.what.fused(not) {
                self.ops.pop();
                let k = if what.compares_constant() {
                    Op::both(0, op.low())
                } else {
                    0
                };
                asked = Some(Op::new(what, [op.b, op.c, 0], k));
            }
            break;
        }
        if settles {
            self.settle();
        }
        let op = asked.unwrap_or_else(|| {
            let register = self.register(operand);
            let what = if not {
                What::BranchUnless
            } else {
                What::BranchIf
            };
            Op::new(what, [register, 0, 0], 0)
        });
        self.ops.push(op);
        self.ops.len() - 1
    }

    /// Says where a branch goes.
    fn aim(&mut self, fix: Fix, to: u32) {
        match fix {
            Fix::Op(at) => {
                let k = &mut self.ops[at].k;
                *k = *k & !u64::from(u32::MAX) | u64::from(to);
            }
            Fix::Table(table, entry) => self.tables[table][entry] = to,
            Fix::Catch(handler, at) => self.handlers[handler].catches[at].to = to,
        }
    }

    fn here(&mut self) -> u32 {
        self.barrier = self.ops.len();
        u32::try_from(self.ops.len()).expect("a function has fewer instructions than bytes")
    }

    /// The operands that a branch brings, into the registers that its label has for them.
    fn carry(&mut self, label: &Label) {
        let from = self.stack.len() - label.brings;
        let mut free = self.frees(label.height);
        for at in from..self.stack.len() {
            let operand = self.stack[at];
            let to = &mut free[operand.row as usize];
            let register = *to as u16;
            *to += operand.width();
            self.bring(operand, register);
        }
    }

    fn is_carried(&self, label: &Label) -> bool {
        let from = self.stack.len() - label.brings;
        label.brings == 0
            || from == label.height
                && self.stack[from..]
                    .iter()
                    .all(|operand| operand.is == Is::There)
    }

    /// The first free register of each row with so many operands on the stack.
    fn frees(&self, height: usize) -> [u32; 2] {
        let mut free = self.free;
        for row in [Row::Numbers, Row::References] {
            let first = self.stack[height..].iter().find(|of| of.row == row);
            if let Some(first) = first {
                free[row as usize] = first.slot.into();
            }
        }
        free
    }

    /// Begins a block whose parameters are the last operands, and which ends with so many results.
    pub fn block(&mut self, params: usize, results: usize) -> Label {
        self.settle();
        self.barrier = self.ops.len();
        Label {
            height: self.stack.len() - params,
            brings: results,
            at: None,
            fixes: Vec::new(),
        }
    }

    pub fn begin_loop(&mut self, params: usize) -> Label {
        let mut label = self.block(params, params);
        label.at = Some(self.here());
        label
    }

    /// `if`: the label of its end, and the branch around its first part.
    pub fn begin_if(&mut self, params: usize, results: usize) -> (Label, usize) {
        let at = self.branch(true, true);
        (self.block(params, results), at)
    }

    /// `else`, whose parameters are of these types. `runs`: the first part comes to its end.
    pub fn otherwise(&mut self, label: &mut Label, around: Fix, runs: bool, params: &[Type]) {
        if runs {
            self.jump(label);
        }
        let to = self.here();
        self.aim(around, to);
        self.stands(label, params);
    }

    /// The stack is the label's with these on it.
    fn stands(&mut self, label: &Label, with: &[Type]) {
        while self.stack.len() > label.height {
            self.pop();
        }
        for of in with {
            self.result(*of);
        }
        self.settled = self.stack.len();
    }

    /// The end of a block with these results. `runs`: what is in it comes to its end. `around`: the branch of an `if` without `else`.
    pub fn end(&mut self, label: Label, around: Option<Fix>, runs: bool, results: &[Type]) {
        if runs {
            let label = Label {
                brings: results.len(),
                fixes: Vec::new(),
                ..label
            };
            self.carry(&label);
        }
        let to = self.here();
        let fixes = label.fixes.iter().copied().chain(around);
        fixes.for_each(|fix| self.aim(fix, to));
        self.stands(&label, results);
    }

    fn goes(&mut self, label: &mut Label, fix: Fix) {
        match label.at {
            Some(to) => self.aim(fix, to),
            None => label.fixes.push(fix),
        }
    }

    /// `br`.
    pub fn jump(&mut self, label: &mut Label) {
        self.carry(label);
        self.put(What::Jump, [0; 3], 0);
        self.goes(label, Fix::Op(self.ops.len() - 1));
    }

    /// `br_if`.
    pub fn branch_if(&mut self, label: &mut Label) {
        let condition = self.pop();
        let is_carried = self.is_carried(label);
        self.stack.push(condition);
        self.free[condition.row as usize] += condition.width();
        if is_carried {
            let at = self.branch(false, false);
            self.goes(label, Fix::Op(at));
        } else {
            let at = self.branch(true, false);
            self.jump(label);
            let to = self.here();
            self.aim(Fix::Op(at), to);
        }
        self.barrier = self.ops.len();
    }

    /// `br_table`: the places in `labels` that each entry goes to, the last of all others.
    pub fn branch_table(&mut self, labels: &mut [Option<&mut Label>], entries: &[u32]) {
        let index = self.read();
        let table = self.tables.len();
        self.tables.push(vec![0; entries.len()].into());
        self.put(What::BranchTable, [index, 0, 0], table as u64);
        // One way to each label that a branch brings operands to, whoever takes it.
        let mut ways: Vec<Option<u32>> = vec![None; labels.len()];
        for (entry, depth) in entries.iter().enumerate() {
            let depth = *depth as usize;
            let label = labels[depth].as_mut().expect("each that an entry names");
            if self.is_carried(label) {
                self.goes(label, Fix::Table(table, entry));
                continue;
            }
            let way = match ways[depth] {
                Some(way) => way,
                None => {
                    let way = self.here();
                    self.jump(label);
                    ways[depth] = Some(way);
                    way
                }
            };
            self.aim(Fix::Table(table, entry), way);
        }
    }

    /// The results stand in the first registers behind the locals.
    pub fn leave(&mut self, results: &[Type]) {
        let from = self.frees(0).map(|free| free as u16);
        self.returns(from, results);
    }

    /// Takes the arguments from the stack, which stand in their registers: where a frame that has them first begins.
    fn arguments(&mut self, count: usize) -> [u16; 2] {
        let from = self.stack.len() - count;
        for at in from..self.stack.len() {
            self.settle_one(at);
        }
        for _ in 0..count {
            self.pop();
        }
        self.free.map(|free| free as u16)
    }

    /// `call`, `call_indirect` and `call_ref`.
    pub fn call(&mut self, k: u64, params: usize, results: &[Type], by: By) {
        let index = if by == By::Number { 0 } else { self.read() };
        // The index may stand behind the arguments, or in a local, and both stay what they are until the callee begins.
        let [numbers, references] = self.arguments(params);
        let what = match by {
            By::Number => What::Call,
            By::Table => What::CallIndirect,
            By::Reference(_) => What::CallReference,
        };
        self.put(what, [numbers, index, references], k);
        for of in results {
            self.result(*of);
        }
        self.barrier = self.ops.len();
    }

    /// Their tail calls. A function that this frame cannot become is called, and what it gives is returned.
    pub fn call_last(&mut self, k: u64, params: usize, results: &[Type], by: By) {
        let index = if by == By::Number { 0 } else { self.read() };
        let [numbers, references] = self.arguments(params);
        let what = match by {
            By::Number => What::TailCall,
            By::Table => What::TailCallIndirect,
            By::Reference(_) => What::TailCallReference,
        };
        self.put(what, [numbers, index, references], k);
        for of in results {
            self.result(*of);
        }
        self.returns([numbers, references], results);
    }

    /// The results stand from these registers on, and go to the first of all.
    fn returns(&mut self, from: [u16; 2], results: &[Type]) {
        let [numbers, references] = [Row::Numbers, Row::References].map(|row| {
            let of = results.iter().filter(|of| row_of(**of) == row);
            of.map(|of| of.width() as u16).sum::<u16>()
        });
        let at = [from[0], numbers, from[1]];
        self.put(What::Return, at, references.into());
    }

    pub fn finish(self) -> Result<Function, TooMany> {
        // One register behind the last is there for `Constant` of an operand that is only read.
        let registers = self.most.map(|count| u16::try_from(count + 1));
        let [Ok(numbers), Ok(references)] = registers else {
            return Err(TooMany);
        };
        let mut locals = [0; 2];
        for (of, register) in &self.locals {
            locals[row_of(*of) as usize] = register + of.width() as u16;
        }
        Ok(Function {
            ops: self.ops.into(),
            tables: self.tables.into(),
            handlers: self.handlers.into(),
            params: self.params,
            locals,
            registers: [numbers, references],
        })
    }
}
