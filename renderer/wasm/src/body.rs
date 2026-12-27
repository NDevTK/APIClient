//! WebAssembly §3.4 Instructions: a function's body is validated instruction by instruction (Appendix, "Validation Algorithm") and
//! compiled at once by an `Emitter`.

use crate::emit::{Emitter, Fix, Label, TooMany};
use crate::module::{Caught, Function, Module};
use crate::op::{Found, Op, What, found, saturation};
use crate::reader::{Invalid, Reader, wrong};
use crate::simd::{self, Shape};
use crate::types::{Heap, Signature, Type, are};
use renderer_base::Work;
use std::sync::Arc;

/// Of a module, what its functions may name before all of it is read.
pub(crate) struct Around<'a> {
    pub module: &'a Module,
    /// The functions that something outside of the bodies refers to, which `ref.func` may.
    pub referred: &'a [bool],
    /// What the data count section says.
    pub data: Option<u32>,
}

/// The instructions for exceptions that a module has. V8 takes no module with both.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Exceptions {
    /// `try`, which the standard has no more.
    Try,
    /// `try_table`, and the type of exceptions.
    TryTable,
}

impl Exceptions {
    fn joins(self, at: usize, all: &mut Option<Exceptions>) -> Checked {
        if *all.get_or_insert(self) == self {
            return Ok(());
        }
        let why = "module uses a mix of legacy and new exception handling instructions";
        wrong(at, why)
    }

    /// The same for a type that ends where the reader stands.
    fn of_type(of: Type, reader: &Reader<'_>, all: &mut Option<Exceptions>) -> Checked {
        match of {
            Type::Ref(Heap::Exn | Heap::NoExn, _) => Exceptions::TryTable.joins(reader.at - 1, all),
            _ => Ok(()),
        }
    }
}

/// An operand's type, or none where the code behind it is never reached and it may be any.
type Known = Option<Type>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Opened {
    Function,
    Block,
    Loop,
    /// With the place of the branch around its first part, where it is compiled.
    If(Option<usize>),
    Else,
    /// `try`, and behind it its `catch` and its `catch_all`.
    Try,
    Catch,
    CatchAll,
    TryTable,
}

/// A control frame of that algorithm.
struct Control {
    opened: Opened,
    kind: Signature,
    /// How many operands lie below it.
    height: usize,
    /// Whether the rest of it is never reached.
    is_over: bool,
    /// Its label, where the code it stands in is compiled: that is not where nothing reaches it.
    label: Option<Label>,
    /// The number of its handler, and the register of the exception that it caught, where it is compiled.
    handler: Option<usize>,
    exception: Option<u16>,
    /// How many of `Body::set` were set before it began: those behind are not, once it ends.
    set: usize,
}

pub(crate) struct Body {
    at: usize,
    end: usize,
    locals: Vec<Type>,
    /// The locals without a default that are set here, and whether each local has a value.
    set: Vec<u32>,
    has_value: Vec<bool>,
    operands: Vec<Known>,
    controls: Vec<Control>,
    emitter: Emitter,
    /// Those that the module has up to here.
    pub exceptions: Option<Exceptions>,
}

const MOST_LOCALS: u32 = 50_000;
/// The entries of a `br_table`.
const MOST_ENTRIES: u32 = 65_520;

type Checked = Result<(), Invalid>;

impl Body {
    /// Reads the locals of a function whose code lies there.
    pub fn new(
        bytes: &[u8],
        (at, end): (usize, usize),
        kind: &Signature,
        mut exceptions: Option<Exceptions>,
    ) -> Result<Body, Invalid> {
        let mut reader = Reader::new(bytes, at, end);
        let mut locals = kind.params.to_vec();
        let mut emitter = Emitter::new(&kind.params);
        for _ in 0..reader.number("local decls count")? {
            let at = reader.at;
            let count = reader.number("local count")?;
            if count as usize + locals.len() > MOST_LOCALS as usize {
                return wrong(at, "local count too large");
            }
            let of = value_type(&mut reader)?;
            Exceptions::of_type(of, &reader, &mut exceptions)?;
            for _ in 0..count {
                locals.push(of);
                emitter.local(of);
            }
        }
        let label = emitter.block(0, kind.results.len());
        let function = Control {
            opened: Opened::Function,
            kind: kind.clone(),
            height: 0,
            is_over: false,
            label: Some(label),
            handler: None,
            exception: None,
            set: 0,
        };
        let params = kind.params.len();
        let has_value = locals.iter().enumerate();
        let has_value = has_value.map(|(i, of)| i < params || of.has_default());
        Ok(Body {
            at: reader.at,
            end,
            set: Vec::new(),
            has_value: has_value.collect(),
            locals,
            operands: Vec::new(),
            controls: vec![function],
            emitter,
            exceptions,
        })
    }

    /// Goes on until the work is used up: whether the body is read.
    pub fn step(
        &mut self,
        bytes: &[u8],
        around: &Around<'_>,
        work: &mut Work,
    ) -> Result<bool, Invalid> {
        while !work.is_done() {
            if self.controls.is_empty() {
                if self.at != self.end {
                    return wrong(self.at, "operators remaining after end of function");
                }
                return Ok(true);
            }
            let mut reader = Reader::new(bytes, self.at, self.end);
            if reader.is_at_end() {
                return wrong(self.at, "function body must end with \"end\" opcode");
            }
            let at = reader.at;
            self.instruction(&mut reader, around)?;
            work.charge((reader.at - at) as u64);
            self.at = reader.at;
        }
        Ok(false)
    }

    pub fn finish(self) -> Result<Function, Invalid> {
        let at = self.at;
        // Residual. Not covered: a function that has more than 2^16 locals and operands in one row. The next diff builds: wide registers for
        // it. Absence shows as: a CompileError of these words, where Chrome compiles the module.
        let made = self.emitter.finish();
        made.or_else(|TooMany| wrong(at, "more registers than a frame has"))
    }

    fn top(&mut self) -> &mut Control {
        self.controls
            .last_mut()
            .expect("the function's own ends last")
    }

    /// Whether what is read is compiled.
    fn runs(&self) -> bool {
        let top = self.controls.last().expect("the function's own ends last");
        top.label.is_some() && !top.is_over
    }

    fn push(&mut self, of: Type) {
        self.operands.push(Some(of));
    }

    /// Residual. Not covered: the instruction and the operand's number and origin in the words of a CompileError about operands, as V8 has
    /// them ("throw_ref[0] expected type exnref, found i32.const of type i32"). The next diff builds: the names of the instructions, and
    /// of each operand the place of the one that gave it. Absence shows as: a CompileError with shorter words than Chrome's.
    fn pop_any(&mut self, at: usize) -> Result<Known, Invalid> {
        let top = self.controls.last().expect("the function's own ends last");
        if self.operands.len() == top.height {
            if top.is_over {
                return Ok(None);
            }
            return wrong(at, "not enough arguments on the stack");
        }
        Ok(self.operands.pop().expect("above the height"))
    }

    fn pop(&mut self, at: usize, expected: Type) -> Checked {
        match self.pop_any(at)? {
            Some(found) if !found.is(expected) => wrong(
                at,
                format!(
                    "expected type {}, found type {}",
                    expected.name(),
                    found.name()
                ),
            ),
            _ => Ok(()),
        }
    }

    fn pop_all(&mut self, at: usize, expected: &[Type]) -> Checked {
        expected.iter().rev().try_for_each(|of| self.pop(at, *of))
    }

    /// The operands are of these types, as they stand.
    fn has(&mut self, at: usize, expected: &[Type]) -> Checked {
        self.pop_all(at, expected)?;
        expected.iter().for_each(|of| self.push(*of));
        Ok(())
    }

    /// Nothing behind this is reached.
    fn over(&mut self) {
        let top = self.top();
        top.is_over = true;
        let height = top.height;
        self.operands.truncate(height);
    }

    fn target(&self, at: usize, depth: u32) -> Result<usize, Invalid> {
        let place = (self.controls.len() - 1).checked_sub(depth as usize);
        place.map_or_else(|| wrong(at, format!("invalid branch depth: {depth}")), Ok)
    }

    /// What a branch to there brings.
    fn brings(&self, target: usize) -> Arc<[Type]> {
        let control = &self.controls[target];
        match control.opened {
            Opened::Loop => control.kind.params.clone(),
            _ => control.kind.results.clone(),
        }
    }

    fn local(&self, at: usize, index: u32) -> Result<Type, Invalid> {
        let of = self.locals.get(index as usize).copied();
        of.map_or_else(|| wrong(at, format!("invalid local index: {index}")), Ok)
    }

    fn emit(&mut self, write: impl FnOnce(&mut Emitter)) {
        if self.runs() {
            write(&mut self.emitter);
        }
    }

    /// Has the emitter write a branch to the label there.
    fn emit_to(&mut self, target: usize, write: impl FnOnce(&mut Emitter, &mut Label)) {
        if self.runs() {
            let label = self.controls[target].label.as_mut();
            write(
                &mut self.emitter,
                label.expect("what runs stands in what is compiled"),
            );
        }
    }

    fn open(&mut self, at: usize, opened: Opened, kind: Signature) -> Checked {
        let runs = self.runs();
        self.pop_all(at, &kind.params)?;
        let height = self.operands.len();
        kind.params.iter().for_each(|of| self.push(*of));
        let (params, results) = (kind.params.len(), kind.results.len());
        let (label, opened) = match opened {
            _ if !runs => (None, opened),
            Opened::Loop => (Some(self.emitter.begin_loop(params)), opened),
            Opened::If(_) => {
                let (label, around) = self.emitter.begin_if(params, results);
                (Some(label), Opened::If(Some(around)))
            }
            _ => (Some(self.emitter.block(params, results)), opened),
        };
        let guards = runs && matches!(opened, Opened::Try | Opened::TryTable);
        let depth = self.controls.len() as u32;
        let handler = guards.then(|| self.emitter.guard(depth));
        self.controls.push(Control {
            opened,
            kind,
            height,
            is_over: false,
            label,
            handler,
            exception: None,
            set: self.set.len(),
        });
        Ok(())
    }

    /// The results of the innermost block are there and nothing else is.
    fn ends(&mut self, at: usize) -> Checked {
        let before = self.top().set;
        for index in self.set.drain(before..) {
            self.has_value[index as usize] = false;
        }
        let results = self.top().kind.results.clone();
        let found = self.operands.len() - self.top().height;
        let is_over = self.top().is_over;
        if found > results.len() || !is_over && found < results.len() {
            return wrong(
                at,
                format!(
                    "expected {} elements on the stack for fallthru, found {found}",
                    results.len()
                ),
            );
        }
        self.pop_all(at, &results)
    }

    fn otherwise(&mut self, at: usize) -> Checked {
        let Opened::If(around) = self.top().opened else {
            return wrong(at, "else does not match an if");
        };
        let runs = self.runs();
        self.ends(at)?;
        let top = self.controls.last_mut().expect("the `if`");
        top.opened = Opened::Else;
        top.is_over = false;
        if let (Some(label), Some(around)) = (&mut top.label, around) {
            // The results of the first part stand for the emitter where they stood.
            self.emitter
                .otherwise(label, Fix::Op(around), runs, &top.kind.params);
        }
        let params = top.kind.params.clone();
        params.iter().for_each(|of| self.push(*of));
        Ok(())
    }

    /// The next part of a `try`: the tag of a `catch`, or none for `catch_all`.
    fn catches(&mut self, at: usize, tag: Option<u32>, module: &Module) -> Checked {
        let word = if tag.is_some() { "catch" } else { "catch-all" };
        match (self.top().opened, tag) {
            (Opened::Try | Opened::Catch, _) => {}
            (Opened::CatchAll, Some(_)) => return wrong(at, "catch after catch-all for try"),
            (Opened::CatchAll, None) => return wrong(at, "catch-all already present for try"),
            _ => return wrong(at, format!("{word} does not match a try")),
        }
        let runs = self.runs();
        self.ends(at)?;
        let values = tag.map_or(Arc::new([]) as Arc<[Type]>, |tag| {
            module.tag(tag).params.clone()
        });
        let top = self.controls.last_mut().expect("the `try`");
        top.is_over = false;
        top.opened = match tag {
            Some(_) => Opened::Catch,
            None => Opened::CatchAll,
        };
        if let (Some(label), Some(handler)) = (&mut top.label, top.handler) {
            let of = tag.map_or(Caught::All, Caught::Tag);
            let emitter = &mut self.emitter;
            top.exception = Some(emitter.catches(label, handler, (of, &values), runs));
        }
        values.iter().for_each(|of| self.push(*of));
        Ok(())
    }

    fn delegate(&mut self, at: usize, depth: u32) -> Checked {
        // It counts from the block around this one.
        let target = self.controls.len().checked_sub(depth as usize + 2);
        let Some(target) = target else {
            return wrong(at + 1, format!("invalid branch depth: {depth}"));
        };
        if self.top().opened != Opened::Try {
            return wrong(at, "delegate does not match a try");
        }
        if let Some(handler) = self.top().handler {
            self.emitter.delegates(handler, target as u32);
        }
        self.end(at)
    }

    /// `try_table`: the tag, the label and whether the exception goes there too, for each of its catches.
    fn try_table(&mut self, at: usize, reader: &mut Reader<'_>, around: &Around<'_>) -> Checked {
        let module = around.module;
        Exceptions::TryTable.joins(at, &mut self.exceptions)?;
        let kind = block_type(reader, module, &mut self.exceptions)?;
        let mut catches = Vec::new();
        for _ in 0..reader.count("catches count", MOST_ENTRIES)? {
            let code = reader.byte("catch kind")?;
            let tag = match code {
                0 | 1 => Some(tag_index(reader, module, at)?),
                2 | 3 => None,
                _ => return wrong(at, "invalid catch kind in try table"),
            };
            let depth = reader.number("branch depth")?;
            let target = self.controls.len().checked_sub(depth as usize + 1);
            let Some(target) = target else {
                // V8 counts the block itself.
                return wrong(at, format!("invalid branch depth: {}", depth + 1));
            };
            let mut values = tag.map_or(Vec::new(), |tag| module.tag(tag).params.to_vec());
            let count = values.len();
            if code % 2 == 1 {
                values.push(Type::Ref(Heap::Exn, false));
            }
            let wants = self.brings(target);
            if values.len() != wants.len() {
                let (gives, wants) = (values.len(), wants.len());
                let ending = if gives == 1 { "" } else { "s" };
                return wrong(
                    at,
                    format!(
                        "catch kind generates {gives} operand{ending}, target block expects {wants}"
                    ),
                );
            }
            let mut pairs = values.iter().zip(wants.iter()).enumerate();
            if let Some((i, (found, wanted))) = pairs.find(|(_, (of, wants))| !of.is(**wants)) {
                let (wanted, found) = (wanted.name(), found.name());
                return wrong(
                    at,
                    format!("type error in branch[{i}] (expected {wanted}, got {found})"),
                );
            }
            catches.push((tag, target, values, count));
        }
        self.open(at, Opened::TryTable, kind)?;
        if let Some(handler) = self.top().handler {
            for (tag, target, values, count) in catches {
                let of = tag.map_or(Caught::All, Caught::Tag);
                let label = self.controls[target].label.as_mut();
                let label = label.expect("what runs stands in what is compiled");
                let keeps = values.len() > count;
                self.emitter
                    .catches_to(label, handler, (of, &values[..count]), keeps);
            }
        }
        Ok(())
    }

    fn end(&mut self, at: usize) -> Checked {
        let runs = self.runs();
        self.ends(at)?;
        let control = self.controls.pop().expect("the one that ended");
        if let Some(handler) = control.handler {
            self.emitter.guards_no_more(handler);
        }
        let around = match control.opened {
            Opened::If(around) => {
                if !are(&control.kind.params, &control.kind.results) {
                    return wrong(
                        at,
                        "type error in fallthru: an if without else has its parameters as results",
                    );
                }
                around.map(Fix::Op)
            }
            _ => None,
        };
        let results = control.kind.results;
        if let Some(label) = control.label {
            self.emitter.end(label, around, runs, &results);
            if control.opened == Opened::Function {
                self.emitter.leave(&results);
            }
        }
        results.iter().for_each(|of| self.push(*of));
        Ok(())
    }

    fn call(
        &mut self,
        at: usize,
        kind: &Signature,
        (k, is_indirect, is_last): (u64, bool, bool),
    ) -> Checked {
        if is_indirect {
            self.pop(at, Type::I32)?;
        }
        self.pop_all(at, &kind.params)?;
        let params = kind.params.len();
        if is_last {
            if !are(&kind.results, &self.controls[0].kind.results) {
                return wrong(at, "tail call type error");
            }
            self.emit(|to| to.call_last(k, params, &kind.results, is_indirect));
            self.over();
        } else {
            self.emit(|to| to.call(k, params, &kind.results, is_indirect));
            kind.results.iter().for_each(|of| self.push(*of));
        }
        Ok(())
    }

    /// Takes operands of these types, for an instruction that writes no register.
    fn takes(&mut self, at: usize, what: What, params: &[Type], k: u64) -> Checked {
        self.pop_all(at, params)?;
        self.emit(|to| to.takes(what, params.len(), k));
        Ok(())
    }

    fn numeric(
        &mut self,
        at: usize,
        found: Found,
        reader: &mut Reader<'_>,
        around: &Around<'_>,
    ) -> Checked {
        match found {
            Found::Two {
                what,
                with,
                params,
                result,
            } => {
                self.pop_all(at, &params)?;
                self.emit(|to| to.two(what, with, result));
                self.push(result);
            }
            Found::One {
                what,
                param,
                result,
            } => {
                self.pop(at, param)?;
                self.emit(|to| to.one(what, result, 0));
                self.push(result);
            }
            Found::Load { what, size, result } => {
                let offset = access(reader, around, size)?;
                self.pop(at, Type::I32)?;
                self.emit(|to| to.one(what, result, offset));
                self.push(result);
            }
            Found::Store { what, size, param } => {
                let offset = access(reader, around, size)?;
                self.takes(at, what, &[Type::I32, param], offset)?;
            }
        }
        Ok(())
    }

    fn instruction(&mut self, reader: &mut Reader<'_>, around: &Around<'_>) -> Checked {
        let at = reader.at;
        let module = around.module;
        let byte = reader.byte("opcode")?;
        if let Some(found) = found(byte) {
            return self.numeric(at, found, reader, around);
        }
        match byte {
            // unreachable, nop, block, loop, if, else and end.
            0x00 => {
                self.emit(Emitter::trap);
                self.over();
            }
            0x01 => {}
            0x02 => {
                let kind = block_type(reader, module, &mut self.exceptions)?;
                self.open(at, Opened::Block, kind)?;
            }
            0x03 => {
                let kind = block_type(reader, module, &mut self.exceptions)?;
                self.open(at, Opened::Loop, kind)?;
            }
            0x04 => {
                let kind = block_type(reader, module, &mut self.exceptions)?;
                self.pop(at, Type::I32)?;
                self.open(at, Opened::If(None), kind)?;
            }
            0x05 => self.otherwise(at)?,
            // try, catch, catch_all, delegate, rethrow and throw, and try_table and throw_ref.
            0x06 => {
                Exceptions::Try.joins(at, &mut self.exceptions)?;
                let kind = block_type(reader, module, &mut self.exceptions)?;
                self.open(at, Opened::Try, kind)?;
            }
            0x07 => {
                let tag = tag_index(reader, module, at + 1)?;
                self.catches(at, Some(tag), module)?;
            }
            0x19 => self.catches(at, None, module)?,
            0x18 => self.delegate(at, reader.number("branch depth")?)?,
            0x09 => {
                let target = self.target(at + 1, reader.number("branch depth")?)?;
                let control = &self.controls[target];
                if !matches!(control.opened, Opened::Catch | Opened::CatchAll) {
                    return wrong(at, "rethrow not targeting catch or catch-all");
                }
                let exception = control.exception;
                self.emit(|to| to.throw_again(exception));
                self.over();
            }
            0x08 => {
                let tag = tag_index(reader, module, at + 1)?;
                let params = module.tag(tag).params.clone();
                self.pop_all(at, &params)?;
                self.emit(|to| to.throw(tag, params.len()));
                self.over();
            }
            0x1F => self.try_table(at, reader, around)?,
            0x0A => {
                Exceptions::TryTable.joins(at, &mut self.exceptions)?;
                self.pop(at, Type::EXN)?;
                self.emit(|to| to.throw_again(None));
                self.over();
            }
            0x0B => self.end(at)?,
            // br, br_if, br_table and return.
            0x0C => {
                let target = self.target(at, reader.number("branch depth")?)?;
                let brings = self.brings(target);
                self.pop_all(at, &brings)?;
                self.emit_to(target, Emitter::jump);
                self.over();
            }
            0x0D => {
                let target = self.target(at, reader.number("branch depth")?)?;
                self.pop(at, Type::I32)?;
                let brings = self.brings(target);
                self.has(at, &brings)?;
                self.emit_to(target, Emitter::branch_if);
            }
            0x0E => self.branch_table(at, reader)?,
            0x0F => {
                let brings = self.brings(0);
                self.pop_all(at, &brings)?;
                self.emit_to(0, Emitter::jump);
                self.over();
            }
            // call, call_indirect, return_call and return_call_indirect.
            0x10 | 0x12 => {
                let function = function_index(reader, module)?;
                let kind = module.signature(function);
                self.call(at, kind, (function.into(), false, byte == 0x12))?;
            }
            0x11 | 0x13 => {
                let kind = type_index(reader, module)?;
                let table = table_index(reader, module)?;
                if !module.tables[table as usize].0.of.is(Type::FUNC) {
                    return wrong(at, "call_indirect: immediate table is not of function type");
                }
                let signature = &module.types[kind as usize];
                let k = Op::both(kind, table);
                self.call(at, signature, (k, true, byte == 0x13))?;
            }
            0x1A => {
                self.pop_any(at)?;
                self.emit(Emitter::drop);
            }
            0x1B => {
                self.pop(at, Type::I32)?;
                let (second, first) = (self.pop_any(at)?, self.pop_any(at)?);
                let of = first.or(second);
                if first.or(of) != second.or(of) {
                    return wrong(at, "type error in operand of select");
                }
                if of.is_some_and(Type::is_reference) {
                    return wrong(
                        at,
                        "select without type is restricted to number and simd types",
                    );
                }
                self.emit(Emitter::select);
                self.operands.push(of);
            }
            0x1C => {
                if reader.number("number of select types")? != 1 {
                    return wrong(
                        at,
                        "invalid number of types. Select accepts exactly one type",
                    );
                }
                let of = value_type(reader)?;
                Exceptions::of_type(of, reader, &mut self.exceptions)?;
                self.pop_all(at, &[of, of, Type::I32])?;
                self.emit(Emitter::select);
                self.push(of);
            }
            // local.get, local.set and local.tee.
            0x20 => {
                let index = reader.number("local index")?;
                let of = self.local(at, index)?;
                if !self.has_value[index as usize] {
                    let why = format!("uninitialized non-defaultable local: {index}");
                    return wrong(at, why);
                }
                self.emit(|to| to.get_local(index));
                self.push(of);
            }
            0x21 | 0x22 => {
                let index = reader.number("local index")?;
                let (of, keeps) = (self.local(at, index)?, byte == 0x22);
                self.pop(at, of)?;
                if !self.has_value[index as usize] {
                    self.has_value[index as usize] = true;
                    self.set.push(index);
                }
                self.emit(|to| to.set_local(index, keeps));
                if keeps {
                    self.push(of);
                }
            }
            // global.get and global.set.
            0x23 | 0x24 => {
                let index = reader.number("global index")?;
                let Some(global) = module.globals.get(index as usize).copied() else {
                    return wrong(at, format!("Invalid global index: {index}"));
                };
                let is_reference = global.of.is_reference();
                if byte == 0x23 {
                    let what = match global.of {
                        Type::V128 => What::GetGlobalVector,
                        _ if is_reference => What::GetGlobalReference,
                        _ => What::GetGlobal,
                    };
                    self.emit(|to| to.none(what, global.of, index.into()));
                    self.push(global.of);
                } else {
                    if !global.is_mutable {
                        return wrong(at, format!("immutable global #{index} cannot be assigned"));
                    }
                    let what = match global.of {
                        Type::V128 => What::SetGlobalVector,
                        _ if is_reference => What::SetGlobalReference,
                        _ => What::SetGlobal,
                    };
                    self.takes(at, what, &[global.of], index.into())?;
                }
            }
            // table.get and table.set.
            0x25 | 0x26 => {
                let table = table_index(reader, module)?;
                let of = module.tables[table as usize].0.of;
                if byte == 0x25 {
                    self.pop(at, Type::I32)?;
                    self.emit(|to| to.one(What::TableGet, of, table.into()));
                    self.push(of);
                } else {
                    self.takes(at, What::TableSet, &[Type::I32, of], table.into())?;
                }
            }
            // memory.size and memory.grow.
            0x3F => {
                memory_index(reader, module)?;
                self.emit(|to| to.none(What::MemorySize, Type::I32, 0));
                self.push(Type::I32);
            }
            0x40 => {
                memory_index(reader, module)?;
                self.pop(at, Type::I32)?;
                self.emit(|to| to.one(What::MemoryGrow, Type::I32, 0));
                self.push(Type::I32);
            }
            // The constants.
            0x41 => {
                let k = reader.i32()? as u32;
                self.number(Type::I32, k.into());
            }
            0x42 => {
                let k = reader.i64()? as u64;
                self.number(Type::I64, k);
            }
            0x43 => {
                let k = reader.f32()?;
                self.number(Type::F32, k.into());
            }
            0x44 => {
                let k = reader.f64()?;
                self.number(Type::F64, k);
            }
            // ref.null, ref.is_null and ref.func.
            0xD0 => {
                let of = Type::Ref(heap_type(reader)?, true);
                Exceptions::of_type(of, reader, &mut self.exceptions)?;
                self.emit(|to| to.none(What::Null, of, 0));
                self.push(of);
            }
            0xD1 => {
                match self.pop_any(at)? {
                    Some(of) if !of.is_reference() => {
                        let found = of.name();
                        return wrong(at, format!("expected reference type, found type {found}"));
                    }
                    _ => {}
                }
                self.emit(|to| to.one(What::IsNull, Type::I32, 0));
                self.push(Type::I32);
            }
            0xD2 => {
                let function = function_index(reader, module)?;
                if !around.referred[function as usize] {
                    return wrong(at, format!("undeclared reference to function #{function}"));
                }
                let of = Type::Ref(Heap::Func, false);
                self.emit(|to| to.none(What::FunctionReference, of, function.into()));
                self.push(of);
            }
            0xFC => self.more(at, reader, around)?,
            0xFD => self.vector(at, reader, around)?,
            _ => return wrong(at, format!("invalid opcode 0x{byte:x}")),
        }
        Ok(())
    }

    fn number(&mut self, of: Type, k: u64) {
        self.emit(|to| to.constant(k));
        self.push(of);
    }

    fn branch_table(&mut self, at: usize, reader: &mut Reader<'_>) -> Checked {
        self.pop(at, Type::I32)?;
        let count = reader.count("table count", MOST_ENTRIES)?;
        let mut entries = Vec::new();
        for _ in 0..=count {
            let depth = reader.number("branch depth")?;
            self.target(at, depth)?;
            entries.push(depth);
        }
        let last = self.brings(self.target(at, *entries.last().expect("the default"))?);
        // Each label is asked once, however many entries name it.
        let mut asked = entries.clone();
        asked.sort_unstable();
        asked.dedup();
        for depth in &asked {
            let brings = self.brings(self.target(at, *depth)?);
            if brings.len() != last.len() {
                return wrong(at, "br_table: label arity inconsistent");
            }
            // An operand that may be any stays so for the next label.
            let height = self.top().height;
            let is_over = self.top().is_over;
            for (i, of) in brings.iter().rev().enumerate() {
                let place = self.operands.len().checked_sub(i + 1);
                match place.filter(|place| *place >= height) {
                    Some(place) if self.operands[place].is_none_or(|found| found.is(*of)) => {}
                    None if is_over => {}
                    _ => return wrong(at, "br_table: type error in merge"),
                }
            }
        }
        if self.runs() {
            let deepest = *asked.last().expect("the default") as usize;
            let mut labels: Vec<Option<&mut Label>> = Vec::new();
            for control in self.controls.iter_mut().rev().take(deepest + 1) {
                labels.push(control.label.as_mut());
            }
            self.emitter.branch_table(&mut labels, &entries);
        }
        self.over();
        Ok(())
    }

    /// §5.4.8 "Vector Instructions", those behind the byte 0xFD.
    fn vector(&mut self, at: usize, reader: &mut Reader<'_>, around: &Around<'_>) -> Checked {
        const V: Type = Type::V128;
        let number = reader.number("prefixed opcode index")?;
        let Some(shape) = simd::shape(number) else {
            return wrong(at, "invalid simd opcode");
        };
        let lane = |reader: &mut Reader<'_>, count: u32| {
            let at = reader.at;
            let lane = reader.byte("lane")?;
            if u32::from(lane) >= count {
                return wrong(at, "invalid lane index");
            }
            Ok(u64::from(lane))
        };
        let k = u64::from(number);
        let (what, params, result, k): (_, &[Type], _, _) = match shape {
            Shape::Load(size) => {
                let offset = access(reader, around, size)?;
                (What::VectorLoad, &[Type::I32], V, offset | k << 32)
            }
            Shape::Store => {
                let offset = access(reader, around, 16)?;
                return self.takes(at, What::VectorStore, &[Type::I32, V], offset);
            }
            Shape::LoadLane(size) => {
                let offset = access(reader, around, size)?;
                let lane = lane(reader, 16 / size)?;
                let k = offset | k << 32 | lane << 48;
                (What::VectorLoadLane, &[Type::I32, V], V, k)
            }
            Shape::StoreLane(size) => {
                let offset = access(reader, around, size)?;
                let lane = lane(reader, 16 / size)?;
                let k = offset | k << 32 | lane << 48;
                return self.takes(at, What::VectorStoreLane, &[Type::I32, V], k);
            }
            Shape::Constant => {
                let (low, high) = (reader.f64()?, reader.f64()?);
                self.emit(|to| to.constant_vector(low, high));
                self.push(V);
                return Ok(());
            }
            Shape::Shuffle => {
                let begins = reader.at;
                let mut lanes = [0; 4];
                for entry in &mut lanes {
                    *entry = reader.f32()?;
                    if entry.to_le_bytes().iter().any(|lane| *lane >= 32) {
                        return wrong(begins, "invalid shuffle mask");
                    }
                }
                self.pop_all(at, &[V, V])?;
                self.emit(|to| to.shuffle(lanes));
                self.push(V);
                return Ok(());
            }
            Shape::Splat(of) => {
                self.pop(at, of)?;
                self.emit(|to| to.vector(What::VectorSplat, 1, V, k));
                self.push(V);
                return Ok(());
            }
            Shape::Extract(count, of) => {
                let lane = lane(reader, count.into())?;
                (What::VectorExtract, &[V], of, k | lane << 32)
            }
            Shape::Replace(count, of) => {
                let lane = lane(reader, count.into())?;
                self.pop_all(at, &[V, of])?;
                self.emit(|to| to.vector(What::VectorReplace, 2, V, k | lane << 32));
                self.push(V);
                return Ok(());
            }
            Shape::One => (What::VectorOne, &[V], V, k),
            Shape::Two => (What::VectorTwo, &[V, V], V, k),
            Shape::Three => (What::VectorThree, &[V, V, V], V, k),
            Shape::Shift => (What::VectorShift, &[V, Type::I32], V, k),
            Shape::Tests => (What::VectorTest, &[V], Type::I32, k),
        };
        self.pop_all(at, params)?;
        self.emit(|to| to.vector(what, params.len(), result, k));
        self.push(result);
        Ok(())
    }

    /// The instructions behind the byte 0xFC.
    fn more(&mut self, at: usize, reader: &mut Reader<'_>, around: &Around<'_>) -> Checked {
        const THREE: [Type; 3] = [Type::I32; 3];
        let module = around.module;
        let number = reader.number("prefixed opcode index")?;
        if let Some(found) = saturation(number) {
            return self.numeric(at, found, reader, around);
        }
        let segment = |reader: &mut Reader<'_>| {
            let index = reader.number("element segment index")?;
            let of = module
                .elements
                .get(index as usize)
                .map(|element| element.of);
            let known = of.map(|of| (index, of));
            known.map_or_else(
                || wrong(at, format!("invalid element segment index: {index}")),
                Ok,
            )
        };
        let data = |reader: &mut Reader<'_>| {
            let index = reader.number("data segment index")?;
            match around.data {
                None => wrong(at, "data count section required"),
                Some(count) if index >= count => {
                    wrong(at, format!("invalid data segment index: {index}"))
                }
                Some(_) => Ok(index),
            }
        };
        match number {
            // memory.init, data.drop, memory.copy and memory.fill.
            8 => {
                let index = data(reader)?;
                memory_index(reader, module)?;
                self.takes(at, What::MemoryInit, &THREE, index.into())
            }
            9 => {
                let index = data(reader)?;
                self.takes(at, What::DataDrop, &[], index.into())
            }
            10 => {
                memory_index(reader, module)?;
                memory_index(reader, module)?;
                self.takes(at, What::MemoryCopy, &THREE, 0)
            }
            11 => {
                memory_index(reader, module)?;
                self.takes(at, What::MemoryFill, &THREE, 0)
            }
            // table.init, elem.drop, table.copy, table.grow, table.size and table.fill.
            12 => {
                let (index, of) = segment(reader)?;
                let table = table_index(reader, module)?;
                if !of.is(module.tables[table as usize].0.of) {
                    return wrong(at, "table.init: the types of table and segment differ");
                }
                self.takes(at, What::TableInit, &THREE, Op::both(table, index))
            }
            13 => {
                let (index, _) = segment(reader)?;
                self.takes(at, What::ElementDrop, &[], index.into())
            }
            14 => {
                let to = table_index(reader, module)?;
                let from = table_index(reader, module)?;
                let of = |table: u32| module.tables[table as usize].0.of;
                if !of(from).is(of(to)) {
                    return wrong(at, "table.copy: the types of the tables differ");
                }
                self.takes(at, What::TableCopy, &THREE, Op::both(to, from))
            }
            15 => {
                let table = table_index(reader, module)?;
                let of = module.tables[table as usize].0.of;
                self.pop_all(at, &[of, Type::I32])?;
                self.emit(|to| to.grow(table.into()));
                self.push(Type::I32);
                Ok(())
            }
            16 => {
                let table = table_index(reader, module)?;
                self.emit(|to| to.none(What::TableSize, Type::I32, table.into()));
                self.push(Type::I32);
                Ok(())
            }
            17 => {
                let table = table_index(reader, module)?;
                let of = module.tables[table as usize].0.of;
                self.takes(
                    at,
                    What::TableFill,
                    &[Type::I32, of, Type::I32],
                    table.into(),
                )
            }
            _ => wrong(at, format!("invalid numeric opcode 0xfc{number:02x}")),
        }
    }
}

/// §5.3.5 "Value Types".
pub(crate) fn value_type(reader: &mut Reader<'_>) -> Result<Type, Invalid> {
    let at = reader.at;
    match reader.byte("value type")? {
        0x7F => Ok(Type::I32),
        0x7E => Ok(Type::I64),
        0x7D => Ok(Type::F32),
        0x7C => Ok(Type::F64),
        0x7B => Ok(Type::V128),
        // §5.3.4 "Reference Types": may it be null or not, of the heap type behind it.
        byte @ (0x63 | 0x64) => Ok(Type::Ref(heap_type(reader)?, byte == 0x63)),
        byte => match Heap::of_byte(byte) {
            Some(heap) => Ok(Type::Ref(heap, true)),
            None => wrong(at, format!("invalid value type 0x{byte:x}")),
        },
    }
}

/// §5.3.3 "Heap Types".
pub(crate) fn heap_type(reader: &mut Reader<'_>) -> Result<Heap, Invalid> {
    let at = reader.at;
    let code = reader.s33()?;
    let byte = u8::try_from(code + 0x80).ok().filter(|_| code < 0);
    let heap = byte.and_then(Heap::of_byte);
    heap.map_or_else(|| wrong(at, format!("Unknown heap type {code}")), Ok)
}

/// §5.4.2 "Control Instructions", the type of a block: none, one result, or a type of the module.
fn block_type(
    reader: &mut Reader<'_>,
    module: &Module,
    exceptions: &mut Option<Exceptions>,
) -> Result<Signature, Invalid> {
    let (at, before) = (reader.at, *reader);
    let code = reader.s33()?;
    if code == -0x40 {
        return Ok(Signature::default());
    }
    if code < 0 {
        *reader = before;
        let result = value_type(reader)?;
        Exceptions::of_type(result, reader, exceptions)?;
        return Ok(Signature {
            params: Arc::new([]),
            results: Arc::new([result]),
        });
    }
    let known = usize::try_from(code)
        .ok()
        .and_then(|at| module.types.get(at));
    known.map_or_else(
        || {
            wrong(
                at,
                format!("block type index {code} is not a signature definition"),
            )
        },
        |known| Ok(known.clone()),
    )
}

fn type_index(reader: &mut Reader<'_>, module: &Module) -> Result<u32, Invalid> {
    let at = reader.at;
    let index = reader.number("signature index")?;
    if index as usize >= module.types.len() {
        return wrong(at, format!("invalid signature index: {index}"));
    }
    Ok(index)
}

fn function_index(reader: &mut Reader<'_>, module: &Module) -> Result<u32, Invalid> {
    let at = reader.at;
    let index = reader.number("function index")?;
    if index as usize >= module.functions.len() {
        return wrong(at, format!("function index #{index} is out of bounds"));
    }
    Ok(index)
}

/// The number of a tag, whose error V8 has at the place `at`.
fn tag_index(reader: &mut Reader<'_>, module: &Module, at: usize) -> Result<u32, Invalid> {
    let index = reader.number("tag index")?;
    if index as usize >= module.tags.len() {
        return wrong(at, format!("Invalid tag index: {index}"));
    }
    Ok(index)
}

fn table_index(reader: &mut Reader<'_>, module: &Module) -> Result<u32, Invalid> {
    let at = reader.at;
    let index = reader.number("table index")?;
    if index as usize >= module.tables.len() {
        return wrong(at, format!("table index {index} is out of bounds"));
    }
    Ok(index)
}

fn memory_index(reader: &mut Reader<'_>, module: &Module) -> Checked {
    let at = reader.at;
    let index = reader.number("memory index")?;
    if index as usize >= module.memories.len() {
        let count = module.memories.len();
        return wrong(
            at,
            format!("memory index {index} exceeds number of declared memories ({count})"),
        );
    }
    Ok(())
}

/// §5.4.5 "Memory Instructions", the alignment and the offset of an access of so many bytes: the offset.
fn access(reader: &mut Reader<'_>, around: &Around<'_>, size: u32) -> Result<u64, Invalid> {
    let at = reader.at;
    let align = reader.number("alignment")?;
    let most = size.ilog2();
    if align > most {
        return wrong(
            at,
            format!(
                "invalid alignment; expected maximum alignment is {most}, actual alignment is {align}"
            ),
        );
    }
    let offset = reader.number("offset")?;
    if around.module.memories.is_empty() {
        return wrong(at, "memory index 0 exceeds number of declared memories (0)");
    }
    Ok(offset.into())
}
