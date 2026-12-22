/* The reply value store (solver/reply_value.h). */
#include "solver/reply_value.h"

#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "solver/buckets.h"
#include "solver/reply_bytes.h"

typedef struct ReplyValueEntry {
    struct ReplyValueEntry *next;
    uint8_t digest[REPLY_VALUE_DIGEST_LEN];
    JSValue body, value;
} ReplyValueEntry;
BUCKETS_DEFINE(ReplyValueBuckets, ReplyValueEntry, reclaim_calloc)

static ReplyValueBuckets g_table;
static size_t g_n;
static long g_shared;

/* The digest is SHA-256, so any of its words names a bucket evenly. */
static size_t reply_value_bucket(const ReplyValueBuckets *t, const uint8_t *digest)
{
    uint32_t w;

    memcpy(&w, digest, sizeof w);
    return w & (t->cap - 1);
}

JSValue reply_value_held(JSContext *ctx, const uint8_t digest[REPLY_VALUE_DIGEST_LEN], JSValueConst body)
{
    DCHECK(reply_bytes_holds(body), "a reply was looked up by a body the body store does not hold — its identity is "
                                    "that store's buffer");
    if (!g_table.cap) return JS_UNDEFINED;
    for (ReplyValueEntry *e = *ReplyValueBuckets_at(&g_table, reply_value_bucket(&g_table, digest)); e; e = e->next)
        if (!memcmp(e->digest, digest, sizeof e->digest) && JS_VALUE_GET_PTR(e->body) == JS_VALUE_GET_PTR(body)) {
            g_shared++;
            return JS_DupValue(ctx, e->value);
        }
    return JS_UNDEFINED;
}

/* Doubles the table once it holds an entry per bucket. */
static void reply_values_grow(void)
{
    ReplyValueBuckets t = { 0 };

    if (g_n < g_table.cap) return;
    CHECK(ReplyValueBuckets_make(&t, g_table.cap ? 2 * g_table.cap : 64), "engine: OOM growing the reply value store");
    for (size_t i = 0; i < g_table.cap; i++) {
        ReplyValueEntry **from = ReplyValueBuckets_at(&g_table, i), *e;

        while ((e = *from) != NULL) {
            ReplyValueEntry **to = ReplyValueBuckets_at(&t, reply_value_bucket(&t, e->digest));

            *from = e->next;
            e->next = *to;
            *to = e;
        }
    }
    ReplyValueBuckets_free(&g_table);
    g_table = t;
}

void reply_value_hold(JSContext *ctx, const uint8_t digest[REPLY_VALUE_DIGEST_LEN], JSValueConst body,
                      JSValueConst value)
{
    ReplyValueEntry *e, **at;

    DCHECK(JS_IsObject(value) && reply_bytes_holds(body), "a reply was held that is no record, or by a body the body "
                                                          "store does not hold");
    reply_values_grow();
    e = reclaim_calloc(1, sizeof *e);
    CHECK(e != NULL, "engine: OOM holding a reply's value");
    memcpy(e->digest, digest, sizeof e->digest);
    e->body = JS_DupValue(ctx, body);
    e->value = JS_DupValue(ctx, value);
    at = ReplyValueBuckets_at(&g_table, reply_value_bucket(&g_table, digest));
    e->next = *at;
    *at = e;
    g_n++;
}

long reply_value_shared(void) { return g_shared; }

void reply_value_reset(JSContext *ctx)
{
    for (size_t i = 0; i < g_table.cap; i++) {
        ReplyValueEntry **from = ReplyValueBuckets_at(&g_table, i), *e;

        while ((e = *from) != NULL) {
            *from = e->next;
            JS_FreeValue(ctx, e->body);
            JS_FreeValue(ctx, e->value);
            free(e);
        }
    }
    ReplyValueBuckets_free(&g_table);
    g_n = 0;
    g_shared = 0;
}
