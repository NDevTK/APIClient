/* WebAssembly Core Specification (Release 3.0) §4.2.9 "Memory Instances", per flow. See linear_memory.h. */
#include "core/wasm/linear_memory.h"

#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/agent_state.h"
#include "solver/cow.h"
#include "solver/c_alloc.h"   /* the record arena the memory and its chunks are blocks of */
#include "solver/static_guard.h"   /* static_guard_record_share: the chunk table is every world's */

/* The per-flow part of the instance: §4.2.9's byte length, in pages. */
typedef struct {
    uint64_t pages;
} WasmMemorySize;

/* The instance. `chunks[i]` is chunk i's storage, allocated at its first store and NULL until then (zeros in
   every flow); `n_chunks` is how many the largest grow so far admits for any flow, and the `cap_chunks -
   n_chunks` slots after them are NULL, so the class's layout (MEMORY_LAYOUT) states the array by its capacity.
   The chunk table (the fields from `chunks` on) is every world's: a flow reads it only below its own size. */
typedef struct {
    WasmMemorySize size;
    bool addr64, has_max;
    uint64_t max;
    uint8_t **chunks;
    size_t n_chunks, cap_chunks;
} WasmLinearMemory;

#define CHUNKS_PER_PAGE (WASM_PAGE_SIZE / WASM_MEMORY_CHUNK)
_Static_assert(WASM_PAGE_SIZE % WASM_MEMORY_CHUNK == 0, "a page is a whole number of chunks");

static JSClassID g_class;

static WasmLinearMemory *memory_of(JSValueConst v)
{
    WasmLinearMemory *m = JS_GetOpaque(v, g_class);

    DCHECK(m != NULL, "a WebAssembly memory operation was handed something that is not a memory instance");
    return m;
}

/* A record's place in its memory, for its cross-session form (solver/cow.h's CowRecordCross): the size is the
   one place 1, a chunk is its index plus one. */
static uint32_t size_place(JSValueConst owner, const void *p)
{
    return p == &memory_of(owner)->size ? 1 : 0;
}
static uint32_t chunk_place(JSValueConst owner, const void *p)
{
    const WasmLinearMemory *m = memory_of(owner);

    for (size_t k = 0; k < m->n_chunks; k++)
        if (m->chunks[k] == p) return (uint32_t)(k + 1);
    return 0;
}
static void *size_at(JSValueConst owner, uint32_t place)
{
    return place == 1 ? &memory_of(owner)->size : NULL;
}
static void *chunk_at(JSValueConst owner, uint32_t place)
{
    const WasmLinearMemory *m = memory_of(owner);

    return place >= 1 && place <= m->n_chunks ? m->chunks[place - 1] : NULL;
}
/* Neither record owns a JSValue or holds a pointer: a page count, and a chunk of the memory's bytes. */
static const CowRecordCross SIZE_CROSS = { "wasm memory size", size_place, .at = size_at };
static const CowRecordCross CHUNK_CROSS = { "wasm memory chunk", chunk_place, .at = chunk_at };
static const CowRecord SIZE_REC = { sizeof(WasmMemorySize), NULL, 0, .host = &SIZE_CROSS };
static const CowRecord CHUNK_REC = { WASM_MEMORY_CHUNK, NULL, 0, .host = &CHUNK_CROSS, .allocator = &c_record_allocator };

/* The object's record, by which the runtime frees it and the flow graph writes it by content: the chunk array,
   whose elements are chunks laid out as CHUNK_REC. */
static uint32_t memory_cap(const void *rec)
{
    return (uint32_t)((const WasmLinearMemory *)rec)->cap_chunks;
}
static const JSRecordField MEMORY_FIELDS[] = {
    { offsetof(WasmLinearMemory, chunks), JS_REC_PTR_ARRAY, 0, memory_cap, &CHUNK_REC },
};
static const JSRecordLayout MEMORY_LAYOUT = { sizeof(WasmLinearMemory), NULL, 0, MEMORY_FIELDS, 1,
                                              .allocator = &c_record_allocator };

/* The one record no object owns yet: wasm_memory_new's refusal. */
static void memory_release(WasmLinearMemory *m)
{
    for (size_t i = 0; i < m->cap_chunks; i++) c_free_record(m->chunks[i]);
    free(m->chunks);
    c_free_record(m);
}

/* Chunk slots for the first `pages` pages, shared by every flow, each NULL until its first store. False where the
   slots cannot be allocated, or a capacity the layout's count cannot state is asked for. */
static bool reserve(WasmLinearMemory *m, uint64_t pages)
{
    uint64_t want = pages * CHUNKS_PER_PAGE;

    if (want <= m->n_chunks) return true;
    if (want > UINT32_MAX || want > SIZE_MAX / sizeof *m->chunks) return false;
    static_guard_record_share(&m->chunks, sizeof *m - offsetof(WasmLinearMemory, chunks));
    if (want > m->cap_chunks) {
        uint8_t **grown = realloc(m->chunks, (size_t)want * sizeof *m->chunks);

        if (grown == NULL) return false;
        memset(grown + m->cap_chunks, 0, ((size_t)want - m->cap_chunks) * sizeof *grown);
        m->chunks = grown;
        m->cap_chunks = (size_t)want;
    }
    m->n_chunks = (size_t)want;
    return true;
}

JSValue wasm_memory_new(JSContext *ctx, const WasmLimits *type)
{
    WasmLinearMemory *m;
    JSValue obj;

    DCHECK(g_class != 0, "a WebAssembly memory was allocated before wasm_memory_init declared its class");
    DCHECK(type != NULL && (!type->has_max || type->min <= type->max),
           "a WebAssembly memory was allocated from a type validation refuses (§3.2.12's limits)");
    m = c_alloc_record(sizeof *m);
    if (type->min > SIZE_MAX / WASM_PAGE_SIZE || !reserve(m, type->min)) {
        memory_release(m);
        return JS_NULL;
    }
    m->size.pages = type->min;
    m->addr64 = type->addr64;
    m->has_max = type->has_max;
    m->max = type->max;
    obj = JS_NewObjectProtoClass(ctx, JS_NULL, g_class);
    CHECK(!JS_IsException(obj), "a WebAssembly memory's owner object could not be allocated: out of memory");
    JS_SetOpaque(obj, m);
    return obj;
}

bool wasm_memory_is(JSValueConst v)
{
    return JS_GetOpaque(v, g_class) != NULL;
}

uint64_t wasm_memory_pages(JSValueConst mem)
{
    return memory_of(mem)->size.pages;
}

void wasm_memory_type(JSValueConst mem, WasmLimits *out)
{
    const WasmLinearMemory *m = memory_of(mem);

    out->addr64 = m->addr64;
    out->has_max = m->has_max;
    out->min = m->size.pages;
    out->max = m->max;
}

/* Whether [addr, addr + n) lies inside the running flow's size, compared in pages: a byte length of 2^48 pages
   does not fit in 64 bits. An end past 2^64 is outside every memory reserve could have allocated. */
static bool in_bounds(const WasmLinearMemory *m, uint64_t addr, size_t n)
{
    uint64_t end;

    if (n > UINT64_MAX - addr) return false;
    end = addr + n;
    return end / WASM_PAGE_SIZE + (end % WASM_PAGE_SIZE != 0) <= m->size.pages;
}

bool wasm_memory_holds(JSValueConst mem, uint64_t addr, uint64_t n)
{
    return n <= SIZE_MAX && in_bounds(memory_of(mem), addr, (size_t)n);
}

bool wasm_memory_load(JSValueConst mem, uint64_t addr, size_t n, uint8_t *out)
{
    const WasmLinearMemory *m = memory_of(mem);
    size_t done = 0;

    if (!in_bounds(m, addr, n)) return false;
    while (done < n) {
        uint64_t at = addr + done;
        size_t off = (size_t)(at % WASM_MEMORY_CHUNK), k = WASM_MEMORY_CHUNK - off;

        if (k > n - done) k = n - done;
        DCHECK(at / WASM_MEMORY_CHUNK < m->n_chunks, "a WebAssembly memory's size runs past its chunk storage");
        if (m->chunks[at / WASM_MEMORY_CHUNK] == NULL) memset(out + done, 0, k);
        else memcpy(out + done, m->chunks[at / WASM_MEMORY_CHUNK] + off, k);
        done += k;
    }
    return true;
}

bool wasm_memory_store(JSValueConst mem, uint64_t addr, size_t n, const uint8_t *in)
{
    WasmLinearMemory *m = memory_of(mem);
    size_t done = 0;

    if (!in_bounds(m, addr, n)) return false;
    while (done < n) {
        uint64_t at = addr + done;
        size_t off = (size_t)(at % WASM_MEMORY_CHUNK), k = WASM_MEMORY_CHUNK - off;
        uint8_t *chunk;

        if (k > n - done) k = n - done;
        DCHECK(at / WASM_MEMORY_CHUNK < m->n_chunks, "a WebAssembly memory's size runs past its chunk storage");
        chunk = m->chunks[at / WASM_MEMORY_CHUNK];
        if (chunk == NULL) {
            /* Zeros, which is what every flow reads there, so it is shared storage and only the capture below
               is the flow's. */
            chunk = c_alloc_record(WASM_MEMORY_CHUNK);
            m->chunks[at / WASM_MEMORY_CHUNK] = chunk;
        }
        cow_capture_host_record(mem, chunk, &CHUNK_REC);
        memcpy(chunk + off, in + done, k);
        done += k;
    }
    return true;
}

bool wasm_memory_growable(JSValueConst mem, uint64_t delta)
{
    const WasmLinearMemory *m = memory_of(mem);
    uint64_t old = m->size.pages, bound = m->addr64 ? (uint64_t)1 << 48 : (uint64_t)1 << 16;

    /* §4.7.1's growmem steps 2 to 5: i' within the maximum, and within 2^(|at|-16) pages. */
    if (delta > bound || old > bound - delta) return false;
    if (m->has_max && old + delta > m->max) return false;
    /* …and within what this host can address and the record's chunk count (memory_cap) states. */
    return old + delta <= SIZE_MAX / WASM_PAGE_SIZE && old + delta <= UINT32_MAX / CHUNKS_PER_PAGE;
}

uint64_t wasm_memory_grow(JSValueConst mem, uint64_t delta)
{
    WasmLinearMemory *m = memory_of(mem);
    uint64_t old = m->size.pages;

    DCHECK(wasm_memory_growable(mem, delta), "a WebAssembly memory was grown past what growmem admits");
    CHECK(reserve(m, old + delta), "a WebAssembly memory could not grow: out of memory");
    cow_capture_host_record(mem, &m->size, &SIZE_REC);
    m->size.pages = old + delta;
    return old;
}

void wasm_memory_init(JSContext *ctx)
{
    JSClassDef def = { .class_name = "WebAssemblyMemoryInstance", .record = &MEMORY_LAYOUT };

    DCHECK(g_class == 0, "wasm_memory_init ran twice — the memory instance's class is declared once per agent");
    JS_NewClassID(JS_GetRuntime(ctx), &g_class);
    JS_NewClass(JS_GetRuntime(ctx), g_class, &def);
    agent_state_class("wasm_memory", &g_class, "§4.2.9's memory instance class");
    cow_record_cross_declare(&SIZE_REC);
    cow_record_cross_declare(&CHUNK_REC);
}

void wasm_memory_free(void)
{
    g_class = 0;
}
