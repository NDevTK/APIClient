#include "engine_imports.h"

#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/random.h>
#include <time.h>

#include "check.h"
#include "engine_instance.h"

/* engine/build.mjs's WASM_ADDRESS_BYTES, the link's -sMAXIMUM_MEMORY: emscripten's getHeapMax under MEMORY64. */
#define ENGINE_HEAP_MAX ((uint64_t)262144 * 65536)
#define WASM_PAGE ((uint64_t)65536)

static wasmtime_memory_t g_memory;
static int g_memory_bound;

void engine_imports_bind_memory(const wasmtime_memory_t *memory)
{
    CHECK(!g_memory_bound, "the engine instance's memory was bound twice in a host that runs one instance");
    g_memory = *memory;
    g_memory_bound = 1;
}

static const char *kind_name(wasm_valkind_t k)
{
    switch (k) {
    case WASM_I32: return "i32";
    case WASM_I64: return "i64";
    case WASM_F32: return "f32";
    case WASM_F64: return "f64";
    default: return "ref";
    }
}

static size_t spell_list(const wasm_valtype_vec_t *v, char *out, size_t cap)
{
    size_t n = 0;

    for (size_t i = 0; i < v->size; i++) {
        int w = snprintf(out + n, cap - n, "%s%s", i ? "," : "", kind_name(wasm_valtype_kind(v->data[i])));
        CHECK(w > 0 && (size_t)w < cap - n, "a function type's spelling does not fit its buffer");
        n += (size_t)w;
    }
    return n;
}

void engine_sig_spell(const wasm_functype_t *ty, char *out, size_t cap)
{
    size_t n = spell_list(wasm_functype_results(ty), out, cap);

    CHECK(n + 2 < cap, "a function type's spelling does not fit its buffer");
    out[n++] = '(';
    n += spell_list(wasm_functype_params(ty), out + n, cap - n);
    CHECK(n + 1 < cap, "a function type's spelling does not fit its buffer");
    out[n++] = ')';
    out[n] = 0;
}

static wasmtime_context_t *cx_of(wasmtime_caller_t *caller)
{
    CHECK(g_memory_bound, "an engine import ran before the instance's memory was bound");
    return wasmtime_caller_context(caller);
}

static wasm_trap_t *trap(const char *msg)
{
    return wasmtime_trap_new(msg, strlen(msg));
}

/* WASI fd_write over the two descriptors an engine with no filesystem writes: 1 and 2, through this process's
   stdio streams so the engine's lines and the host's own keep one order. iovec is {u64 base, u64 len}. */
static wasm_trap_t *fd_write(void *env, wasmtime_caller_t *caller, const wasmtime_val_t *a, size_t na,
                             wasmtime_val_t *r, size_t nr)
{
    wasmtime_context_t *cx = cx_of(caller);
    int32_t fd = a[0].of.i32;
    uint64_t iov = (uint64_t)a[1].of.i64, iovcnt = (uint64_t)a[2].of.i64, written = 0;
    FILE *f = fd == 1 ? stdout : fd == 2 ? stderr : NULL;

    (void)env; (void)na; (void)nr;
    if (f == NULL) { r[0].kind = WASMTIME_I32; r[0].of.i32 = 8; return NULL; }   /* WASI errno badf */
    CHECK(iovcnt <= UINT64_MAX / 16, "fd_write's iovec count overflows its byte length");
    for (uint64_t i = 0; i < iovcnt; i++) {
        const uint8_t *v = engine_instance_bytes(cx, &g_memory, iov + 16 * i, 16, "an fd_write iovec");
        uint64_t base, len;

        memcpy(&base, v, 8);
        memcpy(&len, v + 8, 8);
        const uint8_t *bytes = engine_instance_bytes(cx, &g_memory, base, len, "an fd_write buffer");
        CHECKF(fwrite(bytes, 1, len, f) == len, "the host could not write the engine's output: %s", strerror(errno));
        written += len;
    }
    fflush(f);
    memcpy(engine_instance_bytes(cx, &g_memory, (uint64_t)a[3].of.i64, 8, "fd_write's count"), &written, 8);
    r[0].kind = WASMTIME_I32;
    r[0].of.i32 = 0;
    return NULL;
}

/* WASI clock_time_get: realtime (0) or monotonic (1) nanoseconds. */
static wasm_trap_t *clock_time_get(void *env, wasmtime_caller_t *caller, const wasmtime_val_t *a, size_t na,
                                   wasmtime_val_t *r, size_t nr)
{
    struct timespec ts;
    uint64_t ns;
    int32_t id = a[0].of.i32;

    (void)env; (void)na; (void)nr;
    r[0].kind = WASMTIME_I32;
    if (id != 0 && id != 1) { r[0].of.i32 = 28; return NULL; }   /* WASI errno inval */
    CHECK(clock_gettime(id == 0 ? CLOCK_REALTIME : CLOCK_MONOTONIC, &ts) == 0, "the host's clock failed");
    ns = (uint64_t)ts.tv_sec * 1000000000u + (uint64_t)ts.tv_nsec;
    memcpy(engine_instance_bytes(cx_of(caller), &g_memory, (uint64_t)a[2].of.i64, 8, "clock_time_get's time"),
           &ns, 8);
    r[0].of.i32 = 0;
    return NULL;
}

/* emscripten's emscripten_date_now: Date.now(), wall milliseconds since the epoch. */
static wasm_trap_t *date_now(void *env, wasmtime_caller_t *caller, const wasmtime_val_t *a, size_t na,
                             wasmtime_val_t *r, size_t nr)
{
    struct timespec ts;

    (void)env; (void)caller; (void)a; (void)na; (void)nr;
    CHECK(clock_gettime(CLOCK_REALTIME, &ts) == 0, "the host's clock failed");
    r[0].kind = WASMTIME_F64;
    r[0].of.f64 = (double)ts.tv_sec * 1e3 + (double)ts.tv_nsec / 1e6;
    return NULL;
}

/* emscripten's emscripten_resize_heap (src/lib/libcore.js) under this link's MEMORY_GROWTH_GEOMETRIC_STEP=0:
   the overgrowth term is the old size, so the new size is the request rounded up to the 64 KiB page, refused
   past getHeapMax; a refused grow answers false and malloc answers NULL (no ABORTING_MALLOC). */
static wasm_trap_t *resize_heap(void *env, wasmtime_caller_t *caller, const wasmtime_val_t *a, size_t na,
                                wasmtime_val_t *r, size_t nr)
{
    wasmtime_context_t *cx = cx_of(caller);
    uint64_t want = (uint64_t)a[0].of.i64, old = wasmtime_memory_data_size(cx, &g_memory), size, prev;
    wasmtime_error_t *error;

    (void)env; (void)na; (void)nr;
    DCHECKF(want > old, "emscripten_resize_heap was asked for %llu bytes over a %llu-byte heap; sbrk asks only to "
                        "grow", (unsigned long long)want, (unsigned long long)old);
    r[0].kind = WASMTIME_I32;
    r[0].of.i32 = 0;
    if (want > ENGINE_HEAP_MAX) return NULL;
    size = (want + WASM_PAGE - 1) / WASM_PAGE * WASM_PAGE;
    if (size > ENGINE_HEAP_MAX) size = ENGINE_HEAP_MAX;
    error = wasmtime_memory_grow(cx, &g_memory, (size - old + WASM_PAGE - 1) / WASM_PAGE, &prev);
    if (error != NULL) { wasmtime_error_delete(error); return NULL; }
    r[0].of.i32 = 1;
    return NULL;
}

/* emscripten's _abort_js: the engine aborted (a CHECK or a dev DCHECK, whose record it wrote first). The trap
   carries the glue's own message. */
static wasm_trap_t *abort_js(void *env, wasmtime_caller_t *caller, const wasmtime_val_t *a, size_t na,
                             wasmtime_val_t *r, size_t nr)
{
    (void)env; (void)caller; (void)a; (void)na; (void)r; (void)nr;
    return trap("native code called abort()");
}

/* emscripten's __assert_fail (src/lib/libcore.js): a C assert in the engine failed. The glue aborts with
   `Assertion failed: <cond>, at: <file>,<line>,<func>`; this host writes that line to stderr and traps. */
static char *guest_string(wasmtime_context_t *cx, uint64_t p, const char *absent)
{
    size_t size = wasmtime_memory_data_size(cx, &g_memory);
    const uint8_t *base = wasmtime_memory_data(cx, &g_memory), *end;
    char *s;

    if (p == 0) return strdup(absent);
    CHECKF(p < size, "the engine instance named a string at %llu, outside its memory", (unsigned long long)p);
    end = memchr(base + p, 0, size - p);
    CHECKF(end != NULL, "the engine instance named a string at %llu that does not end inside its memory",
           (unsigned long long)p);
    s = strndup((const char *)base + p, (size_t)(end - (base + p)));
    CHECK(s != NULL, "OOM copying a string the engine instance named");
    return s;
}

static wasm_trap_t *assert_fail(void *env, wasmtime_caller_t *caller, const wasmtime_val_t *a, size_t na,
                                wasmtime_val_t *r, size_t nr)
{
    wasmtime_context_t *cx = cx_of(caller);
    char *cond = guest_string(cx, (uint64_t)a[0].of.i64, "");
    char *file = guest_string(cx, (uint64_t)a[1].of.i64, "unknown filename");
    char *func = guest_string(cx, (uint64_t)a[3].of.i64, "unknown function");

    (void)env; (void)na; (void)r; (void)nr;
    fprintf(stderr, "Assertion failed: %s, at: %s,%d,%s\n", cond, file, a[2].of.i32, func);
    fflush(stderr);
    free(cond);
    free(file);
    free(func);
    return trap("Assertion failed");
}

/* emscripten_get_heap_max: getHeapMax, the link's MAXIMUM_MEMORY under MEMORY64. */
static wasm_trap_t *get_heap_max(void *env, wasmtime_caller_t *caller, const wasmtime_val_t *a, size_t na,
                                 wasmtime_val_t *r, size_t nr)
{
    (void)env; (void)caller; (void)a; (void)na; (void)nr;
    r[0].kind = WASMTIME_I64;
    r[0].of.i64 = (int64_t)ENGINE_HEAP_MAX;
    return NULL;
}

/* WASI random_get: the OS's randomness (the glue's crypto.getRandomValues). */
static wasm_trap_t *random_get(void *env, wasmtime_caller_t *caller, const wasmtime_val_t *a, size_t na,
                               wasmtime_val_t *r, size_t nr)
{
    uint64_t n = (uint64_t)a[1].of.i64;
    uint8_t *buf = engine_instance_bytes(cx_of(caller), &g_memory, (uint64_t)a[0].of.i64, n, "random_get's buffer");

    (void)env; (void)na; (void)nr;
    for (uint64_t got = 0; got < n;) {
        ssize_t k = getrandom(buf + got, n - got, 0);

        CHECKF(k > 0 || errno == EINTR, "the OS refused randomness: %s", strerror(errno));
        if (k > 0) got += (uint64_t)k;
    }
    r[0].kind = WASMTIME_I32;
    r[0].of.i32 = 0;
    return NULL;
}

/* fd_seek and fd_close with no filesystem linked (SYSCALLS_REQUIRE_FILESYSTEM off): the glue answers ESPIPE (70)
   to a seek and aborts a close, and so does this host. */
static wasm_trap_t *fd_seek(void *env, wasmtime_caller_t *caller, const wasmtime_val_t *a, size_t na,
                            wasmtime_val_t *r, size_t nr)
{
    (void)env; (void)caller; (void)a; (void)na; (void)nr;
    r[0].kind = WASMTIME_I32;
    r[0].of.i32 = 70;
    return NULL;
}

static wasm_trap_t *fd_close(void *env, wasmtime_caller_t *caller, const wasmtime_val_t *a, size_t na,
                             wasmtime_val_t *r, size_t nr)
{
    (void)env; (void)caller; (void)a; (void)na; (void)r; (void)nr;
    return trap("fd_close called without SYSCALLS_REQUIRE_FILESYSTEM");
}

/* emscripten's _gmtime_js: a time_t's UTC broken-down time into a struct tm's first eight int fields, answering
   1 where JS's Date cannot hold the instant (|ms| > 8.64e15, ECMA-262 §21.4.1.2 time values and time range). */
static wasm_trap_t *gmtime_js(void *env, wasmtime_caller_t *caller, const wasmtime_val_t *a, size_t na,
                              wasmtime_val_t *r, size_t nr)
{
    int64_t t = a[0].of.i64;
    struct tm tm;
    int32_t f[8];

    (void)env; (void)na; (void)nr;
    r[0].kind = WASMTIME_I32;
    r[0].of.i32 = 1;
    if (t > 8640000000000 || t < -8640000000000) return NULL;
    time_t tt = (time_t)t;
    CHECK(gmtime_r(&tt, &tm) != NULL, "gmtime_r refused an instant inside JS's time range");
    f[0] = tm.tm_sec; f[1] = tm.tm_min; f[2] = tm.tm_hour; f[3] = tm.tm_mday;
    f[4] = tm.tm_mon; f[5] = tm.tm_year; f[6] = tm.tm_wday; f[7] = tm.tm_yday;
    memcpy(engine_instance_bytes(cx_of(caller), &g_memory, (uint64_t)a[1].of.i64, sizeof f, "_gmtime_js's tm"),
           f, sizeof f);
    r[0].of.i32 = 0;
    return NULL;
}

/* The host-service probes the module imports (ram_limit.c's rl_platform_room_stated, spill_js.c's
   spill_js_stated): whether the host states the service. This host states neither yet, so the engine takes its
   no-service arm; the services themselves are the unbuilt entries below. */
static wasm_trap_t *not_stated(void *env, wasmtime_caller_t *caller, const wasmtime_val_t *a, size_t na,
                               wasmtime_val_t *r, size_t nr)
{
    (void)env; (void)caller; (void)a; (void)na; (void)nr;
    r[0].kind = WASMTIME_I32;
    r[0].of.i32 = 0;
    return NULL;
}

/* An import the host has not built: a DFAIL naming it and what replaces it, and a trap as its release arm, since
   the engine cannot continue without the answer. */
#define UNBUILT(fn, msg)                                                                                   \
    static wasm_trap_t *fn(void *env, wasmtime_caller_t *caller, const wasmtime_val_t *a, size_t na,       \
                           wasmtime_val_t *r, size_t nr)                                                   \
    {                                                                                                      \
        (void)env; (void)caller; (void)a; (void)na; (void)r; (void)nr;                                     \
        DFAIL(msg);                                                                                        \
        return trap(msg);                                                                                  \
    }

UNBUILT(host_turn_wait, "qjs_host_turn_wait is unbuilt: build the host's in-step turn (the native host's own "
                        "event loop turn) and state it through qjs_host_turn_stated")
UNBUILT(platform_room, "rl_platform_room_js is unbuilt: build the host's answer of the OS commit room the native "
                       "ram_limit reads, and state it through rl_platform_room_stated")
UNBUILT(spill_write, "spill_js_write is unbuilt: build the host's disk store for the spill tier")
UNBUILT(spill_read, "spill_js_read is unbuilt: build the host's disk store for the spill tier")
UNBUILT(spill_drop, "spill_js_drop_import is unbuilt: build the host's disk store for the spill tier")
UNBUILT(intl_relay, "intl_host_v8_relay is unbuilt: build the host's ICU relay giving intl_host_icu.c's answers")
UNBUILT(tzset_js, "_tzset_js is unbuilt: build the host's local time zone answer (offsets and names) the glue "
                  "reads from Date in Chrome")
UNBUILT(intl_take, "intl_host_v8_take is unbuilt: build the host's ICU relay giving intl_host_icu.c's answers")

/* Exactly the imports of the production ABI link, read from its import section (wasm-dis). */
static const EngineImport IMPORTS[] = {
    { "env", "__assert_fail", "(i64,i64,i32,i64)", assert_fail },
    { "env", "emscripten_get_heap_max", "i64()", get_heap_max },
    { "env", "rl_platform_room_stated", "i32()", not_stated },
    { "env", "rl_platform_room_js", "f64(f64)", platform_room },
    { "env", "spill_js_stated", "i32()", not_stated },
    { "env", "__asyncjs__spill_js_write", "i32(i64,i32,i64)", spill_write },
    { "env", "__asyncjs__spill_js_read", "i32(i64,i64,i64,i64,i32)", spill_read },
    { "env", "spill_js_drop_import", "(i64,i64)", spill_drop },
    { "env", "intl_host_v8_relay", "i32(i64,i64)", intl_relay },
    { "env", "intl_host_v8_take", "(i64,i32)", intl_take },
    { "env", "__asyncjs__qjs_host_turn_wait", "()", host_turn_wait },
    { "env", "_abort_js", "()", abort_js },
    { "wasi_snapshot_preview1", "clock_time_get", "i32(i32,i64,i64)", clock_time_get },
    { "wasi_snapshot_preview1", "fd_close", "i32(i32)", fd_close },
    { "env", "emscripten_date_now", "f64()", date_now },
    { "wasi_snapshot_preview1", "fd_write", "i32(i32,i64,i64,i64)", fd_write },
    { "wasi_snapshot_preview1", "random_get", "i32(i64,i64)", random_get },
    { "wasi_snapshot_preview1", "fd_seek", "i32(i32,i64,i32,i64)", fd_seek },
    { "env", "_tzset_js", "(i64,i64,i64,i64)", tzset_js },
    { "env", "_gmtime_js", "i32(i64,i64)", gmtime_js },
    { "env", "emscripten_resize_heap", "i32(i64)", resize_heap },
};

const EngineImport *engine_import_find(const char *module, const char *name)
{
    for (size_t i = 0; i < sizeof IMPORTS / sizeof IMPORTS[0]; i++)
        if (!strcmp(IMPORTS[i].module, module) && !strcmp(IMPORTS[i].name, name)) return &IMPORTS[i];
    return NULL;
}
