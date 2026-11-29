/* The WASM host's disk tier (solver/spill_js.h). Nothing here allocates in this instance's memory, since a write
 * runs at the allocator's floor: a part is copied into a JavaScript buffer of the host realm before the await, and
 * a read's bytes are copied into the caller's buffers after it. */
#if defined(__EMSCRIPTEN__)
#include <emscripten.h>
#include <stddef.h>

#include "check.h"
#include "solver/spill_js.h"

/* The import reads a part as two 8-byte words, a pointer and a size_t, which is Memory64's layout. */
_Static_assert(sizeof(EngineSpillPart) == 16 && offsetof(EngineSpillPart, n) == 8,
               "spill_js_write reads an EngineSpillPart as two little-endian 8-byte words");

EM_JS(int, spill_js_stated, (void), {
    var s = Module.spillStore;
    return !!s && typeof s.write === "function" && typeof s.read === "function" && typeof s.drop === "function";
});

/* Whether a write or a read waits on the realm's promise, which a JavaScript realm's store answers with and the
   JSPI link's Suspending import suspends on. A host that answers the two imports in place (the native host's
   wasmtime realm, host/engine/src/imports.rs) states 0. */
EM_JS(int, spill_js_suspends, (void), { return 1; });

/* Pointers and sizes cross as BigInt under Memory64, and the key is a safe integer the zone minted. */
EM_ASYNC_JS(int, spill_js_write, (const EngineSpillPart *parts, int n, uint64_t *key), {
    var v = new DataView(HEAPU8.buffer), at = Number(parts), bytes = [];
    for (var i = 0; i < n; i++) {
        var p = Number(v.getBigUint64(at + 16 * i, true)), len = Number(v.getBigUint64(at + 16 * i + 8, true));
        bytes.push(HEAPU8.slice(p, p + len));
    }
    var k = await Module.spillStore.write(bytes);
    if (k === null) return -1;
    if (!(Number.isSafeInteger(k) && k > 0)) throw new Error("@E the disk tier named an entry " + String(k));
    new DataView(HEAPU8.buffer).setBigUint64(Number(key), BigInt(k), true);
    return 0;
});

EM_ASYNC_JS(int, spill_js_read, (uint64_t key, size_t off, uint8_t *const *bufs, const size_t *lens, int n), {
    var v = new DataView(HEAPU8.buffer), want = [], total = 0;
    for (var i = 0; i < n; i++) {
        var p = Number(v.getBigUint64(Number(bufs) + 8 * i, true));
        var len = Number(v.getBigUint64(Number(lens) + 8 * i, true));
        want.push([p, len]);
        total += len;
    }
    var b = await Module.spillStore.read(Number(key), Number(off), total);
    if (!(b instanceof Uint8Array) || b.length !== total) return -1;
    for (var j = 0, at = 0; j < n; at += want[j][1], j++) HEAPU8.set(b.subarray(at, at + want[j][1]), want[j][0]);
    return 0;
});

EM_JS(void, spill_js_drop_import, (uint64_t key, size_t len), { Module.spillStore.drop(Number(key), Number(len)); });

static int g_suspendable;   /* promising entries on this stack */
static int g_suspends;      /* spill_js_suspends, read when spill_js_store installs the tier */

void spill_js_suspend_enter(void) { g_suspendable++; }

void spill_js_suspend_leave(void) {
    DCHECK(g_suspendable > 0, "a promising entry left the disk tier's suspend point it never entered");
    g_suspendable--;
}

static int spill_write(const EngineSpillPart *parts, int n, uint64_t *key) {
    DCHECK(!g_suspends || g_suspendable,
           "the disk tier was written on a stack no promising export holds — this host's write suspends, so the "
           "entry that reached the floor must be a JSPI export that enters spill_js_suspend_enter");
    return spill_js_write(parts, n, key);
}

static int spill_read(uint64_t key, size_t off, uint8_t *const *bufs, const size_t *lens, int n) {
    DCHECK(!g_suspends || g_suspendable,
           "the disk tier was read on a stack no promising export holds — this host's read suspends, so the entry "
           "that walked a moved segment or picked a moved stub must be a JSPI export that enters "
           "spill_js_suspend_enter");
    return spill_js_read(key, off, bufs, lens, n);
}

static void spill_drop(uint64_t key, size_t len) { spill_js_drop_import(key, len); }

static const EngineSpillStore SPILL_JS = { spill_write, spill_read, spill_drop };

const EngineSpillStore *spill_js_store(void) {
    CHECK(spill_js_stated(), "the host installed a disk tier whose realm states no Module.spillStore with write, "
                             "read and drop");
    g_suspends = spill_js_suspends();
    CHECK(g_suspends == 0 || g_suspends == 1, "the host stated its disk tier's suspension as neither 0 nor 1");
    return &SPILL_JS;
}
#endif
