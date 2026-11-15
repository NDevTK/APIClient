#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include "check.h"
#include "quickjs.h"
#include "solver/realm_holders.h"
#include "solver/cow.h"
#include "solver/flow.h"
#include "core/frame/navigable.h"
#include "core/dom/document.h"
#include "core/frame/window_proxy.h"
#include "solver/reclaim.h"
#include "solver/buckets.h"

/* One frozen segment's answer: the realms whose Window its entries name, as a bitset over the census's realm
   order. Segments are shared by families, so each is walked once per census and its bits are ORed into every
   member that stands on it. One block per segment, chained from a paged table, so nothing the walk asks for is
   sized by the frontier. */
typedef struct SegMemo {
    const void     *seg;
    struct SegMemo *next;   /* its chain in the walk's table */
    uint64_t        bits[];  /* `words` words */
} SegMemo;
BUCKETS_DEFINE(SegMemoBuckets, SegMemo, reclaim_calloc)

/* One of a live realm's handles — its global object (the Window), its WindowProxy, or its Document object —
   and the realm's index in navigable.h's list. A delta naming any of them keeps the realm reachable. */
typedef struct {
    const void *global;
    int         realm;
} RealmGlobal;

typedef struct {
    RealmGlobal *globals;   /* every live realm's handles, sorted by address */
    int          n, n_globals, words;
    SegMemoBuckets memo;     /* a power of two at or above the live segment count */
    uint64_t    *acc;        /* the member being walked */
    uint64_t    *cur;        /* the bits of the segment being walked, NULL for the head */
    const void  *cur_seg;
    bool         refused;    /* an allocation was refused, so the census is absent */
} HolderWalk;


static int global_cmp(const void *a, const void *b) {
    uintptr_t x = (uintptr_t)((const RealmGlobal *)a)->global, y = (uintptr_t)((const RealmGlobal *)b)->global;
    return x < y ? -1 : x > y;
}

/* The census index of the realm whose global object `p` is, or -1. */
static int realm_of_global(const HolderWalk *w, const void *p) {
    int lo = 0, hi = w->n_globals - 1;
    while (lo <= hi) {
        int mid = (lo + hi) / 2;
        if (w->globals[mid].global == p) return w->globals[mid].realm;
        if ((uintptr_t)w->globals[mid].global < (uintptr_t)p) lo = mid + 1;
        else hi = mid - 1;
    }
    return -1;
}

static SegMemo **memo_head(HolderWalk *w, const void *seg) {
    return SegMemoBuckets_at(&w->memo, ((uintptr_t)seg >> 4) & (w->memo.cap - 1));
}

static bool holder_enter(const void *seg, void *arg) {
    HolderWalk *w = arg;
    SegMemo **head = memo_head(w, seg), *m;

    for (m = *head; m; m = m->next)
        if (m->seg == seg) {
            for (int i = 0; i < w->words; i++) w->acc[i] |= m->bits[i];
            return false;
        }
    m = reclaim_calloc(1, sizeof *m + (size_t)w->words * sizeof m->bits[0]);
    if (m == NULL) {
        /* Refused: the census answers absent (see realm_holders.h), so the rest of this walk records nothing. */
        w->refused = true;
        return false;
    }
    m->seg = seg;
    m->next = *head;
    *head = m;
    w->cur = m->bits;
    w->cur_seg = seg;
    return true;
}

/* The realm an object names: one of its handles, or the first realm whose Object.prototype is on the object's
   prototype chain, read through the stored links (JS_GetPrototypeSlot), which run no page code. -1 for none. */
static int realm_of_object(const HolderWalk *w, JSValueConst v) {
    JSContext *ctx = navigable_realm_at(0);
    JSValue p = JS_DupValue(ctx, v);
    int r = -1;

    while (JS_IsObject(p) && (r = realm_of_global(w, JS_VALUE_GET_PTR(p))) < 0) {
        JSValue next = JS_GetPrototypeSlot(ctx, p);
        JS_FreeValue(ctx, p);
        p = next;
    }
    JS_FreeValue(ctx, p);
    return r;
}

static void holder_visit(const void *seg, JSValueConst v, void *arg) {
    HolderWalk *w = arg;
    int r = realm_of_object(w, v);
    if (r < 0) return;
    DCHECK(seg == NULL || seg == w->cur_seg,
           "the delta walk visited a frozen segment's value without entering that segment first, so its realm "
           "would be credited to the wrong segment's answer");
    w->acc[r / 64] |= 1ull << (r % 64);
    if (seg != NULL) w->cur[r / 64] |= 1ull << (r % 64);
}

#if APICLIENT_DEV
static bool g_root_path_dumped;   /* a @REALMROOT chain was printed */
#endif

/* See realm_holders.h. */
bool realm_holders_census(RealmHolders *out) {
    HolderWalk w;
    long segs = 0, entries = 0, sum = 0;
    int *holders, lo = -1, hi = -1, none = 0, rooted = 0;
    long outside = 0;

    DCHECK(out != NULL, "the realm-holder census was given nowhere to write a row");
    memset(&w, 0, sizeof w);
    w.n = navigable_realm_count();
    if (w.n == 0) {
        out->min = out->max = -1;
        out->total = 0;
        out->unheld = out->unheld_rooted = 0;
        out->unheld_outside = 0;
        return true;
    }
    w.words = (w.n + 63) / 64;
    w.globals = reclaim_malloc((size_t)w.n * 4 * sizeof *w.globals);
    holders = reclaim_calloc((size_t)w.n, sizeof *holders);
    cow_chain_stats(&segs, &entries);
    {
        size_t cap = 16;
        while (cap < (size_t)segs) cap *= 2;
        if (!SegMemoBuckets_make(&w.memo, cap)) w.refused = true;
    }
    w.acc = reclaim_calloc((size_t)w.words, sizeof *w.acc);
    if (!w.globals || !holders || !w.acc) w.refused = true;
    if (w.refused) goto out;
    for (int i = 0; i < w.n; i++) {
        JSContext *realm = navigable_realm_at(i);
        JSValue g, objproto;
        JSValueConst proxy, handles[4];

        /* A realm a standing collection's verdict frees is listed until its teardown runs. No delta names it,
           so it counts as unheld, and its handles may be torn down already: none is read. */
        if (JS_GCCondemnedRealm(realm)) continue;
        g = JS_GetGlobalObject(realm);
        proxy = document_window_proxy(realm);
        objproto = JS_GetClassProto(realm, JS_CLASS_OBJECT);
        handles[0] = g; handles[1] = proxy; handles[2] = document_object(realm); handles[3] = objproto;
        for (int h = 0; h < 4; h++) {
            if (!JS_IsObject(handles[h])) continue;   /* a realm with no browsing context has no proxy */
            /* A destroyed navigable's proxy names its realm no longer (window_proxy_set_destroyed releases both
               the Window and the realm borrow), so holding it is not holding the realm. */
            if (h == 1 && window_proxy_destroyed(proxy)) continue;
            w.globals[w.n_globals].global = JS_VALUE_GET_PTR(handles[h]);
            w.globals[w.n_globals].realm = i;
            w.n_globals++;
        }
        JS_FreeValue(realm, g);   /* the realm holds its own global and its protos; the pointers are good while */
        JS_FreeValue(realm, objproto);   /* the realm is */
    }
    qsort(w.globals, (size_t)w.n_globals, sizeof *w.globals, global_cmp);

    for (int f = 0; f < flow_count() && !w.refused; f++) {
        Flow *fl = flow_at(f);
        if (fl->delta == NULL) continue;
        memset(w.acc, 0, (size_t)w.words * sizeof *w.acc);
        w.cur = NULL;
        w.cur_seg = NULL;
        cow_delta_objects(fl->delta, holder_enter, holder_visit, &w);
        for (int r = 0; r < w.n; r++)
            if (w.acc[r / 64] >> (r % 64) & 1) holders[r]++;
    }
    for (int r = 0; r < w.n && !w.refused; r++) {
        if (lo < 0 || holders[r] < lo) lo = holders[r];
        if (holders[r] > hi) hi = holders[r];
        sum += holders[r];
        if (holders[r] == 0) none++;
    }
    /* The unheld realms' handles: how many of their references come from outside the GC graph. With no delta
       naming the realm, such a reference is a C record or a host static rooting it, which no collection frees. */
    if (!w.refused && none > 0) {
        JSValue *objs = reclaim_malloc((size_t)w.n_globals * sizeof *objs);
        int *from_gc = reclaim_malloc((size_t)w.n_globals * sizeof *from_gc), k = 0;
        bool *realm_rooted = reclaim_calloc((size_t)w.n, sizeof *realm_rooted);
        if (objs == NULL || from_gc == NULL || realm_rooted == NULL) {
            w.refused = true;
        } else {
            for (int g = 0; g < w.n_globals; g++)
                if (holders[w.globals[g].realm] == 0)
                    objs[k++] = JS_MKPTR(JS_TAG_OBJECT, (void *)w.globals[g].global);
            JS_GCNamedBy(JS_GetRuntime(navigable_realm_at(0)), objs, k, from_gc);
            k = 0;
            for (int g = 0; g < w.n_globals; g++) {
                int ext;
                if (holders[w.globals[g].realm] != 0) continue;
                ext = JS_ValueRefCount(objs[k]) - from_gc[k];
                DCHECKF(ext >= 0, "a handle of an unheld realm reads %d references from GC edges, above its count",
                        from_gc[k]);
                outside += ext;
                if (ext > 0) realm_rooted[w.globals[g].realm] = true;
                k++;
            }
            for (int r = 0; r < w.n; r++) rooted += realm_rooted[r];
        }
        free(objs);
        free(from_gc);
        free(realm_rooted);
    }
#if APICLIENT_DEV
    /* The chain that keeps the first unheld realm a root still reaches, printed once per process
       (JS_GCDumpRootPath's @REALMROOT block): a census that finds a realm no flow names, and a collection that
       cannot free it, is a holder to name. */
    if (!w.refused && none > 0 && !g_root_path_dumped)
        for (int r = 0; r < w.n; r++)
            if (holders[r] == 0 && !JS_GCCondemnedRealm(navigable_realm_at(r))) {
                g_root_path_dumped = JS_GCDumpRootPath(JS_GetRuntime(navigable_realm_at(r)), navigable_realm_at(r));
                break;
            }
#endif
out:
    for (size_t i = 0; i < w.memo.cap; i++)
        for (SegMemo *m = *SegMemoBuckets_at(&w.memo, i), *next; m; m = next) {
            next = m->next;
            free(m);
        }
    SegMemoBuckets_free(&w.memo);
    free(w.acc);
    free(holders);
    free(w.globals);
    if (w.refused) return false;
    out->min = lo;
    out->max = hi;
    out->total = sum;
    out->unheld = none;
    out->unheld_rooted = rooted;
    out->unheld_outside = outside;
    return true;
}
