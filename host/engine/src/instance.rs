//! One instance of the shipped engine: the Memory64 WASM build (the production ABI link, qjs.wasm), compiled by
//! the zone (`compile_bytes`, kept by module_cache.rs) and instantiated by wasmtime inside a sandboxed engine process (engine_process.rs). The
//! WASM sandbox is the instance's inner wall: it reaches nothing but the imports `imports.rs` defines, and every
//! address it hands back is checked against its own linear memory before the process reads through it.

use std::sync::atomic::{AtomicBool, Ordering};

use wasmtime::{
    Config, Engine, FuncType, Instance, Linker, Memory, Module, ResourceLimiter, Store, Val,
    ValType,
};

use super::abi::{EXPORTS, ExportTable};
use super::imports;
use super::protocol::ENGINE_HEAP_MAX;
use apiclient_images::edge::Edge;

/// A function type spelled `<results>(<params>)` over i32, i64, f32, f64: `i32(i64,i32)`, `(i64)`. An import's
/// declared type and a host entry's, and an export's and the host's call of it, are compared in this spelling.
pub fn spell(ty: &FuncType) -> String {
    let list = |it: &mut dyn Iterator<Item = ValType>| {
        it.map(|v| match v {
            ValType::I32 => "i32",
            ValType::I64 => "i64",
            ValType::F32 => "f32",
            ValType::F64 => "f64",
            ValType::V128 => "v128",
            ValType::Ref(_) => "ref",
        })
        .collect::<Vec<_>>()
        .join(",")
    };
    format!("{}({})", list(&mut ty.results()), list(&mut ty.params()))
}

/// The engine process's side of an instance's output: where the bytes the instance writes to its stdout (1)
/// and stderr (2) go.
pub struct Host {
    pub output: fn(u8, &[u8]),
    pub storage: Storage,
    pub fonts: Fonts,
    /// The image decoders, which draw into the instance's memory.
    pub images: Edge,
    /// The zone's last grant of the platform's room and the heap size it was made at (`grant_room`).
    room: Option<RoomGrant>,
    /// The most the instance's linear memory may hold, as the zone last stated it.
    ceiling: u64,
}

/// What this process may still allocate outside the instance's linear memory once the heap has reached its wall:
/// the frames it reads and writes (a reply body copied out of its frame before it is placed, a disk tier read)
/// and the runtime's own bookkeeping. A grant measures what the process holds then, so this is the growth of
/// those holdings within one grant.
/// A placeholder no run chose: the census's engine-process sampler measures the process's private writable
/// mappings outside the linear memory, and its rise within a run is what this must cover.
pub(crate) const HOST_HEADROOM_BYTES: u64 = 128 << 20;

/// The zone's disk tier as the engine process reaches it. A write and a read stream their bytes between the
/// instance's memory and the channel, so the process allocates nothing beside them however large the blob,
/// since a write is a sale's at the RAM floor: `write` sends `parts` as one blob and answers its key, 0 where
/// the zone refused; `read` hands `sink` the `len` bytes at `off` of blob `key` in order and answers false,
/// having handed none, where the zone refused; `drop` is unanswered. The platform's room is asked for the same way.
#[derive(Clone, Copy)]
pub struct Storage {
    pub write: fn(parts: &[&[u8]]) -> u64,
    pub read: SpillRead,
    pub drop: fn(key: u64, len: u64),
    /// Asks the zone for room for `bytes` more, waiting for it, and answers what the process may commit now.
    pub room: fn(bytes: u64) -> u64,
}

/// The machine's fonts as the engine process reaches them: the reply to a question (font_platform.h's forms), and the file a reply
/// named.
#[derive(Clone, Copy)]
pub struct Fonts {
    pub ask: fn(question: &[u8]) -> Vec<u8>,
    pub read: fn(key: &[u8]) -> Vec<u8>,
}

pub type SpillRead = fn(key: u64, off: u64, len: u64, sink: &mut dyn FnMut(&[u8])) -> bool;

/// The bytes of the platform's room the zone granted and the instance's linear memory size then.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RoomGrant {
    pub(crate) bytes: u64,
    pub(crate) heap: u64,
}

impl Host {
    /// `ceiling` is the zone's first statement of the most the instance's linear memory may hold, which
    /// bounds its instantiation as well.
    pub fn new(output: fn(u8, &[u8]), storage: Storage, fonts: Fonts, ceiling: u64) -> Host {
        Host {
            output,
            storage,
            fonts,
            images: Edge::new(),
            room: None,
            ceiling,
        }
    }

    /// The most the instance's linear memory may hold now: the heap at the zone's last grant plus the room it
    /// granted, less the process's own headroom (HOST_HEADROOM_BYTES), and never past the ceiling; the ceiling
    /// alone before the first grant.
    fn wall(&self) -> u64 {
        match self.room {
            None => self.ceiling,
            Some(g) => g
                .heap
                .saturating_add(g.bytes)
                .saturating_sub(HOST_HEADROOM_BYTES)
                .min(self.ceiling),
        }
    }

    /// The room left below the wall with the heap now `heap`: what the platform states to the engine is the
    /// growth it then grants.
    pub(crate) fn room(&self, heap: u64) -> u64 {
        assert!(
            self.room.is_some(),
            "the engine asked for the platform's room before the zone granted any"
        );
        self.wall().saturating_sub(heap)
    }
}

/// The platform refuses the instance's linear memory growth past its wall (`Host::wall`, the zone's grant), as a
/// browser's WebAssembly.Memory grow fails when the OS refuses the commit: memory.grow answers -1, which
/// emscripten's resize reads as the refusal ram_limit.c's growth-refused edge records, so the engine meets its
/// RAM floor there and not at the kernel's limit, which the process's own allocations meet too. The wall is the
/// platform's, so the engine's own accounting of it is not trusted to keep under it. The zone is asked before a refusal, and the
/// instance waits while it takes room from others of its own (session.rs's make_room). A sixteenth of the heap is asked beside the
/// growth, so a heap that grows by single pages asks a few times over its life.
impl ResourceLimiter for Host {
    fn memory_growing(
        &mut self,
        current: usize,
        desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        let (heap, desired) = (current as u64, desired as u64);
        if self.room.is_some() && desired > self.wall() && desired <= self.ceiling {
            self.room = Some(RoomGrant {
                bytes: (self.storage.room)(desired - heap + heap / 16),
                heap,
            });
        }
        Ok(desired <= self.wall())
    }

    fn table_growing(
        &mut self,
        _current: usize,
        _desired: usize,
        _maximum: Option<usize>,
    ) -> wasmtime::Result<bool> {
        Ok(true)
    }
}

pub struct EngineInstance {
    pub(super) store: Store<Host>,
    pub(super) memory: Memory,
    pub(super) exports: ExportTable,
}

/// The native stack wasm frames may take. The engine's own calls trampoline onto its heap stack, so only the C
/// frames a native callback re-enters are live at once; a dev JS_CallInternal frame is about 7 KiB under
/// Cranelift's default pipeline, so 8 MiB holds over a thousand, and stays until real-site nesting is measured.
/// A frame past it traps, and the trap is reported as the instance failing.
pub const WASM_STACK_BYTES: usize = 8 << 20;
/// The thread an engine instance runs on: wasm frames run on the native stack, so it holds the wasm stack and
/// room for the host's own frames beneath it, which the process's main thread is not sized for.
pub const ENGINE_THREAD_STACK_BYTES: usize = WASM_STACK_BYTES + (8 << 20);

/// The link's target (engine/build.mjs's WASM_TARGET and WASM_SJLJ): Memory64 and the exception-handling
/// proposal, under Cranelift's default optimizer and register allocator, one function at a time: the dev
/// artifact's compile peaks at about 0.7 GB resident serially and 1.0 GB in parallel, and on a loaded host the
/// serial compile is also the faster. Winch is not an option, since it
/// compiles no GC types and the setjmp lowering (fg_write) holds an exnref.
pub fn runtime_config() -> Config {
    let mut config = Config::new();
    config.parallel_compilation(false);
    config.max_wasm_stack(WASM_STACK_BYTES);
    // Validated against max_wasm_stack even though this build runs no async stacks.
    config.async_stack_size(ENGINE_THREAD_STACK_BYTES);
    config.wasm_memory64(true);
    // The linear memory is reserved at its maximum and never moves: a move maps the new size beside the old and
    // copies, so the process would commit twice the heap at the instant the wall admits one.
    config.memory_reservation(ENGINE_HEAP_MAX);
    config.memory_may_move(false);
    config.wasm_exceptions(true);
    // Off, as Chromium relies on site isolation rather than in-process mitigations: an engine process holds one
    // agent cluster's instance (EngineInstance::new asserts it) and nothing more secret than its own pages may
    // read, so a speculative out-of-bounds read reaches only what the page could. Bounds checks still trap;
    // only the speculative clamp on the checked address goes. A process that would hold two clusters' state
    // turns this back on.
    // SAFETY: a setting Cranelift validates and wasmtime records as not changing a module's interface or
    // behaviour (its compatibility check); the precompile compatibility hash, which names the module cache's
    // trees, covers it.
    unsafe {
        config.cranelift_flag_set("enable_heap_access_spectre_mitigation", "false");
    }
    config
}

pub(crate) fn engine() -> Engine {
    #[cfg_attr(not(windows), expect(unused_mut, reason = "Windows alone changes it"))]
    let mut config = runtime_config();
    #[cfg(windows)]
    config.with_custom_code_memory(Some(std::sync::Arc::new(MappedCode)));
    Engine::new(&config).unwrap_or_else(|e| panic!("wasmtime refused its configuration: {e:?}"))
}

/// The compiler of the engine module: `runtime_config` for every machine of this host's platform, never for the CPU it
/// runs on, so one compiled module serves them all: on x86-64 one with SSE3, which every such CPU sold since 2005 has,
/// and on AArch64 one with no extension. The engine process that loads the module checks its CPU against it
/// (Module::deserialize).
pub(crate) fn compiler() -> Engine {
    let mut config = runtime_config();
    config
        .target(env!("APICLIENT_TARGET"))
        .unwrap_or_else(|e| panic!("Cranelift does not compile for this host's platform: {e:?}"));
    #[cfg(target_arch = "x86_64")]
    // SAFETY: it states a CPU feature, which the process that loads the module checks its CPU has.
    unsafe {
        config.cranelift_flag_enable("has_sse3");
    }
    Engine::new(&config).unwrap_or_else(|e| panic!("wasmtime refused its configuration: {e:?}"))
}

/// The module `wasm` compiled by `compiler` and serialized, which only an engine process of this same binary
/// deserializes. module_cache.rs keeps its output.
pub(crate) fn compile_bytes(wasm: &[u8]) -> Vec<u8> {
    compiler().precompile_module(wasm).unwrap_or_else(|e| {
        panic!("the engine module did not compile under this host's runtime configuration: {e:?}")
    })
}

/// The compiled module as the zone gives it to an engine process (apiclient_sandbox::CodeFile).
pub enum Compiled {
    Open(std::fs::File),
    Sent(Vec<u8>),
}

/// The module `compiled` holds. An open one is mapped, so every engine process runs the same pages: privately on Linux, where
/// wasmtime makes only the text executable and maps the linear memory's first content from the file too.
///
/// # Safety
/// `Module::deserialize`'s: the bytes are `compile_bytes`'s, and nothing writes an open file.
unsafe fn load(engine: &Engine, compiled: Compiled) -> wasmtime::Result<Module> {
    match compiled {
        // SAFETY: the caller's.
        Compiled::Sent(bytes) => unsafe { Module::deserialize(engine, bytes) },
        // SAFETY: the caller's.
        #[cfg(not(windows))]
        Compiled::Open(file) => unsafe { Module::deserialize_open_file(engine, file) },
        // wasmtime maps a file on Windows writable and executable at first, so the sandbox maps it.
        #[cfg(windows)]
        Compiled::Open(file) => {
            let code = apiclient_sandbox::map_code(file)?;
            // SAFETY: the caller's, and the mapping stands for the life of the process.
            unsafe { Module::deserialize_raw(engine, code) }
        }
    }
}

/// How the text of a module becomes executable where the sandbox mapped it (`load`).
#[cfg(windows)]
struct MappedCode;

#[cfg(windows)]
impl wasmtime::CustomCodeMemory for MappedCode {
    fn required_alignment(&self) -> usize {
        4096
    }
    fn publish_executable(&self, at: *const u8, len: usize) -> wasmtime::Result<()> {
        Ok(apiclient_sandbox::make_code_executable(at, len)?)
    }
    fn unpublish_executable(&self, at: *const u8, len: usize) -> wasmtime::Result<()> {
        Ok(apiclient_sandbox::make_code_readable(at, len)?)
    }
}

/// The GC heap a store holds from its creation: one of its 64 KiB pages, room for over a thousand of the 40-byte
/// exception objects a `throw` allocates. The engine throws only to leave a refusable write whose allocation the
/// platform refused (quickjs.c's fg_refused), so the throw runs where nothing can grow; the collector frees each
/// caught one when the heap fills, and the heap never needs to grow there.
const GC_HEAP_BYTES: u64 = 64 << 10;

/// The instance's store: `host` as its data and as the limiter of its memory's growth, with its GC heap
/// (GC_HEAP_BYTES) taken now, while the platform still grants it.
fn store(engine: &Engine, host: Host) -> Store<Host> {
    let mut store = Store::new(engine, host);
    store.limiter(|h| h as &mut dyn ResourceLimiter);
    store.gc_heap_grow(GC_HEAP_BYTES).unwrap_or_else(|e| {
        panic!("the platform refused the engine instance's {GC_HEAP_BYTES}-byte GC heap: {e:?}")
    });
    assert!(
        store.gc_heap_capacity() as u64 >= GC_HEAP_BYTES,
        "the GC heap grew to {} bytes, under the {GC_HEAP_BYTES} asked",
        store.gc_heap_capacity()
    );
    store
}

/// Whether this process has made its engine instance. runtime_config's Spectre heap mitigation is off on the
/// condition that a process holds one agent cluster's instance, so a process makes one, once.
static INSTANTIATED: AtomicBool = AtomicBool::new(false);

/// Takes this process's one instance; a second take is fatal.
fn take_the_process_instance() {
    assert!(
        !INSTANTIATED.swap(true, Ordering::SeqCst),
        "this engine process already made its instance; one process holds one agent cluster's instance, \
         the condition on which runtime_config turns the Spectre heap mitigation off"
    );
}

impl EngineInstance {
    /// Makes this process's one engine instance, a second being fatal: deserializes the zone's compiled module,
    /// defines its imports from `imports.rs`, whose stated list both the host's entries and the module's declared
    /// imports must be exactly, with the same types, resolves every export the host calls against its declared type, instantiates it and runs
    /// its constructors. Only a locked-down engine process holds a `Locked`, so no instance runs outside one.
    pub fn new(
        _sandbox: &apiclient_sandbox::Locked,
        compiled: Compiled,
        host: Host,
    ) -> EngineInstance {
        take_the_process_instance();
        let engine = engine();
        // SAFETY: `compiled` is `compile_bytes`'s output in a binary identical to this one, from the zone, the trusted side of
        // the channel, and as a file no process can write it (apiclient_sandbox::CodeFile); wasmtime checks its header against
        // this engine's configuration.
        let module = unsafe { load(&engine, compiled) }.unwrap_or_else(|e| {
            panic!("the zone's compiled engine module did not deserialize: {e:?}")
        });
        let mut store = store(&engine, host);
        let mut linker = Linker::new(&engine);
        imports::define(&mut linker);
        imports::assert_entries(&linker, &mut store);
        let declared: Vec<String> = module
            .imports()
            .map(|import| {
                let (m, n) = (import.module(), import.name());
                let ty = import.ty().func().map(spell).unwrap_or_else(|| {
                    panic!("the engine module imports {m}.{n} as a non-function extern; this host defines function imports only")
                });
                format!("{m}.{n} {ty}")
            })
            .collect();
        imports::assert_declared(&declared);
        let instance: Instance = linker.instantiate(&mut store, &module).unwrap_or_else(|e| {
            panic!("the engine module did not instantiate over imports whose types matched: {e:?}")
        });
        let memory = instance.get_memory(&mut store, "memory").expect(
            "the engine module exports no memory named `memory`, which every emscripten link does",
        );
        let exports = ExportTable::resolve(&instance, &mut store, EXPORTS);
        let mut inst = EngineInstance {
            store,
            memory,
            exports,
        };
        // emscripten's initRuntime: the static constructors, before any export (INVOKE_RUN=0 runs no main).
        inst.call("__wasm_call_ctors", &[], &mut []);
        inst
    }

    /// Records the zone's grant: `bytes` the instance may still commit beside what it holds now, and the
    /// `ceiling` its linear memory may not pass.
    pub fn grant_room(&mut self, bytes: u64, ceiling: u64) {
        let heap = self.memory.data_size(&self.store) as u64;
        let host = self.store.data_mut();
        host.room = Some(RoomGrant { bytes, heap });
        host.ceiling = ceiling;
    }

    /// Calls the export `name` with `args` into `results`. A trap is the engine instance failing: its message
    /// and wasm backtrace are reported and the engine process aborts, which the zone reads as the instance's
    /// end.
    pub fn call(&mut self, name: &str, args: &[Val], results: &mut [Val]) {
        let f = self.exports.get(name);
        if let Err(e) = f.call(&mut self.store, args, results) {
            panic!("the engine instance failed inside `{name}`: {e:?}");
        }
    }

    /// `bytes` and a guard NUL placed in a block of the instance's own malloc; the instance owns the block once
    /// the host hands it over, else the host frees it with `release`. Answers the guest address.
    pub fn place(&mut self, bytes: &[u8]) -> u64 {
        let n = u64::try_from(bytes.len())
            .expect("a host argument's length fits the guest's address space");
        let mut r = [Val::I64(0)];
        self.call("malloc", &[Val::I64(to_guest_i64(n + 1))], &mut r);
        let p = guest_address(&r[0]);
        assert!(
            p != 0,
            "the engine instance's malloc refused a block for a host argument"
        );
        let at = guest_range_mut(
            self.memory.data_mut(&mut self.store),
            p,
            n + 1,
            "the block its malloc answered",
        );
        at[..bytes.len()].copy_from_slice(bytes);
        at[bytes.len()] = 0;
        p
    }

    pub fn release(&mut self, p: u64) {
        self.call("free", &[Val::I64(to_guest_i64(p))], &mut []);
    }

    /// A copy of the NUL-terminated bytes at guest address `p`. A string that does not end inside the instance's
    /// memory is refused: the address is the untrusted instance's answer.
    pub fn string(&self, p: u64) -> Vec<u8> {
        guest_c_string(
            self.memory.data(&self.store),
            p,
            "a string an export answered",
        )
        .to_vec()
    }
}

impl EngineInstance {
    /// A copy of the `n` bytes at guest address `p`, refused where they do not lie inside the instance's
    /// memory: the address and the length are the untrusted instance's answers.
    pub fn bytes_at(&self, p: u64, n: u64) -> Vec<u8> {
        guest_range(
            self.memory.data(&self.store),
            p,
            n,
            "the bytes an export answered",
        )
        .to_vec()
    }
}

pub fn to_guest_i64(v: u64) -> i64 {
    i64::try_from(v).expect("a guest address or length is below 2^63, the Memory64 index range")
}

/// The i64 an export answered, as the address it is. Asserts the answer's type, which the export table checked.
pub fn guest_address(v: &Val) -> u64 {
    match v {
        Val::I64(p) => u64::try_from(*p).expect("the engine instance answered a negative address"),
        other => panic!("an export answered {other:?} where its checked type is i64"),
    }
}

fn range_of(len: usize, p: u64, n: u64, what: &str) -> std::ops::Range<usize> {
    let size = len as u64;
    assert!(
        p <= size && n <= size - p,
        "the engine instance named {what} at [{p}, +{n}), outside its {size}-byte memory"
    );
    // Both fit in usize: they are bounded by `len`.
    (p as usize)..((p + n) as usize)
}

/// The instance's memory at [p, p + n). Out of bounds is refused, since the address is the instance's answer.
pub fn guest_range<'a>(data: &'a [u8], p: u64, n: u64, what: &str) -> &'a [u8] {
    let r = range_of(data.len(), p, n, what);
    &data[r]
}

pub fn guest_range_mut<'a>(data: &'a mut [u8], p: u64, n: u64, what: &str) -> &'a mut [u8] {
    let r = range_of(data.len(), p, n, what);
    &mut data[r]
}

/// The bytes of the NUL-terminated string at `p`, without its NUL.
pub fn guest_c_string<'a>(data: &'a [u8], p: u64, what: &str) -> &'a [u8] {
    let size = data.len() as u64;
    assert!(
        p != 0 && p < size,
        "the engine instance named {what} at {p}, outside its {size}-byte memory"
    );
    let tail = &data[p as usize..];
    let end = tail.iter().position(|&b| b == 0).unwrap_or_else(|| {
        panic!("the engine instance named {what} at {p} that does not end inside its memory")
    });
    &tail[..end]
}

/// `(module (memory 1) (func (export "grow") (param i32) (result i32) local.get 0 memory.grow))`.
const GROW: &[u8] = &[
    0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, 0x01, 0x06, 0x01, 0x60, 0x01, 0x7f, 0x01, 0x7f,
    0x03, 0x02, 0x01, 0x00, 0x05, 0x03, 0x01, 0x00, 0x01, 0x07, 0x08, 0x01, 0x04, b'g', b'r', b'o',
    b'w', 0x00, 0x00, 0x0a, 0x08, 0x01, 0x06, 0x00, 0x20, 0x00, 0x40, 0x00, 0x0b,
];
const PAGE: u64 = 65_536;
/// A disk tier that refuses every write and read, for instances that never reach one.
pub(crate) const NO_STORAGE: Storage = Storage {
    write: |_| 0,
    read: |_, _, _, _| false,
    drop: |_, _| {},
    room: |_| 0,
};

/// The machine's fonts for instances whose environment states no table.
pub(crate) const NO_FONTS: Fonts = Fonts {
    ask: |_| panic!("an instance with no font table asked for the machine's fonts"),
    read: |_| panic!("an instance with no font table read a font of the machine's"),
};

/// Test only: a store limited as an instance's is, over a module whose memory grows when asked, for a stand-in
/// engine process that meets the zone's grant with no engine module at hand.
pub struct GrowingMemory {
    store: Store<Host>,
    grow: wasmtime::TypedFunc<i32, i32>,
}

impl GrowingMemory {
    /// Made before the process seals, since it compiles its module.
    pub fn compile() -> GrowingMemory {
        let engine = engine();
        let module = Module::new(&engine, GROW).expect("the grow module compiles");
        let mut store = store(
            &engine,
            Host::new(|_, _| {}, NO_STORAGE, NO_FONTS, u64::MAX),
        );
        let instance =
            Instance::new(&mut store, &module, &[]).expect("the grow module instantiates");
        let grow = instance
            .get_typed_func::<i32, i32>(&mut store, "grow")
            .expect("the grow module exports grow");
        GrowingMemory { store, grow }
    }

    /// Grows the memory by `pages`, answering its size in bytes before, or None where it is refused.
    fn grow(&mut self, pages: i32) -> Option<u64> {
        let before = self.grow.call(&mut self.store, pages).expect("grow runs");
        u64::try_from(before).ok().map(|n| n * PAGE)
    }

    /// Grows the memory a mebibyte at a time until it is refused, under a grant of `room` bytes, or under none:
    /// the bytes it then holds.
    pub fn grow_to_refusal(&mut self, room: Option<u64>) -> u64 {
        let heap = self.grow(0).expect("a growth of nothing is granted");
        self.store.data_mut().room = room.map(|bytes| RoomGrant { bytes, heap });
        while self.grow(16).is_some() {}
        self.grow(0).expect("a growth of nothing is granted")
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The armed control of EngineInstance::new's one-instance check: the second take is refused.
    #[test]
    #[should_panic(expected = "already made its instance")]
    fn a_second_instance_in_one_process_is_fatal() {
        take_the_process_instance();
        take_the_process_instance();
    }

    /// `(module (tag $t) (func (export "throw_catch") (result i32) (block $h (try_table (catch $t $h)
    /// (throw $t))) i32.const 1))`: one exception object allocated and caught per call.
    const THROW_CATCH: &[u8] = &[
        0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02, 0x60, 0x00, 0x00, 0x60,
        0x00, 0x01, 0x7f, 0x03, 0x02, 0x01, 0x01, 0x0d, 0x03, 0x01, 0x00, 0x00, 0x07, 0x0f, 0x01,
        0x0b, b't', b'h', b'r', b'o', b'w', b'_', b'c', b'a', b't', b'c', b'h', 0x00, 0x00, 0x0a,
        0x12, 0x01, 0x10, 0x00, 0x02, 0x40, 0x1f, 0x40, 0x01, 0x00, 0x00, 0x00, 0x08, 0x00, 0x0b,
        0x0b, 0x41, 0x01, 0x0b,
    ];

    /// A throw where the platform grants nothing more is served by the GC heap the store took at its creation,
    /// many times over, since the collector frees the caught objects; a store that took none fails the first.
    #[test]
    fn a_throw_at_the_floor_needs_no_growth() {
        let engine = engine();
        let module = Module::new(&engine, THROW_CATCH).expect("the throw module compiles");
        let mut store = store(&engine, Host::new(|_, _| {}, NO_STORAGE, NO_FONTS, PAGE));
        let instance =
            Instance::new(&mut store, &module, &[]).expect("the throw module instantiates");
        let f = instance
            .get_typed_func::<(), i32>(&mut store, "throw_catch")
            .expect("the throw module exports throw_catch");
        store.data_mut().ceiling = 0;
        for _ in 0..100_000 {
            assert_eq!(f.call(&mut store, ()).expect("a caught throw returns"), 1);
        }
        assert_eq!(store.gc_heap_capacity() as u64, GC_HEAP_BYTES);

        // The control: a store whose GC heap was never taken meets the same floor and the throw fails.
        let mut bare = Store::new(&engine, Host::new(|_, _| {}, NO_STORAGE, NO_FONTS, 0));
        bare.limiter(|h| h as &mut dyn ResourceLimiter);
        let instance =
            Instance::new(&mut bare, &module, &[]).expect("the throw module instantiates");
        let f = instance
            .get_typed_func::<(), i32>(&mut bare, "throw_catch")
            .expect("the throw module exports throw_catch");
        let e = f
            .call(&mut bare, ())
            .expect_err("a throw with no GC heap to grow fails");
        assert!(format!("{e:?}").contains("GC heap out of memory"), "{e:?}");
    }

    /// An instance's store refuses growth past the zone's ceiling and grants it up to the ceiling.
    #[test]
    fn memory_grows_to_the_ceiling_and_no_further() {
        let engine = engine();
        let module = Module::new(&engine, GROW).expect("the grow module compiles");
        let mut store = store(
            &engine,
            Host::new(|_, _| {}, NO_STORAGE, NO_FONTS, 3 * PAGE),
        );
        let instance =
            Instance::new(&mut store, &module, &[]).expect("the grow module instantiates");
        let grow = instance
            .get_typed_func::<i32, i32>(&mut store, "grow")
            .expect("the grow module exports grow");
        // From one page to three, the ceiling: granted, answering the old size.
        assert_eq!(grow.call(&mut store, 2).expect("grow runs"), 1);
        // One page past the ceiling: refused.
        assert_eq!(grow.call(&mut store, 1).expect("grow runs"), -1);
        // A later grant raises the ceiling, and the same growth is granted.
        store.data_mut().ceiling = 4 * PAGE;
        assert_eq!(grow.call(&mut store, 1).expect("grow runs"), 3);
    }

    /// The zone's grant is a wall: growth to the heap it was made at plus its room, less the process's
    /// headroom, is granted and one page past it refused, and the room the engine reads is what the wall leaves.
    #[test]
    fn memory_grows_to_the_grant_less_the_headroom_and_no_further() {
        let engine = engine();
        let module = Module::new(&engine, GROW).expect("the grow module compiles");
        let mut store = store(
            &engine,
            Host::new(|_, _| {}, NO_STORAGE, NO_FONTS, u64::MAX),
        );
        let instance =
            Instance::new(&mut store, &module, &[]).expect("the grow module instantiates");
        let grow = instance
            .get_typed_func::<i32, i32>(&mut store, "grow")
            .expect("the grow module exports grow");
        store.data_mut().room = Some(RoomGrant {
            bytes: HOST_HEADROOM_BYTES + 2 * PAGE,
            heap: PAGE,
        });
        assert_eq!(store.data().room(PAGE), 2 * PAGE);
        assert_eq!(grow.call(&mut store, 2).expect("grow runs"), 1);
        assert_eq!(store.data().room(3 * PAGE), 0);
        assert_eq!(grow.call(&mut store, 1).expect("grow runs"), -1);
        // A ceiling below the grant is the wall.
        store.data_mut().room = Some(RoomGrant {
            bytes: HOST_HEADROOM_BYTES + 8 * PAGE,
            heap: 3 * PAGE,
        });
        store.data_mut().ceiling = 4 * PAGE;
        assert_eq!(store.data().room(3 * PAGE), PAGE);
        assert_eq!(grow.call(&mut store, 2).expect("grow runs"), -1);
        assert_eq!(grow.call(&mut store, 1).expect("grow runs"), 3);
    }
}
