//! One instance of the shipped engine: the Memory64 WASM build (the production ABI link, qjs.wasm), compiled and
//! instantiated by wasmtime inside this host process. The instance is untrusted page code's sandbox: it reaches
//! nothing but the imports `imports.rs` defines, and every address it hands back is checked against its own
//! linear memory before the host reads through it.

use wasmtime::{
    Config, Engine, Extern, FuncType, Instance, Linker, Memory, Module, OptLevel, Store, Val,
    ValType,
};

use super::abi::{EXPORTS, ExportTable};
use super::imports;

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

pub struct EngineInstance {
    pub(super) store: Store<()>,
    pub(super) memory: Memory,
    pub(super) exports: ExportTable,
}

/// The link's target (engine/build.mjs's WASM_TARGET and WASM_SJLJ): Memory64 and the exception-handling
/// proposal. Cranelift without its optimizer and with its single-pass register allocator: the engine's
/// interpreter loop is one function of about 1.9 MB of wasm code (JS_CallInternal), and the default pipeline's
/// memory on it grows past what a host shares with page instances. Winch is not an option, since it compiles no
/// GC types and the setjmp lowering (fg_write) holds an exnref.
fn runtime_config() -> Config {
    let mut config = Config::new();
    config.wasm_memory64(true);
    config.wasm_exceptions(true);
    config.cranelift_opt_level(OptLevel::None);
    // SAFETY: `regalloc_algorithm` is a Cranelift setting whose every value produces correct code; the flag
    // changes compile time and register quality only.
    unsafe {
        config.cranelift_flag_set("regalloc_algorithm", "single_pass");
    }
    config
}

impl EngineInstance {
    /// Compiles the module at `wasm_path`, defines every import it declares from `imports.rs` (refusing one the
    /// host has no entry for, or one whose type differs), resolves every export the host calls against its
    /// declared type, instantiates it and runs its constructors.
    pub fn new(wasm_path: &str) -> EngineInstance {
        let engine = Engine::new(&runtime_config())
            .unwrap_or_else(|e| panic!("wasmtime refused its configuration: {e:?}"));
        let bytes = std::fs::read(wasm_path)
            .unwrap_or_else(|e| panic!("the engine module {wasm_path} could not be read: {e}"));
        let module = Module::new(&engine, &bytes).unwrap_or_else(|e| {
            panic!("the shipped engine module did not compile under this host's runtime configuration: {e:?}")
        });
        let mut store = Store::new(&engine, ());
        let mut linker = Linker::new(&engine);
        imports::define(&mut linker);
        for import in module.imports() {
            let (m, n) = (import.module(), import.name());
            let want = import
                .ty()
                .func()
                .map(spell)
                .unwrap_or_else(|| panic!("the engine module imports {m}.{n} as a non-function extern; this host defines function imports only"));
            let have = match linker.get_by_import(&mut store, &import) {
                Some(Extern::Func(f)) => spell(&f.ty(&store)),
                Some(_) => panic!("this host defines {m}.{n} as a non-function extern"),
                None => panic!(
                    "the engine module imports {m}.{n} {want}, which this host has no entry for; add it to imports.rs, built or as an unbuilt dfail!"
                ),
            };
            assert!(
                have == want,
                "the engine module imports {m}.{n} as {want} and this host's entry is {have}"
            );
        }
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

    /// Calls the export `name` with `args` into `results`. A trap is the engine instance failing: its message
    /// and wasm backtrace are reported and the host process aborts, since this member hosts one instance and
    /// has nothing left to run.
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
