#include "engine_imports.h"

#include <errno.h>
#include <stdio.h>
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

/* emscripten's emscripten_get_now: performance.now(), monotonic milliseconds since the time origin, which for
   this host is the instance's first ask. */
static wasm_trap_t *get_now(void *env, wasmtime_caller_t *caller, const wasmtime_val_t *a, size_t na,
                            wasmtime_val_t *r, size_t nr)
{
    static double origin = -1;
    struct timespec ts;
    double now;

    (void)env; (void)caller; (void)a; (void)na; (void)nr;
    CHECK(clock_gettime(CLOCK_MONOTONIC, &ts) == 0, "the host's clock failed");
    now = (double)ts.tv_sec * 1e3 + (double)ts.tv_nsec / 1e6;
    if (origin < 0) origin = now;
    r[0].kind = WASMTIME_F64;
    r[0].of.f64 = now - origin;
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

/* emscripten's _abort_js: the engine aborted (a CHECK or a dev DCHECK, whose record it wrote first). */
static wasm_trap_t *abort_js(void *env, wasmtime_caller_t *caller, const wasmtime_val_t *a, size_t na,
                             wasmtime_val_t *r, size_t nr)
{
    (void)env; (void)caller; (void)a; (void)na; (void)r; (void)nr;
    return trap("the engine instance aborted");
}

/* The host-service probes (main.c's qjs_host_turn_stated, ram_limit.c's rl_platform_room_stated, spill_js.c's
   spill_js_stated): whether the host states the service. This host states none of the three yet, so the engine
   takes its no-service arm; the services themselves are the unbuilt entries below. */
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
UNBUILT(intl_take, "intl_host_v8_take is unbuilt: build the host's ICU relay giving intl_host_icu.c's answers")

static const EngineImport IMPORTS[] = {
    { "wasi_snapshot_preview1", "fd_write", "i32(i32,i64,i64,i64)", fd_write },
    { "wasi_snapshot_preview1", "clock_time_get", "i32(i32,i64,i64)", clock_time_get },
    { "env", "emscripten_date_now", "f64()", date_now },
    { "env", "emscripten_get_now", "f64()", get_now },
    { "env", "emscripten_resize_heap", "i32(i64)", resize_heap },
    { "env", "_abort_js", "()", abort_js },
    { "env", "qjs_host_turn_stated", "i32()", not_stated },
    { "env", "rl_platform_room_stated", "i32()", not_stated },
    { "env", "spill_js_stated", "i32()", not_stated },
    { "env", "qjs_host_turn_wait", "()", host_turn_wait },
    { "env", "rl_platform_room_js", "f64(f64)", platform_room },
    { "env", "spill_js_write", "i32(i64,i32,i64)", spill_write },
    { "env", "spill_js_read", "i32(i64,i64,i64,i64,i32)", spill_read },
    { "env", "spill_js_drop_import", "(i64,i64)", spill_drop },
    { "env", "intl_host_v8_relay", "i32(i64,i64)", intl_relay },
    { "env", "intl_host_v8_take", "(i64,i32)", intl_take },
};

const EngineImport *engine_import_find(const char *module, const char *name)
{
    for (size_t i = 0; i < sizeof IMPORTS / sizeof IMPORTS[0]; i++)
        if (!strcmp(IMPORTS[i].module, module) && !strcmp(IMPORTS[i].name, name)) return &IMPORTS[i];
    return NULL;
}
