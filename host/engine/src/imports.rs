//! The imports the shipped engine module declares, defined by the host. Each entry is either built (a native
//! implementation of what emscripten's JS library or an EM_JS site answers in a browser) or unbuilt, whose body
//! is a `dfail!` naming the import and what to build, with a trap as its release arm. `IMPORTS` and
//! `DEV_IMPORTS` state every entry with its wasm type, and the link and the instance both hold the module to its
//! regime's set (`stated`).

use std::collections::BTreeSet;

use apiclient_images::edge::Edge;
use apiclient_images::glyph::{self, Asked};
use wasmtime::{Caller, Error, Extern, Linker, Memory, Result, Store, WasmBacktrace};

use super::instance::{Host, guest_c_string, guest_range, guest_range_mut};
use super::protocol::ENGINE_HEAP_MAX;

const WASM_PAGE: u64 = 65_536;

/// WASI errno values (wasi_snapshot_preview1's `errno` enum).
const WASI_BADF: i32 = 8;
const WASI_INVAL: i32 = 28;
const WASI_SPIPE: i32 = 70;

fn memory(caller: &mut Caller<'_, Host>) -> Memory {
    match caller.get_export("memory") {
        Some(Extern::Memory(m)) => m,
        _ => panic!("an engine import ran in an instance that exports no memory named `memory`"),
    }
}

fn addr(v: i64, what: &str) -> u64 {
    u64::try_from(v).unwrap_or_else(|_| panic!("the engine instance passed a negative {what}"))
}

/// WASI fd_write over the two descriptors an engine with no filesystem writes: 1 and 2, each handed to the
/// process's output (`Host::output`) in order, so the engine's lines and the zone's keep one order. An iovec is
/// {u64 base, u64 len}.
fn fd_write(mut caller: Caller<'_, Host>, fd: i32, iov: i64, iovcnt: i64, nwritten: i64) -> i32 {
    let (iov, iovcnt) = (addr(iov, "iovec address"), addr(iovcnt, "iovec count"));
    let stream = match fd {
        1 | 2 => fd as u8,
        _ => return WASI_BADF,
    };
    let mem = memory(&mut caller);
    let len = iovcnt
        .checked_mul(16)
        .expect("fd_write's iovec count overflows its byte length");
    let output = caller.data().output;
    let data = mem.data(&caller);
    let vecs = guest_range(data, iov, len, "an fd_write iovec");
    let mut written: u64 = 0;
    for v in vecs.chunks_exact(16) {
        let base = u64::from_le_bytes(v[..8].try_into().expect("an iovec half is 8 bytes"));
        let n = u64::from_le_bytes(v[8..].try_into().expect("an iovec half is 8 bytes"));
        output(stream, guest_range(data, base, n, "an fd_write buffer"));
        written += n;
    }
    let at = guest_range_mut(
        mem.data_mut(&mut caller),
        addr(nwritten, "fd_write count address"),
        8,
        "fd_write's count",
    );
    at.copy_from_slice(&written.to_le_bytes());
    0
}

/// The wall clock, nanoseconds since the Unix epoch.
fn wall_ns() -> u64 {
    let since = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_else(|e| panic!("the host's wall clock reads before the Unix epoch: {e}"));
    u64::try_from(since.as_nanos()).expect("the wall clock's nanoseconds fit a u64 until 2554")
}

/// WASI clock_time_get as emscripten's glue answers it (src/lib/libwasi.js): the four WASI clocks are valid,
/// realtime (0) is the wall clock, and the other three, the CPU-time ones included, are the monotonic clock.
/// The engine's pricing label (solver/quantum.c's quantum_measure) states that answer and checks it.
fn clock_time_get(mut caller: Caller<'_, Host>, id: i32, _precision: i64, time: i64) -> i32 {
    let ns = match id {
        0 => wall_ns(),
        1..=3 => apiclient_sandbox::platform::monotonic_ns(),
        _ => return WASI_INVAL,
    };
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
    let ns = wall_ns();
    (ns / 1_000_000_000) as f64 * 1e3 + (ns % 1_000_000_000) as f64 / 1e6
}

/// emscripten's emscripten_resize_heap (src/lib/libcore.js) under this link's MEMORY_GROWTH_GEOMETRIC_STEP=0:
/// the overgrowth term is the old size, so the new size is the request rounded up to the 64 KiB page, refused
/// past getHeapMax; a refused grow answers false and malloc answers NULL (no ABORTING_MALLOC).
fn resize_heap(mut caller: Caller<'_, Host>, want: i64) -> i32 {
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
    mut caller: Caller<'_, Host>,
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
fn random_get(mut caller: Caller<'_, Host>, buf: i64, n: i64) -> i32 {
    let mem = memory(&mut caller);
    let out = guest_range_mut(
        mem.data_mut(&mut caller),
        addr(buf, "random_get buffer"),
        addr(n, "random_get length"),
        "random_get's buffer",
    );
    apiclient_sandbox::platform::fill_random(out);
    0
}

/// The `n` (pointer, length) pairs at `at`, each two little-endian u64 words (spill_js.c's EngineSpillPart and
/// its read's buffer and length arrays read alike, as `stride`-byte entries of one word each when split).
fn words(data: &[u8], at: u64, n: u64, what: &str) -> Vec<u64> {
    let bytes = guest_range(
        data,
        at,
        n.checked_mul(8)
            .expect("a word count's byte length overflows"),
        what,
    );
    bytes
        .chunks_exact(8)
        .map(|w| u64::from_le_bytes(w.try_into().expect("eight bytes")))
        .collect()
}

/// spill_js.c's spill_js_write, the import a JS realm's Module.spillStore.write answers: the parts streamed to the
/// zone as one blob, and the key it names it by written at `key`; -1 where the zone refused.
fn spill_write(mut caller: Caller<'_, Host>, parts: i64, n: i32, key: i64) -> i32 {
    let n = u64::try_from(n).expect("spill_js_write takes a part count of 0 or more");
    let mem = memory(&mut caller);
    let write = caller.data().storage.write;
    let k = {
        let data = mem.data(&caller);
        let w = words(
            data,
            addr(parts, "spill parts"),
            2 * n,
            "spill_js_write's parts",
        );
        let parts: Vec<&[u8]> = w
            .chunks_exact(2)
            .map(|p| guest_range(data, p[0], p[1], "a spill part"))
            .collect();
        write(&parts)
    };
    if k == 0 {
        return -1;
    }
    guest_range_mut(
        mem.data_mut(&mut caller),
        addr(key, "spill key address"),
        8,
        "the spill key",
    )
    .copy_from_slice(&k.to_le_bytes());
    0
}

/// spill_js.c's spill_js_read: `total` bytes at `off` of blob `key` from the zone, streamed into the `n`
/// buffers in order; -1 where the zone refused.
fn spill_read(
    mut caller: Caller<'_, Host>,
    key: i64,
    off: i64,
    bufs: i64,
    lens: i64,
    n: i32,
) -> i32 {
    let n = u64::try_from(n).expect("spill_js_read takes a buffer count of 0 or more");
    let mem = memory(&mut caller);
    let read = caller.data().storage.read;
    let data = mem.data_mut(&mut caller);
    let ptrs = words(
        data,
        addr(bufs, "spill buffers"),
        n,
        "spill_js_read's buffers",
    );
    let sizes = words(
        data,
        addr(lens, "spill lengths"),
        n,
        "spill_js_read's lengths",
    );
    let total = sizes
        .iter()
        .try_fold(0u64, |a, &b| a.checked_add(b))
        .expect("a read's total overflows");
    for (&p, &len) in ptrs.iter().zip(&sizes) {
        guest_range(data, p, len, "a spill read buffer");
    }
    // The buffer being filled and how far into it.
    let (mut at, mut into) = (0usize, 0u64);
    let mut sink = |mut chunk: &[u8]| {
        while !chunk.is_empty() {
            let room = sizes[at] - into;
            if room == 0 {
                (at, into) = (at + 1, 0);
                continue;
            }
            let k = chunk.len().min(room as usize);
            guest_range_mut(data, ptrs[at] + into, k as u64, "a spill read buffer")
                .copy_from_slice(&chunk[..k]);
            into += k as u64;
            chunk = &chunk[k..];
        }
    };
    if !read(
        addr(key, "spill key"),
        addr(off, "spill offset"),
        total,
        &mut sink,
    ) {
        return -1;
    }
    0
}

/// spill_js.c's spill_js_drop_import: the zone forgets blob `key` of `len` bytes.
fn spill_drop(caller: Caller<'_, Host>, key: i64, len: i64) {
    (caller.data().storage.drop)(addr(key, "spill key"), addr(len, "spill length"));
}

/// font_platform.c's font_js_ask: the reply to the `n` bytes of a question at `q`, written at `reply`.
fn font_ask(mut caller: Caller<'_, Host>, q: i64, n: i64, reply: i64) {
    let mem = memory(&mut caller);
    let ask = caller.data().fonts.ask;
    let data = mem.data_mut(&mut caller);
    let answer = ask(guest_range(
        data,
        addr(q, "font question"),
        addr(n, "font question length"),
        "a font question",
    ));
    guest_range_mut(
        data,
        addr(reply, "font reply"),
        answer.len() as u64,
        "a font reply",
    )
    .copy_from_slice(&answer);
}

/// Its font_js_read: the `len` bytes of the file whose key is at `key`, written at `to`.
fn font_read(mut caller: Caller<'_, Host>, key: i64, to: i64, len: i64) {
    const KEY: u64 = 64;
    let mem = memory(&mut caller);
    let read = caller.data().fonts.read;
    let data = mem.data_mut(&mut caller);
    let file = read(guest_range(
        data,
        addr(key, "font key"),
        KEY,
        "a font's key",
    ));
    assert_eq!(
        file.len() as u64,
        addr(len, "font length"),
        "the zone's font file is not of the length its answer named"
    );
    guest_range_mut(
        data,
        addr(to, "font buffer"),
        file.len() as u64,
        "a font's buffer",
    )
    .copy_from_slice(&file);
}

/// image_host.h's image_host_start: a decode of the `n` bytes at `bytes`.
fn image_start(mut caller: Caller<'_, Host>, bytes: i64, n: i64, first_frame: i32) -> i32 {
    let (data, host) = memory(&mut caller).data_and_store_mut(&mut caller);
    let (at, n) = (addr(bytes, "image"), addr(n, "image length"));
    let bytes = guest_range(data, at, n, "an image");
    host.images.start(bytes, first_frame != 0) as i32
}

/// Its image_host_step: `work` more of a decode, drawn into the `len` bytes at `rgba`, and what it came to written at `out`.
fn image_step(mut caller: Caller<'_, Host>, decode: i32, work: i32, rgba: i64, len: i64, out: i64) {
    let (data, host) = memory(&mut caller).data_and_store_mut(&mut caller);
    let (at, len) = (addr(rgba, "picture"), addr(len, "picture length"));
    let rgba = guest_range_mut(data, at, len, "a picture");
    let answer = host.images.step(decode as u32, work as u32, rgba);
    let out = addr(out, "image step");
    let out = guest_range_mut(data, out, size_of_val(&answer) as u64, "an image step");
    for (word, value) in out.as_chunks_mut::<4>().0.iter_mut().zip(answer) {
        *word = value.to_le_bytes();
    }
}

/// Its image_host_profile: the conversion by the `n` bytes of an ICC profile at `icc`.
fn image_profile(mut caller: Caller<'_, Host>, icc: i64, n: i64, samples: i32) -> i32 {
    let (data, host) = memory(&mut caller).data_and_store_mut(&mut caller);
    let (at, n) = (addr(icc, "profile"), addr(n, "profile length"));
    let icc = guest_range(data, at, n, "a profile");
    host.images.profile(icc, samples as u32) as i32
}

/// Its image_host_convert, of the `len` bytes at `rgba`.
fn image_convert(mut caller: Caller<'_, Host>, profile: i32, rgba: i64, len: i64) {
    let (data, host) = memory(&mut caller).data_and_store_mut(&mut caller);
    let (at, len) = (addr(rgba, "picture"), addr(len, "picture length"));
    let rgba = guest_range_mut(data, at, len, "a picture");
    host.images.convert(profile as u32, rgba);
}

/// Its image_host_glyph: the picture the `n` bytes of a font at `font` have of a glyph, stated at `out`.
#[expect(clippy::too_many_arguments, reason = "the engine's signature")]
fn image_glyph(
    mut caller: Caller<'_, Host>,
    id: i32,
    font: i64,
    n: i64,
    index: i32,
    glyph: i32,
    size: f32,
    place: i32,
    out: i64,
) -> i32 {
    let (data, host) = memory(&mut caller).data_and_store_mut(&mut caller);
    let (at, n) = (addr(font, "font"), addr(n, "font length"));
    let asked = Asked::of(index as u32, glyph as u32, size, place as u32);
    let (number, answer) = host
        .images
        .glyph(id as u32, guest_range(data, at, n, "a font"), asked);
    let out = addr(out, "glyph");
    let out = guest_range_mut(data, out, size_of_val(&answer) as u64, "a glyph's picture");
    for (word, value) in out.as_chunks_mut::<4>().0.iter_mut().zip(answer) {
        *word = value.to_le_bytes();
    }
    number as i32
}

/// Its image_host_glyph_draw, into the `len` bytes at `rgba`.
fn image_glyph_draw(mut caller: Caller<'_, Host>, picture: i32, alpha: i32, rgba: i64, len: i64) {
    let (data, host) = memory(&mut caller).data_and_store_mut(&mut caller);
    let (at, len) = (addr(rgba, "picture"), addr(len, "picture length"));
    let rgba = guest_range_mut(data, at, len, "a picture");
    host.images.draw_glyph(picture as u32, alpha as u32, rgba);
}

/// Its image_host_glyph_advance.
fn image_glyph_advance(
    mut caller: Caller<'_, Host>,
    font: i64,
    n: i64,
    index: i32,
    glyph: i32,
    size: f32,
) -> f32 {
    let data = memory(&mut caller).data(&caller);
    let (at, n) = (addr(font, "font"), addr(n, "font length"));
    let asked = Asked::of(index as u32, glyph as u32, size, 0);
    glyph::advance(guest_range(data, at, n, "a font"), asked).unwrap_or(-1.0)
}

/// Its image_host_emoji, of the `n` characters at `text`, their kinds at `kinds`.
fn image_emoji(mut caller: Caller<'_, Host>, text: i64, n: i64, from: i64, kinds: i64) -> i64 {
    let data = memory(&mut caller).data_mut(&mut caller);
    let (at, n, from) = (
        addr(text, "text"),
        addr(n, "text length"),
        addr(from, "place"),
    );
    let bytes = n.checked_mul(4).expect("a text of the engine's memory");
    let text = guest_range(data, at, bytes, "a text").as_chunks::<4>().0;
    let of = Edge::emoji(
        |i| text.get(i).map(|c| u32::from_le_bytes(*c)),
        from as usize,
    );
    let kinds = addr(kinds, "kinds") + from;
    guest_range_mut(data, kinds, of.len() as u64, "a text's kinds").copy_from_slice(&of);
    (from + of.len() as u64) as i64
}

/// Its image_host_end.
fn image_end(mut caller: Caller<'_, Host>, number: i32) {
    caller.data_mut().images.end(number as u32);
}

/// ram_limit.c's rl_platform_room_js, the import a JS realm's Module.platformRoom answers: the bytes the platform
/// would still commit beside everything this instance holds, at most `cap`. The zone grants the room
/// (process.rs) and the heap's growth since the grant has taken its part; a negative answer, a room above
/// what a probe can say, is not needed, since the grant is a number.
fn platform_room(mut caller: Caller<'_, Host>, cap: f64) -> f64 {
    assert!(
        cap >= 0.0 && cap == cap.trunc(),
        "ram_limit.c asked for the platform's room under a cap that is not a byte count: {cap}"
    );
    let heap = memory(&mut caller).data_size(&caller) as u64;
    let room = caller.data().room(heap) as f64;
    room.min(cap)
}

/// WASI environ_sizes_get over the instance's process environment, which is empty: the engine takes every
/// environment value it reads (the locale, the time zone, navigator's fields) from its pins and the ABI, so no
/// variable of the host's own process reaches it. emscripten's libc asks it once to build `environ`; a count and
/// a size are size_t, 8 bytes under Memory64. environ_get then has nothing to write.
fn environ_sizes_get(mut caller: Caller<'_, Host>, count_at: i64, size_at: i64) -> i32 {
    let mem = memory(&mut caller);
    for (at, what) in [
        (count_at, "environ_sizes_get's count"),
        (size_at, "environ_sizes_get's size"),
    ] {
        guest_range_mut(mem.data_mut(&mut caller), addr(at, what), 8, what)
            .copy_from_slice(&0u64.to_le_bytes());
    }
    0
}

/// emscripten's emscripten_return_address (src/lib/libstack_trace.js), which `__builtin_return_address(level)`
/// lowers to: the call site in the frame `level + 1` below the importing function, as a code offset into the
/// module, which is what the glue's convertFrameToPC answers from a stack trace. 0 where no such frame is on the
/// stack, as convertFrameToPC answers a frame it cannot read.
fn return_address(caller: Caller<'_, Host>, level: i32) -> i64 {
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

/// An import the host has not built, or one whose answer is an engine component's, so the engine must not ask
/// it: a `dfail!` naming it and what replaces it, and a trap as its release arm, since the engine cannot
/// continue without the answer.
fn unbuilt<T>(msg: &'static str) -> Result<T> {
    apiclient_check::dfail!(msg);
    Err(trap(msg))
}

const HOST_TURN_WAIT: &str = "qjs_host_turn_wait is unbuilt: build the host's in-step turn (the native host's own \
                              event loop turn) and state it through qjs_host_turn_stated";
const LOCALTIME: &str = "_localtime_js was asked: a C caller read the operating system's local time, which the \
                         engine answers from INTL_SYSTEM_TIME_ZONE and never from the host (ICU's default zone is \
                         adopted in intl_host_init before any service opens)";
/// `exit` from inside the engine, which only the host may end. Its one caller is libjpeg-turbo's default
/// error_exit (jerror.c), which jpeg_std_error installs and jpeg_image_decoder.c replaces before any libjpeg call
/// can raise an error; the import exists because jpeg_std_error takes the default's address.
const EXIT: &str = "exit was called inside the engine: libjpeg-turbo's default error_exit ran, so a decompressor \
                    raised an error before jpeg_image_decoder.c installed its own handler; install it first";
/// The C library's tzset, which gmtime_r, localtime_r, mktime and timegm call first and ICU's host zone detection
/// calls, answers a zone of its own; the engine's one system time zone is Date's, which ICU adopts before any
/// service opens.
const TZSET: &str = "_tzset_js was asked: a C caller reached the C library's tzset (its calendar functions call it \
                     first), whose zone is not the engine's; break a time down through quickjs.h's \
                     JS_LocalTimeFields, which reads INTL_SYSTEM_TIME_ZONE as Date does";

fn define_or_die(r: Result<&mut Linker<Host>>, m: &str, n: &str) {
    if let Err(e) = r {
        panic!("the linker refused the host's entry {m}.{n}: {e:?}");
    }
}

/// The production ABI link's imports in both regimes, each `<module>.<name> <type>` in `instance::spell`'s
/// spelling, and each defined by `define`. engine/abi_imports.mjs refuses a link whose import section is not
/// exactly its regime's set (`stated`), and `assert_entries` and `assert_declared` hold `define` and the module
/// to this host's at every instantiation.
pub const IMPORTS: &[&str] = &[
    "env.__assert_fail (i64,i64,i32,i64)",
    "env.emscripten_get_heap_max i64()",
    "env.rl_platform_room_stated i32()",
    "env.rl_platform_room_js f64(f64)",
    "env.spill_js_stated i32()",
    "env.spill_js_suspends i32()",
    "env.__asyncjs__spill_js_write i32(i64,i32,i64)",
    "env.__asyncjs__spill_js_read i32(i64,i64,i64,i64,i32)",
    "env.spill_js_drop_import (i64,i64)",
    "env.font_js_ask (i64,i64,i64)",
    "env.font_js_read (i64,i64,i64)",
    "env.image_host_start i32(i64,i64,i32)",
    "env.image_host_step (i32,i32,i64,i64,i64)",
    "env.image_host_profile i32(i64,i64,i32)",
    "env.image_host_convert (i32,i64,i64)",
    "env.image_host_end (i32)",
    "env.image_host_glyph i32(i32,i64,i64,i32,i32,f32,i32,i64)",
    "env.image_host_glyph_draw (i32,i32,i64,i64)",
    "env.image_host_glyph_advance f32(i64,i64,i32,i32,f32)",
    "env.image_host_emoji i64(i64,i64,i64,i64)",
    "env.__asyncjs__qjs_host_turn_wait ()",
    "env._abort_js ()",
    "wasi_snapshot_preview1.clock_time_get i32(i32,i64,i64)",
    "wasi_snapshot_preview1.fd_close i32(i32)",
    "env.emscripten_date_now f64()",
    "wasi_snapshot_preview1.fd_write i32(i32,i64,i64,i64)",
    "wasi_snapshot_preview1.random_get i32(i64,i64)",
    "wasi_snapshot_preview1.fd_seek i32(i32,i64,i32,i64)",
    "env.exit (i32)",
    "env._tzset_js (i64,i64,i64,i64)",
    "env._localtime_js i32(i64,i64)",
    "wasi_snapshot_preview1.environ_sizes_get i32(i64,i64)",
    "wasi_snapshot_preview1.environ_get i32(i64,i64)",
    "env.emscripten_resize_heap i32(i64)",
];

/// The imports only the dev regime's module declares (check.h's APICLIENT_DEV=1, which is this host's
/// `debug_assertions`): each is called only from a DCHECK or a DFAIL, which the release regime compiles out, so
/// the release module does not import it and the release host neither defines nor accepts it.
pub const DEV_IMPORTS: &[&str] = &[
    // main.c's qjs_set_host_turn: the DCHECK that a host stating a turn supplied the wait.
    "env.qjs_host_turn_stated i32()",
    // quickjs.c's JS_CallInternal: the return addresses its below-a-live-frame DCHECK message names.
    "env.emscripten_return_address i64(i32)",
];

/// The regime of the module this host instantiates: the build pairs a host with the module of its own regime.
const DEV_REGIME: bool = cfg!(debug_assertions);

/// This regime's imports: IMPORTS, and DEV_IMPORTS in the dev regime.
fn stated() -> BTreeSet<String> {
    let dev: &[&str] = if DEV_REGIME { DEV_IMPORTS } else { &[] };
    let set: BTreeSet<String> = IMPORTS.iter().chain(dev).map(|s| (*s).to_owned()).collect();
    assert_eq!(
        set.len(),
        IMPORTS.len() + dev.len(),
        "imports.rs states an import twice, within or across IMPORTS and DEV_IMPORTS"
    );
    set
}

/// Panics naming every difference between `have`, a set of `<module>.<name> <type>` lines, and this regime's
/// imports.
fn assert_stated(have: &BTreeSet<String>, whose: &str) {
    let stated = stated();
    let regime = if DEV_REGIME { "dev" } else { "release" };
    let extra: Vec<&String> = have.difference(&stated).collect();
    let missing: Vec<&String> = stated.difference(have).collect();
    assert!(
        extra.is_empty() && missing.is_empty(),
        "{whose} differ from imports.rs's {regime} regime: {extra:?} are not stated there, and {missing:?} are \
         stated and absent; state an import beside its entry in `define`, built or as an unbuilt dfail!, in \
         DEV_IMPORTS where only a DCHECK or DFAIL calls it, and run a host with the module of its own regime"
    );
}

/// Asserts that `define`'s entries in `linker` are exactly this regime's imports, each of its stated type.
pub(crate) fn assert_entries(linker: &Linker<Host>, store: &mut Store<Host>) {
    let mut have = BTreeSet::new();
    let entries: Vec<(&str, &str, Extern)> = linker.iter(&mut *store).collect();
    for (m, n, e) in entries {
        let Extern::Func(f) = e else {
            panic!("this host defines {m}.{n} as a non-function extern");
        };
        let line = format!("{m}.{n} {}", super::instance::spell(&f.ty(&*store)));
        assert!(have.insert(line), "this host defines {m}.{n} twice");
    }
    assert_stated(&have, "this host's entries");
}

/// Asserts that the module's declared imports, `<module>.<name> <type>` lines in declaration order, are exactly
/// this regime's imports, each declared once.
pub(crate) fn assert_declared(declared: &[String]) {
    let have: BTreeSet<String> = declared.iter().cloned().collect();
    assert_eq!(
        have.len(),
        declared.len(),
        "the engine module declares an import twice"
    );
    assert_stated(&have, "the engine module's imports");
}

/// Defines every entry this regime's imports state.
pub fn define(l: &mut Linker<Host>) {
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
    // dev-only qjs_host_turn_stated): whether the host states the service. This host states the platform's room
    // and the disk tier, and not the host's turn yet.
    define_or_die(
        l.func_wrap(ENV, "rl_platform_room_stated", || 1i32),
        ENV,
        "rl_platform_room_stated",
    );
    define_or_die(
        l.func_wrap(ENV, "rl_platform_room_js", platform_room),
        ENV,
        "rl_platform_room_js",
    );
    define_or_die(
        l.func_wrap(ENV, "spill_js_stated", || 1i32),
        ENV,
        "spill_js_stated",
    );
    // spill_js.c's spill_js_suspends: this host answers a disk tier write and read in place (spill_write and
    // spill_read block on the zone's answer), so no entry needs a promising export beneath it.
    define_or_die(
        l.func_wrap(ENV, "spill_js_suspends", || 0i32),
        ENV,
        "spill_js_suspends",
    );
    define_or_die(
        l.func_wrap(ENV, "__asyncjs__spill_js_write", spill_write),
        ENV,
        "__asyncjs__spill_js_write",
    );
    define_or_die(
        l.func_wrap(ENV, "__asyncjs__spill_js_read", spill_read),
        ENV,
        "__asyncjs__spill_js_read",
    );
    define_or_die(
        l.func_wrap(ENV, "spill_js_drop_import", spill_drop),
        ENV,
        "spill_js_drop_import",
    );
    define_or_die(
        l.func_wrap(ENV, "font_js_ask", font_ask),
        ENV,
        "font_js_ask",
    );
    define_or_die(
        l.func_wrap(ENV, "font_js_read", font_read),
        ENV,
        "font_js_read",
    );
    define_or_die(
        l.func_wrap(ENV, "image_host_start", image_start),
        ENV,
        "image_host_start",
    );
    define_or_die(
        l.func_wrap(ENV, "image_host_step", image_step),
        ENV,
        "image_host_step",
    );
    define_or_die(
        l.func_wrap(ENV, "image_host_profile", image_profile),
        ENV,
        "image_host_profile",
    );
    define_or_die(
        l.func_wrap(ENV, "image_host_convert", image_convert),
        ENV,
        "image_host_convert",
    );
    define_or_die(
        l.func_wrap(ENV, "image_host_end", image_end),
        ENV,
        "image_host_end",
    );
    define_or_die(
        l.func_wrap(ENV, "image_host_glyph", image_glyph),
        ENV,
        "image_host_glyph",
    );
    define_or_die(
        l.func_wrap(ENV, "image_host_glyph_draw", image_glyph_draw),
        ENV,
        "image_host_glyph_draw",
    );
    define_or_die(
        l.func_wrap(ENV, "image_host_glyph_advance", image_glyph_advance),
        ENV,
        "image_host_glyph_advance",
    );
    define_or_die(
        l.func_wrap(ENV, "image_host_emoji", image_emoji),
        ENV,
        "image_host_emoji",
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
        l.func_wrap(ENV, "exit", |_: i32| unbuilt::<()>(EXIT)),
        ENV,
        "exit",
    );
    define_or_die(
        l.func_wrap(ENV, "_tzset_js", |_: i64, _: i64, _: i64, _: i64| {
            unbuilt::<()>(TZSET)
        }),
        ENV,
        "_tzset_js",
    );
    define_or_die(
        l.func_wrap(ENV, "_localtime_js", |_: i64, _: i64| {
            unbuilt::<i32>(LOCALTIME)
        }),
        ENV,
        "_localtime_js",
    );
    define_or_die(
        l.func_wrap(WASI, "environ_sizes_get", environ_sizes_get),
        WASI,
        "environ_sizes_get",
    );
    define_or_die(
        l.func_wrap(WASI, "environ_get", |_: i64, _: i64| 0i32),
        WASI,
        "environ_get",
    );
    define_or_die(
        l.func_wrap(ENV, "emscripten_resize_heap", resize_heap),
        ENV,
        "emscripten_resize_heap",
    );
    if DEV_REGIME {
        define_or_die(
            l.func_wrap(ENV, "qjs_host_turn_stated", || 0i32),
            ENV,
            "qjs_host_turn_stated",
        );
        define_or_die(
            l.func_wrap(ENV, "emscripten_return_address", return_address),
            ENV,
            "emscripten_return_address",
        );
    }
}

#[cfg(test)]
mod tests {
    use wasmtime::{Engine, Linker, Store};

    use super::super::instance::Host;
    use super::super::instance::{NO_FONTS, NO_STORAGE};

    /// `define`'s entries are this regime's imports, with the types it states, which the link check reads as the
    /// host's.
    #[test]
    fn entries_are_the_stated_imports() {
        let engine = Engine::default();
        let mut store = Store::new(&engine, Host::new(|_, _| {}, NO_STORAGE, NO_FONTS, 0));
        let mut linker = Linker::new(&engine);
        super::define(&mut linker);
        super::assert_entries(&linker, &mut store);
    }
}
