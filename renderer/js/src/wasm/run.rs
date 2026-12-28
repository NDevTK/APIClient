//! WebAssembly §4.6 Instructions: the instructions of the functions of one instance, from one rest to the next.

use super::aggregate;
use super::constant::segment;
use super::thrown::catch;
use super::{
    Activation, Compiled, Exception, Function, Global, Instance, MOST_PAGES, Memory, PAGE, Table,
    Tag,
};
use crate::store::Store;
use renderer_base::Work;
use renderer_heap::{Cells, List, Mem, Ref, Value};
use renderer_wasm::simd;
use renderer_wasm::{Access, Cell, Function as Code, Op, Trap, What};

/// Registers that a frame has at most, so that no register's number is behind them.
const SPAN: usize = 1 << 16;
/// Registers that lie outside of the world's records while a step runs.
const WINDOW: usize = 1 << 17;
/// How deep calls go, which the Appendix, "Implementation Limitations", leaves to us: frames, and registers of all of them.
const MOST_FRAMES: u32 = 1 << 16;
const MOST_REGISTERS: u32 = 1 << 20;
/// Instructions that are one unit of work, by what one takes beside one of JavaScript.
const PER_UNIT: u32 = 2;
/// Words of memory, or elements of a table, that one instruction's worth of work goes over.
const WORDS: u32 = 4;
/// How many of these an instruction goes over between two looks at the work.
const PIECE: u32 = 4096;

/// What memory.atomic.wait gives where another number lies there: 0 is for one that was woken, and 2 for one whose time was over.
const NOT_EQUAL: u64 = 1;

/// Why the instructions stop.
pub enum Rest {
    /// The work given is done.
    Work,
    /// Calls a function of JavaScript or of another instance, whose arguments and results stand from these registers of the two rows on.
    Calls {
        function: Ref<Function>,
        at: [u32; 2],
    },
    /// The results stand in the first registers.
    Returned,
    Trap(Trap),
    /// No function of the activation catches it.
    Throws(Ref<Exception>),
    /// The calls are too deep.
    Deep,
    /// The threads proposal, memory.atomic.notify at this place of the memory, for so many. How many woke goes into the register `to`.
    Notifies {
        memory: u32,
        at: u32,
        count: u32,
        to: u32,
    },
    /// The same, memory.atomic.wait: what lies there is what was expected, and it waits so many nanoseconds, or for ever where they are below zero.
    Waits {
        memory: u32,
        at: u32,
        most: i64,
        to: u32,
    },
}

/// A frame that waits for the one above it.
#[derive(Clone, Copy)]
struct Waits {
    function: u32,
    next: u32,
    base: [u32; 2],
}
const CELLS: u32 = 4;

/// The rows of an activation while it runs. Behind `held` the numbers are those of the window, and before it those of the record.
struct Frames<'a> {
    window: &'a mut Vec<u64>,
    /// The register that is the window's first.
    low: u32,
    held: u32,
    waits: Vec<Waits>,
    numbers: List<u64>,
    calls: List<u32>,
}

impl Frames<'_> {
    /// It has the rows of the activation, which `run` gives back where it rests.
    fn new<'a>(mem: &mut Mem, window: &'a mut Vec<u64>, of: Ref<Activation>) -> Frames<'a> {
        if window.is_empty() {
            window.resize(WINDOW + SPAN, 0);
        }
        let of = mem.edit(of);
        Frames {
            window,
            low: 0,
            held: 0,
            waits: Vec::new(),
            numbers: std::mem::take(&mut of.numbers),
            calls: std::mem::take(&mut of.calls),
        }
    }

    fn depth(&self) -> u32 {
        self.calls.len() / CELLS + self.waits.len() as u32
    }

    /// Has the frame that begins at this register in the window: its registers, where they are not there already.
    fn load(&mut self, mem: &mut Mem, base: u32, count: u16) {
        (self.low, self.held) = (base, base);
        self.reach(mem, base + u32::from(count));
        for i in 0..u32::from(count) {
            let of = self.numbers.get(mem, base + i);
            self.window[i as usize] = of.expect("the row reaches so far");
        }
    }

    fn reach(&mut self, mem: &mut Mem, end: u32) {
        let more = end.saturating_sub(self.numbers.len());
        if more > 0 {
            self.numbers = std::mem::take(&mut self.numbers).extend(mem, (0..more).map(|_| 0));
        }
    }

    /// Writes what the window has of the registers before `end`.
    fn save(&mut self, mem: &mut Mem, end: u32) {
        self.reach(mem, end);
        for i in self.held..end {
            let of = self.window[(i - self.low) as usize];
            self.numbers.set(mem, i, of);
        }
        let waits = self.waits.drain(..);
        let cells = waits.flat_map(|of| [of.function, of.next, of.base[0], of.base[1]]);
        self.calls = std::mem::take(&mut self.calls).extend(mem, cells);
    }

    /// Has room for a frame from this register on. `end`: where those of the frame before it end.
    fn room(&mut self, mem: &mut Mem, base: u32, end: u32) {
        if (base - self.low) as usize <= WINDOW {
            return;
        }
        self.save(mem, end);
        let from = (base - self.low) as usize;
        self.window.copy_within(from..(end - self.low) as usize, 0);
        (self.low, self.held) = (base, base);
    }

    fn of(&mut self, base: u32) -> &mut [u64; SPAN] {
        let from = (base - self.low) as usize;
        let of = &mut self.window[from..from + SPAN];
        of.try_into().expect("so many")
    }

    /// The frame that waits last, which goes on.
    #[inline(always)]
    fn back(&mut self, mem: &mut Mem) -> Option<Waits> {
        let waits = self.waits.pop();
        waits.or_else(|| self.back_far(mem))
    }

    #[cold]
    #[inline(never)]
    fn back_far(&mut self, mem: &mut Mem) -> Option<Waits> {
        let from = self.calls.len().checked_sub(CELLS)?;
        let cell = |i| self.calls.get(mem, from + i).expect("four of a frame");
        let waits = Waits {
            function: cell(0),
            next: cell(1),
            base: [cell(2), cell(3)],
        };
        self.calls = std::mem::take(&mut self.calls).cut(mem, from);
        Some(waits)
    }
}

/// What the instructions that make values read beside their operands.
pub(super) struct Around<'a> {
    pub store: &'a Store,
    /// The number of the module in the store.
    pub module: u32,
    pub made: &'a Compiled,
    pub instance: Ref<Instance>,
    /// Those of the function that runs.
    pub tables: &'a [Box<[u32]>],
}

impl Around<'_> {
    /// The bytes of a data segment.
    pub fn data(&self, index: u32) -> &[u8] {
        let of = &self.made.module.data[index as usize].bytes;
        &self.store.module_bytes(self.module)[of.clone()]
    }

    /// How many bytes a data segment has, or elements an element segment: none once it is dropped.
    pub fn length(&self, mem: &Mem, is_data: bool, index: u32) -> u64 {
        let elements = &self.made.module.elements;
        let place = index + if is_data { elements.len() as u32 } else { 0 };
        let dropped = &mem.get(self.instance).dropped;
        match (dropped.get(mem, place) == Some(1), is_data) {
            (true, _) => 0,
            (_, true) => self.made.module.data[index as usize].bytes.len() as u64,
            (_, false) => elements[index as usize].items.len() as u64,
        }
    }
}

/// The references of a frame, which few functions have, lie in the record all the time.
pub(super) struct References {
    row: List<Value>,
    base: u32,
}

impl References {
    pub fn get(&self, mem: &Mem, register: u16) -> Value {
        let of = self.row.get(mem, self.base + u32::from(register));
        of.expect("a register of the frame")
    }

    pub fn set(&self, mem: &mut Mem, register: u16, v: Value) {
        self.row.set(mem, self.base + u32::from(register), v);
    }

    /// The frame of a function begins at the register `base`.
    fn enter(&mut self, mem: &mut Mem, base: u32, code: &Code) {
        self.base = base;
        // One of them is the register that every frame has.
        if code.registers[1] > 1 {
            let more = (base + u32::from(code.registers[1])).saturating_sub(self.row.len());
            let row = std::mem::take(&mut self.row);
            self.row = row.extend(mem, (0..more).map(|_| Value::NULL));
            for i in code.params[1]..code.locals[1] {
                self.set(mem, i, Value::NULL);
            }
        }
    }
}

/// §4.2.9 "Memory Instances", while instructions run: the bytes of the instance's memory.
#[derive(Clone, Copy)]
struct Bytes {
    words: Cells<u64>,
    length: u64,
}

impl Bytes {
    /// Those of the memory of this number.
    fn of(mem: &Mem, memories: Cells<Value>, which: u32) -> Bytes {
        let Some(memory) = memories.get(mem, which) else {
            return Bytes {
                words: *List::default(),
                length: 0,
            };
        };
        let bytes = mem.get(mem.get(Memory::at(memory)).bytes);
        Bytes {
            words: bytes.words(),
            length: bytes.length().into(),
        }
    }

    fn has(self, at: u64, count: u64) -> bool {
        at + count <= self.length
    }

    /// The threads proposal: the place of so many bytes at an address and an offset, which is a multiple of them.
    fn aligned(self, address: u32, offset: u32, size: u32) -> Result<u64, Trap> {
        let at = u64::from(address) + u64::from(offset);
        if !at.is_multiple_of(size.into()) {
            return Err(Trap::Unaligned);
        }
        if self.has(at, size.into()) {
            Ok(at)
        } else {
            Err(Trap::Memory)
        }
    }

    /// Eight bytes there at most, as a number.
    fn some(self, mem: &Mem, at: u64, count: u32) -> u64 {
        match count {
            1 => self.words.load::<1>(mem, at),
            2 => self.words.load::<2>(mem, at),
            4 => self.words.load::<4>(mem, at),
            _ => self.words.load::<8>(mem, at),
        }
    }
}

/// Why the instructions between two calls stop.
enum Stop {
    /// The work given is done, or the next instruction is one of those that `run` has.
    Work,
    Other,
    Trap(Trap),
}

/// Where a function goes on, and what is left of the work that is given.
struct At {
    pc: usize,
    left: i64,
}

/// The number of the memory that an instruction is of: the one before it says so.
fn memory_of(ops: &[Op], pc: usize) -> u32 {
    let before = pc.checked_sub(1).map(|at| &ops[at]);
    let before = before.filter(|op| op.what == What::Memory);
    before.map_or(0, |op| op.k as u32)
}

/// Runs the instructions of one frame that change nothing but registers, memory and globals, up to one that does more. They are apart from the
/// others so that what they read lies in the machine's registers.
#[inline(never)]
fn within(
    mem: &mut Mem,
    function: &Code,
    r: &mut [u64; SPAN],
    mut bytes: Bytes,
    [memories, globals]: [Cells<Value>; 2],
    at: &mut At,
) -> Stop {
    let ops = &function.ops[..];
    let (mut pc, mut left) = (at.pc, at.left);
    let mut from = pc;
    let global = |mem: &Mem, k: u64| {
        let of = globals.get(mem, k as u32).expect("validation saw it");
        Global::at(of)
    };
    let stop = loop {
        let op = &ops[pc];
        pc += 1;
        /// Goes on at an instruction, or rests before it.
        macro_rules! goes {
            ($to:expr) => {{
                left -= (pc - from) as i64;
                pc = $to as usize;
                from = pc;
                if left <= 0 {
                    break Stop::Work;
                }
            }};
        }
        /// The vector in a register and the next, or puts one there.
        macro_rules! vector {
            ($at:expr) => {{
                let at = usize::from($at);
                u128::from(r[at + 1]) << 64 | u128::from(r[at])
            }};
            ($at:expr, $v:expr) => {{
                let (at, v): (usize, u128) = (usize::from($at), $v);
                (r[at], r[at + 1]) = (v as u64, (v >> 64) as u64);
            }};
        }
        macro_rules! steps {
            (
                compares { $($c:ident $ck:ident $cb:ident $cbk:ident $cn:ident = $co:literal ($ca:ident: $cta:ty, $cc:ident: $ctb:ty) $ce:block)* }
                binaries { $($b:ident $bk:ident = $bo:literal ($ba:ident: $bta:ty, $bb:ident: $btb:ty) -> $btr:ty $(as ($bsa:ty, $bsb:ty) -> $bsr:ty)? $be:block)* }
                divisions { $($d:ident $dk:ident = $do:literal ($da:ident: $dta:ty, $db:ident: $dtb:ty) -> $dtr:ty $de:block)* }
                unaries { $($u:ident = $uo:literal ($ua:ident: $uta:ty) -> $utr:ty $(as ($usa:ty) -> $usr:ty)? $ue:block)* }
                truncations { $($t:ident = $to:literal ($ta:ident: $tta:ty) -> $ttr:ty $te:block)* }
                saturations { $($s:ident = $so:literal ($sa:ident: $sta:ty) -> $str:ty $se:block)* }
                loads { $($l:ident = $lo:literal $ls:literal ($la:ident) -> $ltr:ty $le:block)* }
                stores { $($w:ident = $wo:literal $ws:literal $wt:ty)* }
            ) => {
                match op.what {
                    $(
                        What::$c => {
                            let ($ca, $cc) = (<$cta>::of(r[usize::from(op.b)]), <$ctb>::of(r[usize::from(op.c)]));
                            r[usize::from(op.a)] = $ce.cell();
                        }
                        What::$ck => {
                            let ($ca, $cc) = (<$cta>::of(r[usize::from(op.b)]), <$ctb>::of(op.k));
                            r[usize::from(op.a)] = $ce.cell();
                        }
                        What::$cb => {
                            let ($ca, $cc) = (<$cta>::of(r[usize::from(op.a)]), <$ctb>::of(r[usize::from(op.b)]));
                            if $ce {
                                goes!(op.low());
                            }
                        }
                        What::$cbk => {
                            let ($ca, $cc) = (<$cta>::of(r[usize::from(op.a)]), <$ctb>::of(op.k >> 32));
                            if $ce {
                                goes!(op.low());
                            }
                        }
                    )*
                    $(
                        What::$b => {
                            let ($ba, $bb) = (<$bta>::of(r[usize::from(op.b)]), <$btb>::of(r[usize::from(op.c)]));
                            r[usize::from(op.a)] = <$btr>::cell($be);
                        }
                        What::$bk => {
                            let ($ba, $bb) = (<$bta>::of(r[usize::from(op.b)]), <$btb>::of(op.k));
                            r[usize::from(op.a)] = <$btr>::cell($be);
                        }
                    )*
                    $(
                        What::$d => {
                            let ($da, $db) = (<$dta>::of(r[usize::from(op.b)]), <$dtb>::of(r[usize::from(op.c)]));
                            let made: Result<$dtr, Trap> = $de;
                            match made {
                                Ok(v) => r[usize::from(op.a)] = v.cell(),
                                Err(trap) => break Stop::Trap(trap),
                            }
                        }
                        What::$dk => {
                            let ($da, $db) = (<$dta>::of(r[usize::from(op.b)]), <$dtb>::of(op.k));
                            let made: Result<$dtr, Trap> = $de;
                            match made {
                                Ok(v) => r[usize::from(op.a)] = v.cell(),
                                Err(trap) => break Stop::Trap(trap),
                            }
                        }
                    )*
                    $(
                        What::$u => {
                            let $ua = <$uta>::of(r[usize::from(op.b)]);
                            r[usize::from(op.a)] = <$utr>::cell($ue);
                        }
                    )*
                    $(
                        What::$t => {
                            let $ta = <$tta>::of(r[usize::from(op.b)]);
                            let made: Result<$ttr, Trap> = $te;
                            match made {
                                Ok(v) => r[usize::from(op.a)] = v.cell(),
                                Err(trap) => break Stop::Trap(trap),
                            }
                        }
                    )*
                    $(
                        What::$s => {
                            let $sa = <$sta>::of(r[usize::from(op.b)]);
                            r[usize::from(op.a)] = <$str>::cell($se);
                        }
                    )*
                    $(
                        What::$l => {
                            let at = u64::from(r[usize::from(op.b)] as u32) + op.k;
                            if !bytes.has(at, $ls) {
                                break Stop::Trap(Trap::Memory);
                            }
                            let $la = bytes.words.load::<$ls>(mem, at);
                            r[usize::from(op.a)] = <$ltr>::cell($le);
                        }
                    )*
                    $(
                        What::$w => {
                            let at = u64::from(r[usize::from(op.b)] as u32) + op.k;
                            if !bytes.has(at, $ws) {
                                break Stop::Trap(Trap::Memory);
                            }
                            bytes.words.store::<$ws>(mem, at, r[usize::from(op.c)]);
                        }
                    )*
                    What::Constant => r[usize::from(op.a)] = op.k,
                    What::Memory => bytes = Bytes::of(mem, memories, op.k as u32),
                    What::Narrow => {
                        let v = r[usize::from(op.b)].checked_add(op.k);
                        let v = v.filter(|v| *v <= u32::MAX.into());
                        r[usize::from(op.a)] = match (v, op.c) {
                            (Some(v), _) => v,
                            (None, 0) => break Stop::Trap(Trap::Memory),
                            (None, 1) => break Stop::Trap(Trap::TableIndex),
                            (None, _) => u32::MAX.into(),
                        };
                    }
                    What::MoveVector => vector!(op.a, vector!(op.b)),
                    What::SelectVector => {
                        let from = if r[usize::from(op.k as u16)] as u32 != 0 { op.b } else { op.c };
                        vector!(op.a, vector!(from));
                    }
                    What::VectorOne => vector!(op.a, simd::one(op.low(), vector!(op.b))),
                    What::VectorTwo => {
                        vector!(op.a, simd::two(op.low(), vector!(op.b), vector!(op.c)));
                    }
                    What::VectorThree => {
                        let third = vector!(op.high() as u16);
                        vector!(op.a, simd::three(op.low(), vector!(op.b), vector!(op.c), third));
                    }
                    What::VectorShift => {
                        let by = r[usize::from(op.c)] as u32;
                        vector!(op.a, simd::shifted(op.low(), vector!(op.b), by));
                    }
                    What::VectorSplat => {
                        vector!(op.a, simd::splat(op.low(), r[usize::from(op.b)]));
                    }
                    What::VectorExtract => {
                        r[usize::from(op.a)] = simd::extracted(op.low(), vector!(op.b), op.high());
                    }
                    What::VectorReplace => {
                        let with = r[usize::from(op.c)];
                        vector!(op.a, simd::replaced(op.low(), vector!(op.b), op.high(), with));
                    }
                    What::VectorTest => {
                        r[usize::from(op.a)] = simd::tested(op.low(), vector!(op.b)).into();
                    }
                    What::VectorShuffle => {
                        let lanes = &function.tables[op.k as usize];
                        let lanes = (0..4).map(|i| u128::from(lanes[i]) << (32 * i)).sum();
                        vector!(op.a, simd::shuffled(vector!(op.b), vector!(op.c), lanes));
                    }
                    What::VectorLoad | What::VectorLoadLane => {
                        let number = op.high() & 0xFFFF;
                        let size = simd::size(number);
                        let at = u64::from(r[usize::from(op.b)] as u32) + u64::from(op.low());
                        if !bytes.has(at, size.into()) {
                            break Stop::Trap(Trap::Memory);
                        }
                        let low = bytes.some(mem, at, size.min(8));
                        let v = match op.what {
                            What::VectorLoadLane => {
                                simd::with_lane(size, vector!(op.c), op.high() >> 16, low)
                            }
                            _ if size == 16 => {
                                let high = bytes.words.load::<8>(mem, at + 8);
                                u128::from(high) << 64 | u128::from(low)
                            }
                            _ => simd::loaded(number, low),
                        };
                        vector!(op.a, v);
                    }
                    What::VectorStore => {
                        let at = u64::from(r[usize::from(op.b)] as u32) + op.k;
                        if !bytes.has(at, 16) {
                            break Stop::Trap(Trap::Memory);
                        }
                        let from = usize::from(op.c);
                        bytes.words.store::<8>(mem, at, r[from]);
                        bytes.words.store::<8>(mem, at + 8, r[from + 1]);
                    }
                    What::VectorStoreLane => {
                        let size = simd::size(op.high() & 0xFFFF);
                        let at = u64::from(r[usize::from(op.b)] as u32) + u64::from(op.low());
                        if !bytes.has(at, size.into()) {
                            break Stop::Trap(Trap::Memory);
                        }
                        let v = simd::lane_of(size, vector!(op.c), op.high() >> 16);
                        match size {
                            1 => bytes.words.store::<1>(mem, at, v),
                            2 => bytes.words.store::<2>(mem, at, v),
                            4 => bytes.words.store::<4>(mem, at, v),
                            _ => bytes.words.store::<8>(mem, at, v),
                        }
                    }
                    What::GetGlobalVector => {
                        let of = mem.get(global(mem, op.k));
                        let at = usize::from(op.a);
                        (r[at], r[at + 1]) = (of.number, of.high);
                    }
                    What::SetGlobalVector => {
                        let (of, at) = (global(mem, op.k), usize::from(op.c));
                        let of = mem.edit(of);
                        (of.number, of.high) = (r[at], r[at + 1]);
                    }
                    What::Move => r[usize::from(op.a)] = r[usize::from(op.b)],
                    What::Select => {
                        let from = if r[usize::from(op.k as u16)] as u32 != 0 { op.b } else { op.c };
                        r[usize::from(op.a)] = r[usize::from(from)];
                    }
                    What::Jump => goes!(op.low()),
                    What::BranchIf => {
                        if r[usize::from(op.a)] as u32 != 0 {
                            goes!(op.low());
                        }
                    }
                    What::BranchUnless => {
                        if r[usize::from(op.a)] as u32 == 0 {
                            goes!(op.low());
                        }
                    }
                    What::BranchTable => {
                        let of = &function.tables[op.k as usize];
                        let at = (r[usize::from(op.a)] as u32 as usize).min(of.len() - 1);
                        goes!(of[at]);
                    }
                    What::GetGlobal => {
                        r[usize::from(op.a)] = mem.get(global(mem, op.k)).number;
                    }
                    What::SetGlobal => {
                        let of = global(mem, op.k);
                        mem.edit(of).number = r[usize::from(op.c)];
                    }
                    What::MemorySize => r[usize::from(op.a)] = bytes.length / u64::from(PAGE),
                    _ => {
                        pc -= 1;
                        break Stop::Other;
                    }
                }
            };
        }
        renderer_wasm::numerics!(steps);
    };
    left -= (pc - from) as i64;
    *at = At { pc, left };
    stop
}

enum Unwound {
    Caught,
    /// No frame catches it.
    Out,
    /// The work given is done.
    Work,
}

/// §4.6.2 "Control Instructions", throw_ref: from the frame, which is a function and where its registers begin, to the first that catches
/// what the instruction before the next one threw.
#[cold]
#[inline(never)]
fn unwound(
    mem: &mut Mem,
    (made, tags): (&Compiled, Cells<Value>),
    frames: &mut Frames<'_>,
    references: &mut References,
    (running, base): &mut (u32, u32),
    at: &mut At,
    exception: Ref<Exception>,
) -> Unwound {
    while at.left > 0 {
        let function = &made.module.code[(*running - made.imported) as usize];
        let by = at.pc as u32 - 1;
        // A frame whose last act is the call is none any more.
        let is_over = matches!(
            function.ops[by as usize].what,
            What::TailCall | What::TailCallIndirect | What::TailCallReference
        );
        let (caught, asked) = match is_over {
            true => (None, 0),
            false => catch(mem, (function, by), tags, exception),
        };
        at.left -= 1 + i64::from(asked / 4);
        if let Some(caught) = caught {
            let of = mem.get(exception);
            let (numbers, values) = (*of.numbers, *of.references);
            let r = frames.of(*base);
            for (i, number) in (0..).zip(numbers.iter(mem)) {
                r[usize::from(caught.at[0]) + i] = number;
            }
            for i in 0..values.len() {
                let v = values.get(mem, i).expect("inside the list");
                references.set(mem, caught.at[1] + i as u16, v);
            }
            if let Some(into) = caught.exception {
                references.set(mem, into, Exception::value(exception));
            }
            at.left -= i64::from(numbers.len() + values.len());
            at.pc = caught.to as usize;
            return Unwound::Caught;
        }
        let Some(waits) = frames.back(mem) else {
            return Unwound::Out;
        };
        *running = waits.function;
        [*base, references.base] = waits.base;
        if *base < frames.held {
            let count = made.module.code[(*running - made.imported) as usize].registers[0];
            frames.load(mem, *base, count);
        }
        at.pc = waits.next as usize;
    }
    Unwound::Work
}

/// Runs the activation for the work that is left.
pub fn run(
    mem: &mut Mem,
    store: &Store,
    window: &mut Vec<u64>,
    activation: Ref<Activation>,
    may_wait: bool,
    work: &mut Work,
) -> Rest {
    let given = mem.get(activation);
    let instance = given.instance;
    let (mut base, mut done) = (given.base[0], given.done);
    let mut running = given.function;
    let pc = given.next as usize;
    let mut references = References {
        row: List::default(),
        base: given.base[1],
    };
    let spent = given.spent;
    let thrown = given.thrown;
    references.row = std::mem::take(&mut mem.edit(activation).references);
    let mut kept = Value::HOLE;
    let Instance {
        module: id,
        tables,
        memories,
        globals,
        tags,
        dropped,
        ..
    } = mem.get(instance);
    let (id, dropped) = (*id, **dropped);
    let [tables, memories, globals, tags] = [tables, memories, globals, tags].map(|of| **of);
    let made = store.compiled(id);
    let (module, imported) = (&made.module, made.imported);
    let segments = module.elements.len() as u32;
    let code = |k: u32| &module.code[(k - imported) as usize];
    let global = |mem: &Mem, k: u64| {
        let of = globals.get(mem, k as u32).expect("validation saw it");
        Global::at(of)
    };
    let table = |mem: &Mem, k: u32| {
        let of = tables.get(mem, k).expect("validation saw it");
        Table::at(of)
    };
    let mut bytes = Bytes::of(mem, memories, 0);
    // Which of them the next instruction is of is asked where there are several.
    let has_many = memories.len() > 1;
    let mut which = 0;
    let mut function = code(running);
    let mut frames = Frames::new(mem, window, activation);
    frames.load(mem, base, function.registers[0]);
    let mut r = frames.of(base);
    let given = work.left().max(1).saturating_mul(PER_UNIT.into());
    let mut at = At { pc, left: given };

    /// Goes on where an exception is caught, or breaks out of the loop.
    macro_rules! throws {
        ($exception:expr, $out:lifetime) => {{
            let exception = $exception;
            let mut frame = (running, base);
            let of = (made, tags);
            let went = unwound(mem, of, &mut frames, &mut references, &mut frame, &mut at, exception);
            (running, base) = frame;
            function = code(running);
            r = frames.of(base);
            match went {
                Unwound::Caught => {}
                Unwound::Out => break $out Rest::Throws(exception),
                Unwound::Work => {
                    kept = Exception::value(exception);
                    break $out Rest::Work;
                }
            }
        }};
    }

    let rest = 'runs: {
        if thrown != Value::HOLE {
            throws!(Exception::at(thrown), 'runs);
        }
        loop {
            // Calls and returns make no branch that `within` would rest at.
            if at.left <= 0 {
                break 'runs Rest::Work;
            }
            if has_many {
                bytes = Bytes::of(mem, memories, memory_of(&function.ops, at.pc));
            }
            match within(mem, function, r, bytes, [memories, globals], &mut at) {
                Stop::Work => break 'runs Rest::Work,
                Stop::Trap(trap) => break 'runs Rest::Trap(trap),
                Stop::Other => {}
            }
            if has_many {
                which = memory_of(&function.ops, at.pc);
                bytes = Bytes::of(mem, memories, which);
            }
            let op = &function.ops[at.pc];
            at.pc += 1;
            at.left -= 1;
            /// Rests in the middle of this instruction, `$count` words or elements further.
            macro_rules! goes_over {
                ($count:expr, $all:expr) => {{
                    at.left -= i64::from($count.div_ceil(WORDS));
                    done += $count;
                    if done < $all {
                        at.pc -= 1;
                        continue;
                    }
                    done = 0;
                }};
            }
            /// The frame of the function `$k` of the instance begins at these registers.
            macro_rules! enters {
                ($k:expr, $base:expr, $row:expr) => {{
                    running = $k;
                    let new = code(running);
                    let end = base + u32::from(function.registers[0]);
                    function = new;
                    base = $base;
                    if base > MOST_REGISTERS || frames.depth() > MOST_FRAMES {
                        break 'runs Rest::Deep;
                    }
                    frames.room(mem, base, end.max(base));
                    r = frames.of(base);
                    r[usize::from(new.params[0])..usize::from(new.locals[0])].fill(0);
                    references.enter(mem, $row, new);
                    at.pc = 0;
                }};
            }
            macro_rules! calls {
                ($k:expr) => {{
                    let k = $k;
                    let row = references.base + u32::from(op.c);
                    frames.waits.push(Waits {
                        function: running,
                        next: at.pc as u32,
                        base: [base, references.base],
                    });
                    enters!(k, base + u32::from(op.a), row);
                }};
            }
            /// The arguments go to the first registers of this frame, which is the called function's.
            macro_rules! becomes {
                ($k:expr) => {{
                    let k = $k;
                    let params = code(k).params;
                    r.copy_within(usize::from(op.a)..usize::from(op.a + params[0]), 0);
                    for i in 0..params[1] {
                        let v = references.get(mem, op.c + i);
                        references.set(mem, i, v);
                    }
                    enters!(k, base, references.base);
                }};
            }
            /// §4.6.2 "Control Instructions", call_ref: the function's record, and its number where it is one of this instance.
            macro_rules! referred {
                () => {{
                    let v = references.get(mem, op.b);
                    if v == Value::NULL {
                        break 'runs Rest::Trap(Trap::Null);
                    }
                    let found = Function::at(v);
                    let of = mem.get(found);
                    (found, (of.instance == instance).then_some(of.index))
                }};
            }
            /// The same of call_indirect.
            macro_rules! found {
                () => {{
                    let items = *mem.get(table(mem, op.high())).items;
                    let Some(v) = items.get(mem, r[usize::from(op.b)] as u32) else {
                        break 'runs Rest::Trap(Trap::TableIndex);
                    };
                    if v == Value::NULL {
                        break 'runs Rest::Trap(Trap::NullFunction);
                    }
                    let found = Function::at(v);
                    let of = mem.get(found);
                    if !module.defined.is(of.signature, op.low()) {
                        break 'runs Rest::Trap(Trap::Signature);
                    }
                    (found, (of.instance == instance).then_some(of.index))
                }};
            }
            macro_rules! leaves {
                ($function:expr) => {
                    break 'runs Rest::Calls {
                        function: $function,
                        at: [base + u32::from(op.a), references.base + u32::from(op.c)],
                    }
                };
            }
            macro_rules! record {
                ($k:expr) => {
                    Function::of(mem, instance, made, $k)
                };
            }
            macro_rules! around {
                () => {
                    Around {
                        store,
                        module: id,
                        made,
                        instance,
                        tables: &function.tables,
                    }
                };
            }
            /// Three operands of 32 bits.
            macro_rules! three {
                () => {
                    [op.a, op.b, op.c].map(|i| u64::from(r[usize::from(i)] as u32))
                };
            }
            match op.what {
                What::Return => {
                    r.copy_within(usize::from(op.a)..usize::from(op.a) + usize::from(op.b), 0);
                    for i in 0..op.k as u16 {
                        let v = references.get(mem, op.c + i);
                        references.set(mem, i, v);
                    }
                    let end = base + u32::from(op.b);
                    let Some(waits) = frames.back(mem) else {
                        frames.save(mem, end);
                        break 'runs Rest::Returned;
                    };
                    (running, function) = (waits.function, code(waits.function));
                    [base, references.base] = waits.base;
                    if base < frames.held {
                        frames.save(mem, end);
                        frames.load(mem, base, function.registers[0]);
                    }
                    r = frames.of(base);
                    at.pc = waits.next as usize;
                }
                What::Call => {
                    let k = op.k as u32;
                    if k < imported {
                        leaves!(record!(k));
                    }
                    calls!(k);
                }
                What::CallIndirect => match found!() {
                    (_, Some(k)) => calls!(k),
                    (of, None) => leaves!(of),
                },
                What::TailCall => {
                    let k = op.k as u32;
                    if k < imported {
                        leaves!(record!(k));
                    }
                    becomes!(k);
                }
                What::TailCallIndirect => match found!() {
                    (_, Some(k)) => becomes!(k),
                    (of, None) => leaves!(of),
                },
                What::CallReference => match referred!() {
                    (_, Some(k)) => calls!(k),
                    (of, None) => leaves!(of),
                },
                What::TailCallReference => match referred!() {
                    (_, Some(k)) => becomes!(k),
                    (of, None) => leaves!(of),
                },
                What::Trap => break 'runs Rest::Trap(Trap::Unreachable),
                What::Throw => {
                    let tag = tags.get(mem, op.k as u32).expect("validation saw it");
                    let tag = Tag::at(tag);
                    let params = Tag::params(mem, store, tag);
                    let row = params.iter().filter(|of| of.is_reference()).count() as u16;
                    let numbers = params.iter().filter(|of| !of.is_reference());
                    let numbers = numbers.map(|of| of.width() as usize).sum::<usize>();
                    at.left -= params.len() as i64;
                    let from = usize::from(op.a);
                    let numbers = r[from..from + numbers].iter().copied();
                    let numbers = List::default().extend(mem, numbers);
                    let values: Vec<_> = (0..row).map(|i| references.get(mem, op.c + i)).collect();
                    let values = List::default().extend(mem, values);
                    let exception = Exception::new(mem, tag, numbers, values);
                    throws!(exception, 'runs);
                }
                What::ThrowReference => {
                    let v = references.get(mem, op.b);
                    if v == Value::NULL {
                        break 'runs Rest::Trap(Trap::NullException);
                    }
                    throws!(Exception::at(v), 'runs);
                }
                What::MemoryGrow => {
                    let memory = memories.get(mem, which).expect("validation saw it");
                    let by = r[usize::from(op.b)] as u32;
                    let old = Memory::grow(mem, Memory::at(memory), by.min(MOST_PAGES + 1));
                    r[usize::from(op.a)] = old.unwrap_or(u32::MAX).into();
                    bytes = Bytes::of(mem, memories, which);
                }
                What::Atomic | What::AtomicStore => {
                    let access = Access::of(op.high()).expect("the compiler saw it");
                    let from = usize::from(op.b);
                    let at = match bytes.aligned(r[from] as u32, op.low(), access.size) {
                        Ok(at) => at,
                        Err(trap) => break 'runs Rest::Trap(trap),
                    };
                    let old = bytes.some(mem, at, access.size);
                    // Those that it does not take are any numbers.
                    let given = [1, 2].map(|i| r.get(from + i).copied().unwrap_or(0));
                    if let Some(new) = access.written(old, given) {
                        match access.size {
                            1 => bytes.words.store::<1>(mem, at, new),
                            2 => bytes.words.store::<2>(mem, at, new),
                            4 => bytes.words.store::<4>(mem, at, new),
                            _ => bytes.words.store::<8>(mem, at, new),
                        }
                    }
                    if op.what == What::Atomic {
                        r[usize::from(op.a)] = old;
                    }
                }
                What::AtomicNotify | What::AtomicWait => {
                    let from = usize::from(op.b);
                    let size = op.high();
                    let place = match bytes.aligned(r[from] as u32, op.low(), size) {
                        Ok(at) => at,
                        Err(trap) => break 'runs Rest::Trap(trap),
                    };
                    let (at, to) = (place as u32, base + u32::from(op.a));
                    if op.what == What::AtomicNotify {
                        let count = r[from + 1] as u32;
                        break 'runs Rest::Notifies {
                            memory: which,
                            at,
                            count,
                            to,
                        };
                    }
                    let memory = memories.get(mem, which).expect("validation saw it");
                    let is_shared = mem.get(mem.get(Memory::at(memory)).bytes).is_shared();
                    if !is_shared || !may_wait {
                        break 'runs Rest::Trap(Trap::Wait);
                    }
                    if bytes.some(mem, place, size) == r[from + 1] {
                        let most = r[from + 2] as i64;
                        break 'runs Rest::Waits {
                            memory: which,
                            at,
                            most,
                            to,
                        };
                    }
                    r[usize::from(op.a)] = NOT_EQUAL;
                }
                What::MemoryCopy => {
                    let [to, from, count] = three!();
                    let of = match op.k as u32 {
                        of if of == which => bytes,
                        of => Bytes::of(mem, memories, of),
                    };
                    if !bytes.has(to, count) || !of.has(from, count) {
                        break 'runs Rest::Trap(Trap::Memory);
                    }
                    let all = count.div_ceil(8) as u32;
                    let now = (all - done).min(PIECE);
                    for i in done..done + now {
                        // From the end on where the bytes read are else written over before.
                        let i = u64::from(i) * 8;
                        let size = (count - i).min(8);
                        let i = if from < to { count - i - size } else { i };
                        copied(mem, [of.words, bytes.words], from + i, to + i, size);
                    }
                    goes_over!(now, all);
                }
                What::MemoryFill => {
                    let [to, with, count] = three!();
                    if !bytes.has(to, count) {
                        break 'runs Rest::Trap(Trap::Memory);
                    }
                    let with = u64::from(with as u8) * 0x0101_0101_0101_0101;
                    let all = count.div_ceil(8) as u32;
                    let now = (all - done).min(PIECE);
                    for i in done..done + now {
                        let i = u64::from(i) * 8;
                        written(mem, bytes.words, to + i, (count - i).min(8), with);
                    }
                    goes_over!(now, all);
                }
                What::MemoryInit => {
                    let [to, from, count] = three!();
                    let segment = &module.data[op.k as usize].bytes;
                    let is_dropped = dropped.get(mem, segments + op.k as u32) == Some(1);
                    let length = if is_dropped { 0 } else { segment.len() as u64 };
                    if from + count > length || !bytes.has(to, count) {
                        break 'runs Rest::Trap(Trap::Memory);
                    }
                    let all = count.div_ceil(8) as u32;
                    let now = (all - done).min(PIECE);
                    let of = &store.module_bytes(id)[segment.clone()];
                    for i in done..done + now {
                        let i = u64::from(i) * 8;
                        let size = (count - i).min(8);
                        let mut word = [0; 8];
                        let first = (from + i) as usize;
                        word[..size as usize].copy_from_slice(&of[first..first + size as usize]);
                        written(mem, bytes.words, to + i, size, u64::from_le_bytes(word));
                    }
                    goes_over!(now, all);
                }
                What::DataDrop => dropped.set(mem, segments + op.k as u32, 1),
                What::ElementDrop => {
                    dropped.set(mem, op.k as u32, 1);
                    let elements = *mem.get(instance).elements;
                    elements.set(mem, op.k as u32, Value::HOLE);
                }
                What::Null => references.set(mem, op.a, Value::NULL),
                What::MoveReference => {
                    let v = references.get(mem, op.b);
                    references.set(mem, op.a, v);
                }
                What::SelectReference => {
                    let from = if r[usize::from(op.k as u16)] as u32 != 0 {
                        op.b
                    } else {
                        op.c
                    };
                    let v = references.get(mem, from);
                    references.set(mem, op.a, v);
                }
                What::GetGlobalReference => {
                    let v = mem.get(global(mem, op.k)).reference;
                    references.set(mem, op.a, v);
                }
                What::SetGlobalReference => {
                    let of = global(mem, op.k);
                    let v = references.get(mem, op.c);
                    mem.edit(of).reference = v;
                }
                What::FunctionReference => {
                    let v = Function::value(record!(op.k as u32));
                    references.set(mem, op.a, v);
                }
                What::IsNull => {
                    let is = references.get(mem, op.b) == Value::NULL;
                    r[usize::from(op.a)] = is.into();
                }
                What::TableGet => {
                    let items = *mem.get(table(mem, op.k as u32)).items;
                    let Some(v) = items.get(mem, r[usize::from(op.b)] as u32) else {
                        break 'runs Rest::Trap(Trap::TableIndex);
                    };
                    references.set(mem, op.a, v);
                }
                What::TableSet => {
                    let items = *mem.get(table(mem, op.k as u32)).items;
                    let place = r[usize::from(op.b)] as u32;
                    if place >= items.len() {
                        break 'runs Rest::Trap(Trap::TableIndex);
                    }
                    let v = references.get(mem, op.c);
                    items.set(mem, place, v);
                }
                What::TableSize => {
                    r[usize::from(op.a)] = mem.get(table(mem, op.k as u32)).items.len().into();
                }
                What::TableGrow => {
                    let of = table(mem, op.k as u32);
                    let by = r[usize::from(op.c)] as u32;
                    let with = references.get(mem, op.b);
                    if done == 0 && !Table::may_grow(mem, of, by) {
                        r[usize::from(op.a)] = u32::MAX.into();
                        continue;
                    }
                    let now = (by - done).min(PIECE);
                    Table::grow(mem, of, now, with);
                    goes_over!(now, by);
                    r[usize::from(op.a)] = (mem.get(of).items.len() - by).into();
                }
                What::TableFill => {
                    let items = *mem.get(table(mem, op.k as u32)).items;
                    let [to, count] = [op.a, op.c].map(|i| r[usize::from(i)] as u32);
                    if u64::from(to) + u64::from(count) > items.len().into() {
                        break 'runs Rest::Trap(Trap::TableIndex);
                    }
                    let with = references.get(mem, op.b);
                    let now = (count - done).min(PIECE);
                    for i in done..done + now {
                        items.set(mem, to + i, with);
                    }
                    goes_over!(now, count);
                }
                What::TableCopy => {
                    let into = *mem.get(table(mem, op.low())).items;
                    let of = *mem.get(table(mem, op.high())).items;
                    let [to, from, count] = three!();
                    if from + count > of.len().into() || to + count > into.len().into() {
                        break 'runs Rest::Trap(Trap::TableIndex);
                    }
                    let [to, from, count] = [to, from, count].map(|v| v as u32);
                    let now = (count - done).min(PIECE);
                    for i in done..done + now {
                        let i = if from < to { count - 1 - i } else { i };
                        let v = of.get(mem, from + i).expect("looked at above");
                        into.set(mem, to + i, v);
                    }
                    goes_over!(now, count);
                }
                What::TableInit => {
                    let into = *mem.get(table(mem, op.low())).items;
                    let length = around!().length(mem, false, op.high());
                    let [to, from, count] = three!();
                    if to + count > into.len().into() {
                        break 'runs Rest::Trap(Trap::TableIndex);
                    }
                    if from + count > length {
                        break 'runs Rest::Trap(Trap::SegmentAccess);
                    }
                    let [to, from, count] = [to, from, count].map(|v| v as u32);
                    let now = (count - done).min(PIECE);
                    for i in done..done + now {
                        let v = segment(mem, &around!(), op.high(), from + i);
                        into.set(mem, to + i, v);
                    }
                    goes_over!(now, count);
                }
                _ => {
                    let around = around!();
                    let went = aggregate::goes(mem, &around, op, &mut r[..], &references, done);
                    match went {
                        Ok((now, all)) => goes_over!(now, all),
                        Err(trap) => break 'runs Rest::Trap(trap),
                    }
                }
            }
        }
    };
    if matches!(rest, Rest::Work | Rest::Calls { .. }) {
        let end = base + u32::from(function.registers[0]);
        frames.save(mem, end);
    }
    let (numbers, calls) = (frames.numbers, frames.calls);
    let spent = u64::from(spent) + given.abs_diff(at.left);
    work.charge(spent / u64::from(PER_UNIT));
    let of = mem.edit(activation);
    (of.numbers, of.calls, of.references) = (numbers, calls, references.row);
    of.base = [base, references.base];
    of.thrown = kept;
    (of.function, of.next, of.done) = (running, at.pc as u32, done);
    of.spent = (spent % u64::from(PER_UNIT)) as u32;
    rest
}

/// Copies at most eight bytes from the one memory to the other.
#[inline]
fn copied(mem: &mut Mem, [of, words]: [Cells<u64>; 2], at: u64, to: u64, count: u64) {
    if count == 8 {
        let bits = of.load::<8>(mem, at);
        return words.store::<8>(mem, to, bits);
    }
    let mut bits = 0;
    for i in 0..count {
        bits |= of.load::<1>(mem, at + i) << (i * 8);
    }
    written(mem, words, to, count, bits);
}

#[inline]
pub(super) fn written(mem: &mut Mem, words: Cells<u64>, to: u64, count: u64, bits: u64) {
    if count == 8 {
        return words.store::<8>(mem, to, bits);
    }
    for i in 0..count {
        words.store::<1>(mem, to + i, bits >> (i * 8));
    }
}
