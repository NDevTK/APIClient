/* The reply body store (solver/reply_bytes.h). */
#include "solver/reply_bytes.h"

#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "solver/reclaim.h"

/* One stored body: its FNV-1a 64 and length name a bucket, and a hit compares the bytes, so two bodies whose fold
   collides are two entries. `buf` is the store's reference. */
typedef struct ReplyBytesEntry {
    struct ReplyBytesEntry *next;
    uint64_t fold;
    size_t   n;
    JSValue  buf;
} ReplyBytesEntry;

static ReplyBytesEntry **g_buckets;
static size_t    g_bucket_n, g_entries, g_held;
static long      g_shared;
static JSRuntime *g_rt;   /* the runtime every stored buffer belongs to; NULL while the store is empty */

static uint64_t reply_bytes_fold(const uint8_t *p, size_t n)
{
    uint64_t h = 0xcbf29ce484222325ULL;

    for (size_t i = 0; i < n; i++) h = (h ^ p[i]) * 0x100000001b3ULL;
    return h ^ (uint64_t)n;
}

/* Doubles the bucket array; the table names the new array only once it holds every entry. A sale writes nothing
   here, so the old array survives the refusal edge. */
static void reply_bytes_grow(void)
{
    size_t n = g_bucket_n ? 2 * g_bucket_n : 64;
    ReplyBytesEntry **t = reclaim_calloc(n, sizeof *t);

    CHECK(t != NULL, "engine: OOM growing the reply body store with nothing left to sell");
    for (size_t i = 0; i < g_bucket_n; i++)
        while (g_buckets[i]) {
            ReplyBytesEntry *e = g_buckets[i];

            g_buckets[i] = e->next;
            e->next = t[e->fold & (n - 1)];
            t[e->fold & (n - 1)] = e;
        }
    free(g_buckets);
    g_buckets = t;
    g_bucket_n = n;
}

int reply_bytes_holds(JSValueConst v)
{
    uint32_t n = 0;
    const uint8_t *p;
    uint64_t fold;

    if (!g_bucket_n || !JS_IsObject(v) || JS_IsImmutableArrayBuffer(v) != 1) return 0;
    p = JS_GetBufferBytes(v, &n);
    fold = reply_bytes_fold(p ? p : (const uint8_t *)"", n);
    for (const ReplyBytesEntry *e = g_buckets[fold & (g_bucket_n - 1)]; e; e = e->next)
        if (JS_VALUE_GET_PTR(e->buf) == JS_VALUE_GET_PTR(v)) return 1;
    return 0;
}

JSValue reply_bytes_intern(JSContext *ctx, const uint8_t *bytes, size_t n)
{
    uint64_t fold;
    ReplyBytesEntry *e;
    JSValue v;
    uint32_t running;

    DCHECK(bytes != NULL || n == 0, "a reply body was stored from a null pointer with a length");
    DCHECK(g_rt == NULL || g_rt == JS_GetRuntime(ctx),
           "a reply body was stored for a second runtime while the store holds the first's buffers — the store is "
           "released with the frontier (reply_bytes_reset), so a runtime brought up without that teardown inherits "
           "references into a freed heap");
    if (!bytes) bytes = (const uint8_t *)"";
    fold = reply_bytes_fold(bytes, n);
    for (e = g_bucket_n ? g_buckets[fold & (g_bucket_n - 1)] : NULL; e; e = e->next) {
        uint32_t have = 0;
        const uint8_t *p;

        if (e->fold != fold || e->n != n) continue;
        p = JS_GetBufferBytes(e->buf, &have);
        CHECKF((p != NULL || n == 0) && have == n && JS_IsImmutableArrayBuffer(e->buf) == 1,
               "engine: a stored reply body of %zu bytes answers %u, or is no longer immutable — nothing may write, "
               "detach or resize a buffer the store shares", n, have);
        if (n == 0 || memcmp(p, bytes, n) == 0) {
            g_shared++;
            return JS_DupValue(ctx, e->buf);
        }
    }
    if (g_entries >= g_bucket_n) reply_bytes_grow();
    e = reclaim_malloc(sizeof *e);
    CHECK(e != NULL, "engine: OOM storing a reply body with nothing left to sell");
    /* The buffer's birth is no flow's work: the first flow to hold these bytes (a `data:` URL §4.3 answers inside
       the engine) mints the buffer every later holder shares, so charging it would make a path's coordinate
       depend on which flow met the body first. */
    running = JS_FlowRealizeBegin(0);
    v = JS_NewArrayBufferCopy(ctx, bytes, n);
    JS_FlowRealizeEnd(0, running);
    if (JS_IsException(v)) { free(e); return v; }
    CHECK(JS_SetImmutableArrayBuffer(v, true) == 0, "engine: a reply body's new buffer is not an ArrayBuffer");
    e->fold = fold;
    e->n = n;
    e->buf = JS_DupValue(ctx, v);
    e->next = g_buckets[fold & (g_bucket_n - 1)];
    g_buckets[fold & (g_bucket_n - 1)] = e;
    g_entries++;
    g_held += n;
    g_rt = JS_GetRuntime(ctx);
    return v;
}

size_t reply_bytes_held(void) { return g_held; }
long   reply_bytes_shared(void) { return g_shared; }

void reply_bytes_reset(JSContext *ctx)
{
    DCHECK(g_rt == NULL || g_rt == JS_GetRuntime(ctx), "the reply body store was released through another runtime");
    for (size_t i = 0; i < g_bucket_n; i++)
        while (g_buckets[i]) {
            ReplyBytesEntry *e = g_buckets[i];

            g_buckets[i] = e->next;
            JS_FreeValue(ctx, e->buf);
            free(e);
        }
    free(g_buckets);
    g_buckets = NULL;
    g_bucket_n = g_entries = g_held = 0;
    g_shared = 0;
    g_rt = NULL;
}
