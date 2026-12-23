/* See live_set.h. */
#include <stdlib.h>

#include "check.h"
#include "core/dom/live_set.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

void live_set_add(LiveSet *s, JSValueConst obj)
{
    if (s->n == s->cap) {
        const int want = s->cap ? s->cap * 2 : 8;
        LiveRow *rows = lexbor_realloc(s->rows, sizeof *rows * (size_t)want);

        CHECK(rows != NULL, "OOM growing a set of live ranges or iterators — a member left out is one the tree's "
                            "mutations stop adjusting");
        s->rows = rows;
        s->cap = want;
    }
    s->rows[s->n++] = (LiveRow){ obj, flow_running_creation() };
}

void live_set_remove(LiveSet *s, JSValueConst obj)
{
    for (int i = 0; i < s->n; i++)
        if (JS_VALUE_GET_PTR(s->rows[i].obj) == JS_VALUE_GET_PTR(obj)) {
            s->rows[i] = s->rows[--s->n];
            return;
        }
    DFAIL("a live range or iterator was finalized without being in its set — a later mutation would walk a freed "
          "member");
}

/* A row a standing collection's verdict frees is passed over: its record may name objects already torn down. */
bool live_set_here(JSContext *ctx, const LiveSet *s, int i)
{
    return !JS_GCCondemned(JS_GetRuntime(ctx), s->rows[i].obj) && flow_running_continues(s->rows[i].creator);
}

void live_set_drop(LiveSet *s)
{
    DCHECKF(s->n == 0, "a set of live ranges or iterators was given back with %d members", s->n);
    free(s->rows);
    *s = (LiveSet){ 0 };
}
