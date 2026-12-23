/* The functions a drive called. See driven_function.h. */
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "solver/driven_function.h"

typedef struct {
    uint64_t hash;   /* 0 for an empty slot; no locator is 0 (quickjs.h's JS_OrphanHash) */
    char *row;       /* its JSON object, owned */
    uint64_t named;  /* the composition that last wrote it (g_composition) */
} DrivenFunction;

/* Open addressing over a power of two, at most half full. */
static DrivenFunction *g_fns;
static size_t g_fns_cap, g_fns_n;
static uint64_t g_composition;

static DrivenFunction *driven_slot(DrivenFunction *t, size_t cap, uint64_t hash) {
    size_t i = (size_t)(hash * 0x9e3779b97f4a7c15ull >> 32) & (cap - 1);

    while (t[i].hash != 0 && t[i].hash != hash) i = (i + 1) & (cap - 1);
    return &t[i];
}

static void driven_grow(void) {
    size_t cap = g_fns_cap ? g_fns_cap * 2 : 64;
    DrivenFunction *t = calloc(cap, sizeof *t);

    CHECK(t != NULL, "out of memory naming the driven functions");
    for (size_t i = 0; i < g_fns_cap; i++)
        if (g_fns[i].hash != 0) *driven_slot(t, cap, g_fns[i].hash) = g_fns[i];
    free(g_fns);
    g_fns = t;
    g_fns_cap = cap;
}

void driven_function_note(JSContext *ctx, JSValueConst fn, uint64_t hash) {
    JSFunctionPlace at;
    JsonBuf b = { 0 };
    DrivenFunction *f;

    DCHECK(hash != 0, "a driven function was noted under no name");
    if (2 * (g_fns_n + 1) > g_fns_cap) driven_grow();
    f = driven_slot(g_fns, g_fns_cap, hash);
    if (f->hash != 0) return;
    CHECK(JS_FunctionPlaceRead(ctx, fn, &at), "out of memory reading a driven function's place");
    json_buf_raw(&b, "{");
    json_buf_key(&b, "orphan"); json_buf_printf(&b, "\"%016llx\",", (unsigned long long)hash);
    json_buf_key(&b, "name");
    if (at.name) json_buf_str(&b, at.name); else json_buf_raw(&b, "null");
    json_buf_raw(&b, ",");
    json_buf_key(&b, "parameters"); json_buf_raw(&b, "[");
    for (int i = 0; i < at.params_n; i++) {
        const char *p = JS_FunctionParamName(ctx, fn, i);

        if (i) json_buf_raw(&b, ",");
        if (p) json_buf_str(&b, p); else json_buf_raw(&b, "null");
        JS_FreeCString(ctx, p);
    }
    json_buf_raw(&b, "],");
    json_buf_key(&b, "script"); json_buf_str(&b, at.script);
    json_buf_raw(&b, ",");
    json_buf_key(&b, "line"); json_buf_printf(&b, "%d,", at.line);
    json_buf_key(&b, "column"); json_buf_printf(&b, "%d}", at.column);
    JS_FreeCString(ctx, at.name);
    JS_FreeCString(ctx, at.script);
    f->hash = hash;
    f->row = json_buf_take(&b);
    f->named = 0;
    CHECK(f->row != NULL, "out of memory naming a driven function");
    g_fns_n++;
}

/* The spelling a source gives a driven function (engine.c's engine_orphan_call), up to its hash. */
static const char ORPHAN_PREFIX[] = "{orphan";

int driven_functions_json(JsonBuf *b, const JsonBuf *const *records, int n) {
    bool first = true;

    g_composition++;
    json_buf_raw(b, "[");
    for (int r = 0; r < n && g_fns_n > 0; r++) {
        size_t at = 0;       /* bytes of the prefix read, then of the hash past it */
        uint64_t hash = 0;

        for (const JsonChunk *c = records[r]->head; c; c = c->next)
            for (size_t i = 0; i < c->n; i++) {
                const char ch = c->b[i];
                const size_t prefix = sizeof ORPHAN_PREFIX - 1;

                if (at < prefix) {
                    at = ch == ORPHAN_PREFIX[at] ? at + 1 : ch == ORPHAN_PREFIX[0];
                    hash = 0;
                    continue;
                }
                if ((ch >= '0' && ch <= '9') || (ch >= 'a' && ch <= 'f')) {
                    hash = hash << 4 | (uint64_t)(ch <= '9' ? ch - '0' : ch - 'a' + 10);
                    if (++at < prefix + 16) continue;
                    DrivenFunction *f = hash ? driven_slot(g_fns, g_fns_cap, hash) : NULL;

                    if (f && f->hash == hash && f->named != g_composition) {
                        f->named = g_composition;
                        if (!first) json_buf_raw(b, ",");
                        json_buf_raw(b, f->row);
                        first = false;
                    }
                }
                at = ch == ORPHAN_PREFIX[0];
            }
    }
    json_buf_raw(b, "]");
    return !b->lost;
}

void driven_functions_release(void) {
    for (size_t i = 0; i < g_fns_cap; i++) free(g_fns[i].row);
    free(g_fns);
    g_fns = NULL;
    g_fns_cap = g_fns_n = 0;
}
