//! WebAssembly's store (webassembly.github.io/spec/core, §4.2 Runtime Structure): what a path has of it lies in records, and a module
//! that they are of is a content of the store.

mod aggregate;
mod call;
mod constant;
mod js_string;
mod link;
mod modules;
mod run;
mod thrown;

pub use aggregate::{Array, Struct};
pub use call::{Into, NATIVE, exported, give, give_to, places, reference, runs, shown};
pub use link::{held, instantiate, object_under};
pub use modules::{Compiled, Made, Modules, options_named};
use run::{Rest, run};
pub use thrown::{Exception, Tag};

use crate::bytes::Bytes;
use crate::machine::{Early, Next, Step};
use crate::object::tag;
use crate::realm::Realm;
use crate::store::Store;
use renderer_heap::{List, Mem, Ref, Value, record};
use renderer_wasm::{Builtin, Limits, Signature, Type};

record! {
    /// §4.2.6 "Module Instances". Its functions, tables, memories and globals are the records of those, in the order of their numbers.
    pub struct Instance = 149 {
        gap: u16,
        /// The number of its module in the store.
        pub module: u32,
        /// The realm that it was made in.
        pub realm: Ref<Realm>,
        /// A hole for each function that nobody has referred to yet: see `Function::of`.
        pub functions: List<Value>,
        pub tables: List<Value>,
        pub memories: List<Value>,
        pub globals: List<Value>,
        pub tags: List<Value>,
        /// For each element segment whose elements expressions make a `Row` of these, and else a hole.
        pub elements: List<Value>,
        /// 1 for each element segment, and behind these for each data segment, that was dropped.
        pub dropped: List<u8>,
    }
}

record! {
    /// §4.2.7 "Function Instances": of an instance, or a function of JavaScript.
    pub struct Function = 144 {
        /// One more than the number of the `Builtin` that it is, or 0. Such a one is of no instance and has no callee.
        pub builtin: u16,
        /// Its number in the instance's module.
        pub index: u32,
        /// None for one of JavaScript, which is the callee.
        pub instance: Ref<Instance>,
        pub callee: Value,
        /// WebAssembly JavaScript Interface §5.6 "Exported Functions": the object that a script has for it, or a hole.
        pub object: Value,
        /// The number of its type in the store.
        pub signature: u32,
        gap2: u32,
    }
}

record! {
    /// §4.2.9 "Memory Instances".
    pub struct Memory = 145 {
        /// 1 where addresses have 64 bits.
        pub is_wide: u16,
        /// The most pages that it may have, or `u32::MAX` where none are stated.
        pub most: u32,
        pub bytes: Ref<Bytes>,
        /// The ArrayBuffer over it, or a hole until one is asked for.
        pub buffer: Value,
        /// The Memory object that a script has for it, or a hole.
        pub object: Value,
    }
}

record! {
    /// §4.2.8 "Table Instances".
    pub struct Table = 146 {
        /// 1 where addresses have 64 bits.
        pub is_wide: u16,
        /// `Type::number`.
        pub of: u32,
        /// The most elements that it may have, or `u64::MAX` where none are stated.
        pub most: u64,
        pub items: List<Value>,
        pub object: Value,
    }
}

record! {
    /// §4.2.10 "Global Instances": a number or a reference.
    pub struct Global = 147 {
        pub is_mutable: u16,
        /// `Type::number`.
        pub of: u32,
        pub number: u64,
        /// The upper half of a vector.
        pub high: u64,
        pub reference: Value,
        pub object: Value,
    }
}

record! {
    /// §4.2.17 "Stack", of one call from outside of WebAssembly: the registers of its frames one behind the other, and what each frame that waits
    /// goes on with.
    pub struct Activation = 148 {
        gap: u16,
        /// The function that runs, its next instruction, and how far that is if it rests in its middle.
        pub function: u32,
        pub instance: Ref<Instance>,
        pub numbers: List<u64>,
        pub references: List<Value>,
        /// For each frame that waits: its function, its next instruction, and how far the one above it begins behind it in each row.
        pub calls: List<u32>,
        pub next: u32,
        pub done: u32,
        /// Instructions that are no whole unit of work yet.
        pub spent: u32,
        gap2: u32,
        /// What was thrown at the instruction before the next one and is not caught yet, or a hole.
        pub thrown: Value,
        /// Where the registers of the running frame begin.
        pub base: [u32; 2],
    }
}

/// Pages of a memory, and the bytes of one.
///
/// Residual. Not covered: a memory of 65,536 pages, whose last is refused, since a buffer's length has 32 bits. The next diff builds: the
/// length of a buffer in 64 bits (`Bytes`). Absence shows as: a `memory.grow` to 4 GiB that gives -1.
pub const MOST_PAGES: u32 = 65_535;
pub const PAGE: u32 = 65_536;
/// Elements of a table: WebAssembly JavaScript Interface §8 "Implementation-defined Limits".
pub const MOST_ELEMENTS: u32 = 10_000_000;

macro_rules! handles {
    ($($of:ident)*) => { $(
        impl $of {
            pub fn value(r: Ref<$of>) -> Value {
                Value::handle::<{ tag::STATE }, _>(r)
            }

            #[inline]
            pub fn at(v: Value) -> Ref<$of> {
                v.as_handle::<{ tag::STATE }, $of>()
                    .expect(concat!("the record of a ", stringify!($of)))
            }
        }
    )* };
}
handles!(Instance Function Memory Table Global Activation Tag Exception Struct Array);

impl Function {
    /// The function of this number among those of an instance.
    pub fn of(
        mem: &mut Mem,
        instance: Ref<Instance>,
        made: &Compiled,
        index: u32,
    ) -> Ref<Function> {
        let of = mem.get(instance);
        let functions = *of.functions;
        let there = functions.get(mem, index).expect("validation saw it");
        if there != Value::HOLE {
            return Function::at(there);
        }
        let (r, new) = mem.make::<Function>(0);
        (new.index, new.instance) = (index, instance);
        (new.callee, new.object) = (Value::HOLE, Value::HOLE);
        new.signature = made.module.type_of(index);
        functions.set(mem, index, Function::value(r));
        r
    }

    /// One of JavaScript, which a module imports as this type.
    pub fn of_callee(mem: &mut Mem, callee: Value, signature: u32) -> Ref<Function> {
        let (r, new) = mem.make::<Function>(0);
        (new.callee, new.object) = (callee, Value::HOLE);
        new.signature = signature;
        r
    }

    pub fn of_builtin(mem: &mut Mem, builtin: Builtin, signature: u32) -> Ref<Function> {
        let r = Function::of_callee(mem, Value::HOLE, signature);
        mem.edit(r).builtin = builtin as u16 + 1;
        r
    }

    pub fn signature<'s>(mem: &Mem, store: &'s Store, r: Ref<Function>) -> &'s Signature {
        store.wasm.types.signature(mem.get(r).signature)
    }
}

impl Activation {
    /// A call of a function, whose parameters are the first of the rows.
    pub fn new(mem: &mut Mem, store: &Store, function: Ref<Function>) -> Ref<Activation> {
        let Function {
            index, instance, ..
        } = *mem.get(function);
        let registers = if instance.is_none() {
            let of = Function::signature(mem, store, function);
            let count = |of: &[Type]| of.iter().map(|of| of.width()).sum::<u32>();
            [count(&of.params).max(count(&of.results)); 2]
        } else {
            let of = store.compiled(mem.get(instance).module);
            of.module.code[(index - of.imported) as usize]
                .registers
                .map(u32::from)
        };
        let numbers = List::of_defaults(mem, registers[0]);
        let references = List::default().extend(mem, (0..registers[1]).map(|_| Value::NULL));
        let (r, new) = mem.make::<Activation>(0);
        (new.function, new.instance) = (index, instance);
        (new.numbers, new.references) = (numbers, references);
        new.thrown = Value::HOLE;
        r
    }
}

impl Memory {
    /// A memory of zeros with so many pages, or none where there is no room for them.
    pub fn new(mem: &mut Mem, limits: Limits) -> Option<Ref<Memory>> {
        let least = u32::try_from(limits.least).ok();
        let least = least.filter(|least| *least <= MOST_PAGES)?;
        // More than fit are as many as one can never have.
        let most = limits.most.unwrap_or(u64::MAX);
        let most = u32::try_from(most).unwrap_or(u32::MAX);
        let room = most.min(MOST_PAGES).max(least);
        let bytes = Bytes::of_memory(mem, least * PAGE, room * (PAGE / 8));
        if limits.is_shared {
            Bytes::share(mem, bytes);
            mem.edit(bytes).most = most.min(MOST_PAGES) * PAGE;
        }
        let (r, new) = mem.make::<Memory>(0);
        (new.most, new.bytes) = (most, bytes);
        new.is_wide = limits.is_wide.into();
        (new.buffer, new.object) = (Value::HOLE, Value::HOLE);
        Some(r)
    }

    /// Whether agents share the one that is behind an object.
    pub fn is_shared(mem: &Mem, v: Value) -> bool {
        mem.get(mem.get(Memory::at(v)).bytes).is_shared()
    }

    /// Another over the same bytes, for the object of another agent.
    pub fn shared(mem: &mut Mem, v: Value) -> Value {
        let Memory {
            is_wide,
            most,
            bytes,
            ..
        } = *mem.get(Memory::at(v));
        let (r, new) = mem.make::<Memory>(0);
        (new.is_wide, new.most, new.bytes) = (is_wide, most, bytes);
        (new.buffer, new.object) = (Value::HOLE, Value::HOLE);
        Memory::value(r)
    }

    pub fn pages(mem: &Mem, r: Ref<Memory>) -> u32 {
        mem.get(mem.get(r).bytes).length() / PAGE
    }

    /// §4.7.1 "Allocation", growmem: how many pages there were, or none where it does not grow so far. A buffer over the memory is detached, or one
    /// that agents share has its length no more: WebAssembly JavaScript Interface §5.3 "refresh the Memory buffer".
    pub fn grow(mem: &mut Mem, r: Ref<Memory>, by: u32) -> Option<u32> {
        let (old, most) = (Memory::pages(mem, r), mem.get(r).most.min(MOST_PAGES));
        let new = old.checked_add(by).filter(|new| *new <= most)?;
        let old_bytes = mem.get(r).bytes;
        let of = mem.get(old_bytes);
        if of.is_shared() || of.is_resizable() {
            Bytes::lengthen(mem, old_bytes, new * PAGE);
        } else {
            let bytes = Bytes::lengthened(mem, old_bytes, new * PAGE);
            Memory::take(mem, r, bytes);
        }
        Some(old)
    }

    /// Has other bytes, which no buffer is over yet.
    fn take(mem: &mut Mem, r: Ref<Memory>, bytes: Ref<Bytes>) {
        let of = mem.edit(r);
        (of.bytes, of.buffer) = (bytes, Value::HOLE);
    }

    /// WebAssembly JavaScript Interface §5.3 toResizableBuffer() and toFixedLengthBuffer(): the buffer over the memory is one whose length may
    /// change, or not. The one that is of the other kind is detached.
    pub fn become_resizable(mem: &mut Mem, r: Ref<Memory>, is: bool) {
        let Memory { bytes, most, .. } = *mem.get(r);
        if mem.get(bytes).is_resizable() == is {
            return;
        }
        let most = most.min(MOST_PAGES) * PAGE;
        if mem.get(bytes).is_shared() {
            // The buffer that it had stays as it is.
            Bytes::be_resizable(mem, bytes, is.then_some(most));
            mem.edit(r).buffer = Value::HOLE;
        } else {
            let length = mem.get(bytes).length();
            let new = Bytes::lengthened(mem, bytes, length);
            Bytes::be_resizable(mem, new, is.then_some(most));
            Memory::take(mem, r, new);
        }
    }
}

impl Table {
    /// One without elements yet.
    pub fn new(mem: &mut Mem, of: Type, most: Option<u64>, is_wide: bool) -> Ref<Table> {
        let (r, new) = mem.make::<Table>(0);
        (new.of, new.most) = (of.number(), most.unwrap_or(u64::MAX));
        new.is_wide = is_wide.into();
        new.object = Value::HOLE;
        r
    }

    /// Whether it may have so many elements more.
    pub fn may_grow(mem: &Mem, r: Ref<Table>, by: u32) -> bool {
        let of = mem.get(r);
        let new = of.items.len().checked_add(by);
        new.is_some_and(|new| u64::from(new) <= of.most.min(MOST_ELEMENTS.into()))
    }

    /// §4.7.1 "Allocation", growtable.
    pub fn grow(mem: &mut Mem, r: Ref<Table>, by: u32, with: Value) {
        let items = std::mem::take(&mut mem.edit(r).items).extend(mem, (0..by).map(|_| with));
        mem.edit(r).items = items;
    }
}

impl Global {
    pub fn new(mem: &mut Mem, of: Type, is_mutable: bool) -> Ref<Global> {
        let (r, new) = mem.make::<Global>(0);
        (new.of, new.is_mutable) = (of.number(), is_mutable.into());
        (new.reference, new.object) = (Value::NULL, Value::HOLE);
        r
    }
}

/// The module of the number in the store as soon as it is compiled, for whose making the path pays then.
pub fn module<'s>(s: &mut Step<'_, 's>, id: u32) -> Early<&'s Made> {
    /// Work of one step of a compiler, which is a turn's: what it makes is no part of the path.
    const PIECE: u32 = 20_000;
    let store: &'s Store = s.interpreter.store;
    if !store.compiles(id, PIECE) {
        s.work.rest();
        return Err(Next::More);
    }
    let made = store.module(id).expect("just made");
    s.work.charge(made.work);
    Ok(made)
}
