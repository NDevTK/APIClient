//! The imports the shipped engine module declares, defined by the host. Each entry is either built (a native
//! implementation of what emscripten's JS library or an EM_JS site answers in a browser) or unbuilt, whose body
//! is a `dfail!` naming the import and what to build, with a trap as its release arm. Each entry's wasm type is
//! the closure's own, so `instance.rs` compares the module's declared type against what wasmtime derived.

use std::io::Write;

use wasmtime::{Caller, Error, Extern, Linker, Memory, Result, WasmBacktrace};

use super::instance::{guest_c_string, guest_range, guest_range_mut};

/// engine/build.mjs's WASM_ADDRESS_BYTES, the link's -sMAXIMUM_MEMORY: emscripten's getHeapMax under MEMORY64.
const ENGINE_HEAP_MAX: u64 = 262_144 * 65_536;
const WASM_PAGE: u64 = 65_536;

/// WASI errno values (wasi_snapshot_preview1's `errno` enum).
const WASI_BADF: i32 = 8;
const WASI_INVAL: i32 = 28;
const WASI_SPIPE: i32 = 70;

fn memory(caller: &mut Caller<'_, ()>) -> Memory {
    match caller.get_export("memory") {
        Some(Extern::Memory(m)) => m,
        _ => panic!("an engine import ran in an instance that exports no memory named `memory`"),
    }
}

fn addr(v: i64, what: &str) -> u64 {
    u64::try_from(v).unwrap_or_else(|_| panic!("the engine instance passed a negative {what}"))
}

/// WASI fd_write over the two descriptors an engine with no filesystem writes: 1 and 2, through this process's
/// stdio streams so the engine's lines and the host's own keep one order. An iovec is {u64 base, u64 len}.
fn fd_write(mut caller: Caller<'_, ()>, fd: i32, iov: i64, iovcnt: i64, nwritten: i64) -> i32 {
    let (iov, iovcnt) = (addr(iov, "iovec address"), addr(iovcnt, "iovec count"));
    let mem = memory(&mut caller);
    let mut out: Box<dyn Write> = match fd {
        1 => Box::new(std::io::stdout().lock()),
        2 => Box::new(std::io::stderr().lock()),
        _ => return WASI_BADF,
    };
    let len = iovcnt
        .checked_mul(16)
        .expect("fd_write's iovec count overflows its byte length");
    let data = mem.data(&caller);
    let vecs = guest_range(data, iov, len, "an fd_write iovec");
    let mut written: u64 = 0;
    for v in vecs.chunks_exact(16) {
        let base = u64::from_le_bytes(v[..8].try_into().expect("an iovec half is 8 bytes"));
        let n = u64::from_le_bytes(v[8..].try_into().expect("an iovec half is 8 bytes"));
        let bytes = guest_range(data, base, n, "an fd_write buffer");
        out.write_all(bytes)
            .unwrap_or_else(|e| panic!("the host could not write the engine's output: {e}"));
        written += n;
    }
    out.flush()
        .unwrap_or_else(|e| panic!("the host could not flush the engine's output: {e}"));
    drop(out);
    let at = guest_range_mut(
        mem.data_mut(&mut caller),
        addr(nwritten, "fd_write count address"),
        8,
        "fd_write's count",
    );
    at.copy_from_slice(&written.to_le_bytes());
    0
}

fn clock(id: libc::clockid_t) -> libc::timespec {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `ts` is a valid, writable timespec for the call's duration.
    let rc = unsafe { libc::clock_gettime(id, &mut ts) };
    assert!(
        rc == 0,
        "the host's clock failed: {}",
        std::io::Error::last_os_error()
    );
    ts
}

/// WASI clock_time_get as emscripten's glue answers it (src/lib/libwasi.js): the four WASI clocks are valid,
/// realtime (0) is the wall clock, and the other three, the CPU-time ones included, are the monotonic clock.
/// The engine's pricing label (solver/quantum.c's quantum_measure) states that answer and checks it.
fn clock_time_get(mut caller: Caller<'_, ()>, id: i32, _precision: i64, time: i64) -> i32 {
    let which = match id {
        0 => libc::CLOCK_REALTIME,
        1..=3 => libc::CLOCK_MONOTONIC,
        _ => return WASI_INVAL,
    };
    let ts = clock(which);
    let ns = (ts.tv_sec as u64) * 1_000_000_000 + ts.tv_nsec as u64;
    let mem = memory(&mut caller);
    guest_range_mut(
        mem.data_mut(&mut caller),
        addr(time, "clock_time_get time address"),
        8,
        "clock_time_get's time",
    )
    .copy_from_slice(&ns.to_le_bytes());
    0
}

/// emscripten's emscripten_date_now: Date.now(), wall milliseconds since the epoch.
fn date_now() -> f64 {
    let ts = clock(libc::CLOCK_REALTIME);
    ts.tv_sec as f64 * 1e3 + ts.tv_nsec as f64 / 1e6
}

/// emscripten's emscripten_resize_heap (src/lib/libcore.js) under this link's MEMORY_GROWTH_GEOMETRIC_STEP=0:
/// the overgrowth term is the old size, so the new size is the request rounded up to the 64 KiB page, refused
/// past getHeapMax; a refused grow answers false and malloc answers NULL (no ABORTING_MALLOC).
fn resize_heap(mut caller: Caller<'_, ()>, want: i64) -> i32 {
    let want = addr(want, "heap size");
    let mem = memory(&mut caller);
    let old = mem.data_size(&caller) as u64;
    debug_assert!(
        want > old,
        "emscripten_resize_heap was asked for {want} bytes over a {old}-byte heap; sbrk asks only to grow"
    );
    if want > ENGINE_HEAP_MAX {
        return 0;
    }
    let size = want.div_ceil(WASM_PAGE) * WASM_PAGE;
    // A grow the runtime refuses is the glue's refused grow: emscripten answers false and malloc NULL.
    match mem.grow(&mut caller, (size - old).div_ceil(WASM_PAGE)) {
        Ok(_) => 1,
        Err(_) => 0,
    }
}

fn trap(msg: &str) -> Error {
    Error::msg(msg.to_owned())
}

/// emscripten's _abort_js: the engine aborted (a CHECK or a dev DCHECK, whose record it wrote first). The trap
/// carries the glue's own message.
fn abort_js() -> Result<()> {
    Err(trap("native code called abort()"))
}

/// emscripten's __assert_fail (src/lib/libcore.js): a C assert in the engine failed. The glue aborts with
/// `Assertion failed: <cond>, at: <file>,<line>,<func>`; this host writes that line to stderr and traps.
fn assert_fail(
    mut caller: Caller<'_, ()>,
    cond: i64,
    file: i64,
    line: i32,
    func: i64,
) -> Result<()> {
    let mem = memory(&mut caller);
    let data = mem.data(&caller);
    let text = |p: i64, absent: &str| -> String {
        match addr(p, "assert string address") {
            0 => absent.to_owned(),
            p => String::from_utf8_lossy(guest_c_string(data, p, "an __assert_fail string"))
                .into_owned(),
        }
    };
    let line_text = format!(
        "Assertion failed: {}, at: {},{},{}\n",
        text(cond, ""),
        text(file, "unknown filename"),
        line,
        text(func, "unknown function")
    );
    apiclient_check::emit(&line_text);
    Err(trap("Assertion failed"))
}

/// WASI random_get: the OS's randomness (the glue's crypto.getRandomValues).
fn random_get(mut caller: Caller<'_, ()>, buf: i64, n: i64) -> i32 {
    let mem = memory(&mut caller);
    let out = guest_range_mut(
        mem.data_mut(&mut caller),
        addr(buf, "random_get buffer"),
        addr(n, "random_get length"),
        "random_get's buffer",
    );
    let mut got = 0;
    while got < out.len() {
        let rest = &mut out[got..];
        // SAFETY: `rest` is a valid, writable region of `rest.len()` bytes for the call's duration.
        let k = unsafe { libc::getrandom(rest.as_mut_ptr().cast(), rest.len(), 0) };
        if k > 0 {
            got += k as usize;
            continue;
        }
        let err = std::io::Error::last_os_error();
        assert!(
            err.kind() == std::io::ErrorKind::Interrupted,
            "the OS refused randomness: {err}"
        );
    }
    0
}

/// emscripten's _gmtime_js: a time_t's UTC broken-down time into a struct tm's first eight int fields, answering
/// 1 where JS's Date cannot hold the instant (|ms| > 8.64e15, ECMA-262 §21.4.1.1 Time Values and Time Range).
fn gmtime_js(mut caller: Caller<'_, ()>, t: i64, tm_at: i64) -> i32 {
    if !(-8_640_000_000_000..=8_640_000_000_000).contains(&t) {
        return 1;
    }
    // SAFETY: an all-zero `tm` is a valid value of the C struct (integers and a null zone pointer).
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    let tt: libc::time_t = t;
    // SAFETY: both pointers name valid locals for the call's duration; gmtime_r writes only `tm`.
    let r = unsafe { libc::gmtime_r(&tt, &mut tm) };
    assert!(
        !r.is_null(),
        "gmtime_r refused an instant inside JS's time range"
    );
    let fields = [
        tm.tm_sec, tm.tm_min, tm.tm_hour, tm.tm_mday, tm.tm_mon, tm.tm_year, tm.tm_wday, tm.tm_yday,
    ];
    let mem = memory(&mut caller);
    let at = guest_range_mut(
        mem.data_mut(&mut caller),
        addr(tm_at, "_gmtime_js tm address"),
        32,
        "_gmtime_js's tm",
    );
    for (slot, v) in at.chunks_exact_mut(4).zip(fields) {
        slot.copy_from_slice(&v.to_le_bytes());
    }
    0
}

/// emscripten's emscripten_return_address (src/lib/libstack_trace.js), which `__builtin_return_address(level)`
/// lowers to: the call site in the frame `level + 1` below the importing function, as a code offset into the
/// module, which is what the glue's convertFrameToPC answers from a stack trace. 0 where no such frame is on the
/// stack, as convertFrameToPC answers a frame it cannot read.
fn return_address(caller: Caller<'_, ()>, level: i32) -> i64 {
    let level = usize::try_from(level)
        .expect("__builtin_return_address takes a constant level of 0 or more");
    let trace = WasmBacktrace::capture(&caller);
    trace
        .frames()
        .get(level + 1)
        .and_then(|f| f.module_offset())
        .map_or(0, |off| {
            i64::try_from(off).expect("a module code offset is below 2^63")
        })
}

/// An import the host has not built: a `dfail!` naming it and what replaces it, and a trap as its release arm,
/// since the engine cannot continue without the answer.
fn unbuilt<T>(msg: &'static str) -> Result<T> {
    apiclient_check::dfail!(msg);
    Err(trap(msg))
}

const HOST_TURN_WAIT: &str = "qjs_host_turn_wait is unbuilt: build the host's in-step turn (the native host's own \
                              event loop turn) and state it through qjs_host_turn_stated";
const PLATFORM_ROOM: &str = "rl_platform_room_js is unbuilt: build the host's answer of the OS commit room the \
                             native ram_limit reads, and state it through rl_platform_room_stated";
const SPILL: &str =
    "the spill tier's imports are unbuilt: build the host's disk store for the spill tier";
const INTL: &str = "intl_host_v8_relay and intl_host_v8_take are unbuilt: build the host's ICU relay giving \
                    intl_host_icu.c's answers";
const TZSET: &str = "_tzset_js is unbuilt: build the host's local time zone answer (offsets and names) the glue \
                     reads from Date in Chrome";

fn define_or_die(r: Result<&mut Linker<()>>, m: &str, n: &str) {
    if let Err(e) = r {
        panic!("the linker refused the host's entry {m}.{n}: {e:?}");
    }
}

/// Exactly the imports of the production ABI link, read from its import section.
pub fn define(l: &mut Linker<()>) {
    const ENV: &str = "env";
    const WASI: &str = "wasi_snapshot_preview1";
    define_or_die(
        l.func_wrap(ENV, "__assert_fail", assert_fail),
        ENV,
        "__assert_fail",
    );
    define_or_die(
        l.func_wrap(ENV, "emscripten_get_heap_max", || ENGINE_HEAP_MAX as i64),
        ENV,
        "emscripten_get_heap_max",
    );
    // The host-service probes (ram_limit.c's rl_platform_room_stated, spill_js.c's spill_js_stated, main.c's
    // qjs_host_turn_stated): whether the host states the service. This host states none yet, so the engine
    // takes its no-service arm.
    define_or_die(
        l.func_wrap(ENV, "rl_platform_room_stated", || 0i32),
        ENV,
        "rl_platform_room_stated",
    );
    define_or_die(
        l.func_wrap(ENV, "rl_platform_room_js", |_: f64| {
            unbuilt::<f64>(PLATFORM_ROOM)
        }),
        ENV,
        "rl_platform_room_js",
    );
    define_or_die(
        l.func_wrap(ENV, "spill_js_stated", || 0i32),
        ENV,
        "spill_js_stated",
    );
    define_or_die(
        l.func_wrap(
            ENV,
            "__asyncjs__spill_js_write",
            |_: i64, _: i32, _: i64| unbuilt::<i32>(SPILL),
        ),
        ENV,
        "__asyncjs__spill_js_write",
    );
    define_or_die(
        l.func_wrap(
            ENV,
            "__asyncjs__spill_js_read",
            |_: i64, _: i64, _: i64, _: i64, _: i32| unbuilt::<i32>(SPILL),
        ),
        ENV,
        "__asyncjs__spill_js_read",
    );
    define_or_die(
        l.func_wrap(ENV, "spill_js_drop_import", |_: i64, _: i64| {
            unbuilt::<()>(SPILL)
        }),
        ENV,
        "spill_js_drop_import",
    );
    define_or_die(
        l.func_wrap(ENV, "intl_host_v8_relay", |_: i64, _: i64| {
            unbuilt::<i32>(INTL)
        }),
        ENV,
        "intl_host_v8_relay",
    );
    define_or_die(
        l.func_wrap(ENV, "intl_host_v8_take", |_: i64, _: i32| {
            unbuilt::<()>(INTL)
        }),
        ENV,
        "intl_host_v8_take",
    );
    define_or_die(
        l.func_wrap(ENV, "qjs_host_turn_stated", || 0i32),
        ENV,
        "qjs_host_turn_stated",
    );
    define_or_die(
        l.func_wrap(ENV, "__asyncjs__qjs_host_turn_wait", || {
            unbuilt::<()>(HOST_TURN_WAIT)
        }),
        ENV,
        "__asyncjs__qjs_host_turn_wait",
    );
    define_or_die(l.func_wrap(ENV, "_abort_js", abort_js), ENV, "_abort_js");
    define_or_die(
        l.func_wrap(WASI, "clock_time_get", clock_time_get),
        WASI,
        "clock_time_get",
    );
    // fd_seek and fd_close with no filesystem linked (SYSCALLS_REQUIRE_FILESYSTEM off): the glue answers ESPIPE
    // to a seek and aborts a close, and so does this host.
    define_or_die(
        l.func_wrap(WASI, "fd_close", |_: i32| -> Result<i32> {
            Err(trap("fd_close called without SYSCALLS_REQUIRE_FILESYSTEM"))
        }),
        WASI,
        "fd_close",
    );
    define_or_die(
        l.func_wrap(ENV, "emscripten_date_now", date_now),
        ENV,
        "emscripten_date_now",
    );
    define_or_die(l.func_wrap(WASI, "fd_write", fd_write), WASI, "fd_write");
    define_or_die(
        l.func_wrap(WASI, "random_get", random_get),
        WASI,
        "random_get",
    );
    define_or_die(
        l.func_wrap(WASI, "fd_seek", |_: i32, _: i64, _: i32, _: i64| WASI_SPIPE),
        WASI,
        "fd_seek",
    );
    define_or_die(
        l.func_wrap(ENV, "_tzset_js", |_: i64, _: i64, _: i64, _: i64| {
            unbuilt::<()>(TZSET)
        }),
        ENV,
        "_tzset_js",
    );
    define_or_die(
        l.func_wrap(ENV, "emscripten_return_address", return_address),
        ENV,
        "emscripten_return_address",
    );
    define_or_die(l.func_wrap(ENV, "_gmtime_js", gmtime_js), ENV, "_gmtime_js");
    define_or_die(
        l.func_wrap(ENV, "emscripten_resize_heap", resize_heap),
        ENV,
        "emscripten_resize_heap",
    );
}
