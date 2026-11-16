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
#include "solver/paged.h"
#include "solver/c_alloc.h"

/* Per live realm, in navigable.h's order: how many members' deltas name it, and the stamps that keep one member,
   and one segment's answer, from counting it twice. */
typedef struct {
    int         holders;
    long        member;     /* the member last counted, as its index plus one */
    const void *memo;       /* the segment answer it was last appended to */
    bool        rooted;     /* unheld, and some handle has a reference from outside the GC graph */
} RealmTally;
PAGED_DEFINE(RealmTallies, RealmTally)

/* One of a live realm's handles — its global object (the Window), its WindowProxy, its Document object or its
   Object.prototype — chained in a hash table by address. A delta naming any of them keeps the realm reachable. */
typedef struct RealmHandle {
    const void         *obj;
    int                 realm;     /* -1 for a WindowProxy two live realms list */
    int                 which;     /* its index in the realm's four handles */
    long                from_gc;   /* edges some GC object's mark reports naming it */
    struct RealmHandle *next;
} RealmHandle;
PAGED_DEFINE(RealmHandles, RealmHandle)
BUCKETS_DEFINE(RealmHandleBuckets, RealmHandle, reclaim_calloc)

/* One frozen segment's answer: the realms its entries name, each once, in chunks. Segments are shared by
   families, so each is walked once per census and its realms are counted for every member that stands on it. */
#define SEG_REALMS 29
typedef struct SegRealms {
    struct SegRealms *next;
    int               n;
    int               realm[SEG_REALMS];
} SegRealms;
typedef struct SegMemo {
    const void     *seg;
    struct SegMemo *next;     /* its chain in the walk's table */
    SegRealms      *realms;   /* the newest chunk first */
} SegMemo;
BUCKETS_DEFINE(SegMemoBuckets, SegMemo, reclaim_calloc)

typedef struct {
    int                n;          /* live realms listed */
    RealmTallies       tally;
    RealmHandles       handles;    /* `n_handles` made */
    long               n_handles;
    RealmHandleBuckets by_obj;
    SegMemoBuckets     memo;       /* a power of two at or above the live segment count */
    long               member;     /* the member being walked, as its index plus one */
    SegMemo           *cur;        /* the answer of the segment being walked, NULL for the head */
    const void        *cur_seg;
    bool               refused;    /* an allocation was refused, so the census is absent */
} HolderWalk;

static size_t ptr_hash(const void *p, size_t cap) {
    return (size_t)(((uint64_t)(uintptr_t)p >> 4) * 0x9E3779B97F4A7C15ull >> 32) & (cap - 1);
}

/* The handle `p` is, or NULL. */
static RealmHandle *handle_of(const HolderWalk *w, const void *p) {
    for (RealmHandle *h = *RealmHandleBuckets_at(&w->by_obj, ptr_hash(p, w->by_obj.cap)); h; h = h->next)
        if (h->obj == p) return h;
    return NULL;
}

static SegMemo **memo_head(HolderWalk *w, const void *seg) {
    return SegMemoBuckets_at(&w->memo, ptr_hash(seg, w->memo.cap));
}

/* Realm `r` is named by the member being walked: counted once per member. */
static void tally_member(HolderWalk *w, int r) {
    RealmTally *t = RealmTallies_at(&w->tally, (size_t)r);
    if (t->member != w->member) {
        t->member = w->member;
        t->holders++;
    }
}

static bool holder_enter(const void *seg, void *arg) {
    HolderWalk *w = arg;
    SegMemo **head, *m;

    if (w->refused) return false;
    head = memo_head(w, seg);
    for (m = *head; m; m = m->next)
        if (m->seg == seg) {
            for (SegRealms *c = m->realms; c; c = c->next)
                for (int i = 0; i < c->n; i++) tally_member(w, c->realm[i]);
            return false;
        }
    m = reclaim_calloc(1, sizeof *m);
    if (m == NULL) {
        /* Refused: the census answers absent (see realm_holders.h), so the rest of this walk records nothing. */
        w->refused = true;
        return false;
    }
    m->seg = seg;
    m->next = *head;
    *head = m;
    w->cur = m;
    w->cur_seg = seg;
    return true;
}

/* The realm an object names: one of its handles, or the first realm whose Object.prototype is on the object's
   prototype chain, read through the stored links (JS_GetPrototypeSlot), which run no page code. -1 for none. */
static int realm_of_object(const HolderWalk *w, JSValueConst v) {
    JSContext *ctx = navigable_realm_at(0);
    JSValue p = JS_DupValue(ctx, v);
    RealmHandle *h = NULL;

    while (JS_IsObject(p) && (h = handle_of(w, JS_VALUE_GET_PTR(p))) == NULL) {
        JSValue next = JS_GetPrototypeSlot(ctx, p);
        JS_FreeValue(ctx, p);
        p = next;
    }
    JS_FreeValue(ctx, p);
    return h ? h->realm : -1;
}

static void holder_visit(const void *seg, JSValueConst v, void *arg) {
    HolderWalk *w = arg;
    int r;
    RealmTally *t;

    if (w->refused) return;
    r = realm_of_object(w, v);
    if (r < 0) return;
    DCHECK(seg == NULL || seg == w->cur_seg,
           "the delta walk visited a frozen segment's value without entering that segment first, so its realm "
           "would be credited to the wrong segment's answer");
    tally_member(w, r);
    t = RealmTallies_at(&w->tally, (size_t)r);
    if (seg == NULL || t->memo == w->cur) return;
    if (w->cur->realms == NULL || w->cur->realms->n == SEG_REALMS) {
        SegRealms *c = reclaim_calloc(1, sizeof *c);
        if (c == NULL) { w->refused = true; return; }
        c->next = w->cur->realms;
        w->cur->realms = c;
    }
    w->cur->realms->realm[w->cur->realms->n++] = r;
    t->memo = w->cur;
}

/* JS_GCEdgesEach's visitor: an edge naming a handle of a realm no member's delta names. */
static void holder_edge(void *arg, const void *target) {
    HolderWalk *w = arg;
    RealmHandle *h = handle_of(w, target);

    if (h != NULL && h->realm >= 0 && RealmTallies_at(&w->tally, (size_t)h->realm)->holders == 0) h->from_gc++;
}

#if APICLIENT_DEV
static bool g_root_path_dumped;   /* a @REALMROOT chain was printed */
static int  g_root_path_owed = -1;   /* the unheld realm whose chain is printed after the composition, or -1 */
#endif

/* `unheld` receives the first unheld realm that is not condemned, or -1. */
static bool holders_census(RealmHolders *out, int *unheld) {
    HolderWalk w;
    long segs = 0, entries = 0, sum = 0;
    int lo = -1, hi = -1, none = 0, rooted = 0;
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
    w.tally = (RealmTallies){ PAGED_INIT(RealmTally, reclaim_calloc) };
    w.handles = (RealmHandles){ PAGED_INIT(RealmHandle, reclaim_calloc) };
    cow_chain_stats(&segs, &entries);
    {
        size_t cap = 16, hcap = 16;
        while (cap < (size_t)segs) cap *= 2;
        while (hcap < (size_t)w.n * 4) hcap *= 2;
        if (!SegMemoBuckets_make(&w.memo, cap) || !RealmHandleBuckets_make(&w.by_obj, hcap) ||
            !RealmTallies_grow(&w.tally, (size_t)w.n) || !RealmHandles_grow(&w.handles, (size_t)w.n * 4))
            w.refused = true;
    }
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
        for (int k = 0; k < 4; k++) {
            RealmHandle *h, **head;

            if (!JS_IsObject(handles[k])) continue;   /* a realm with no browsing context has no proxy */
            /* A destroyed navigable's proxy names its realm no longer (window_proxy_set_destroyed releases both
               the Window and the realm borrow), so holding it is not holding the realm. */
            if (k == 1 && window_proxy_destroyed(proxy)) continue;
            if ((h = handle_of(&w, JS_VALUE_GET_PTR(handles[k]))) != NULL) {
                /* A navigable has one WindowProxy and a realm per timeline that loaded its document, so its proxy
                   is every such realm's and names none of them: a delta holds a timeline's realm through the
                   Window its captured proxy record saves. Every other handle is its own realm's. */
                DCHECKF(h->realm == i || (k == 1 && h->which == 1),
                        "one object is handle %d of live realm %d and handle %d of live realm %d", h->which, h->realm,
                        k, i);
                if (h->realm != i) h->realm = -1;
                continue;
            }
            h = RealmHandles_at(&w.handles, (size_t)w.n_handles++);
            h->obj = JS_VALUE_GET_PTR(handles[k]);
            h->realm = i;
            h->which = k;
            head = RealmHandleBuckets_at(&w.by_obj, ptr_hash(h->obj, w.by_obj.cap));
            h->next = *head;
            *head = h;
        }
        JS_FreeValue(realm, g);   /* the realm holds its own global and its protos; the pointers are good while */
        JS_FreeValue(realm, objproto);   /* the realm is */
    }

    for (int f = 0; f < flow_count() && !w.refused; f++) {
        Flow *fl = flow_at(f);
        if (fl->delta == NULL) continue;
        w.member = f + 1;
        w.cur = NULL;
        w.cur_seg = NULL;
        cow_delta_objects(fl->delta, holder_enter, holder_visit, &w);
    }
    for (int r = 0; r < w.n && !w.refused; r++) {
        const int held = RealmTallies_at(&w.tally, (size_t)r)->holders;
        if (lo < 0 || held < lo) lo = held;
        if (held > hi) hi = held;
        sum += held;
        if (held == 0) none++;
    }
    /* The unheld realms' handles: how many of their references come from outside the GC graph. With no delta
       naming the realm, such a reference is a C record or a host static rooting it, which no collection frees. */
    if (!w.refused && none > 0) {
        JS_GCEdgesEach(JS_GetRuntime(navigable_realm_at(0)), holder_edge, &w);
        for (long k = 0; k < w.n_handles; k++) {
            const RealmHandle *h = RealmHandles_at(&w.handles, (size_t)k);
            RealmTally *t;
            long ext;

            if (h->realm < 0) continue;
            t = RealmTallies_at(&w.tally, (size_t)h->realm);
            if (t->holders != 0) continue;
            ext = JS_ValueRefCount(JS_MKPTR(JS_TAG_OBJECT, (void *)h->obj)) - h->from_gc;
            DCHECKF(ext >= 0, "a handle of an unheld realm reads %ld references from GC edges, above its count",
                    h->from_gc);
            outside += ext;
            if (ext > 0 && !t->rooted) { t->rooted = true; rooted++; }
        }
    }
    if (!w.refused && none > 0)
        for (int r = 0; r < w.n && *unheld < 0; r++)
            if (RealmTallies_at(&w.tally, (size_t)r)->holders == 0 && !JS_GCCondemnedRealm(navigable_realm_at(r)))
                *unheld = r;
out:
    for (size_t i = 0; i < w.memo.cap; i++)
        for (SegMemo *m = *SegMemoBuckets_at(&w.memo, i), *next; m; m = next) {
            next = m->next;
            for (SegRealms *c = m->realms, *cn; c; c = cn) {
                cn = c->next;
                free(c);
            }
            free(m);
        }
    SegMemoBuckets_free(&w.memo);
    RealmHandleBuckets_free(&w.by_obj);
    RealmHandles_free(&w.handles);
    RealmTallies_free(&w.tally);
    if (w.refused) return false;
    out->min = lo;
    out->max = hi;
    out->total = sum;
    out->unheld = none;
    out->unheld_rooted = rooted;
    out->unheld_outside = outside;
    return true;
}

/* See realm_holders.h. */
bool realm_holders_census(RealmHolders *out) {
    int unheld = -1;
    const size_t outer = c_alloc_block_watch_open();
    const bool ok = holders_census(out, &unheld);
    const size_t block = c_alloc_block_watch_take(outer);

    DCHECKF(block <= BUCKET_PAGE_BYTES,
            "the realm-holder census over %d live realms asked the allocator for one block of %zu bytes — a block "
            "sized by the realms or the segments; page the structure", navigable_realm_count(), block);
#if APICLIENT_DEV
    if (unheld >= 0 && !g_root_path_dumped) g_root_path_owed = unheld;
#endif
    return ok;
}

#if APICLIENT_DEV
/* See realm_holders.h. */
void realm_holders_root_path_dump(void) {
    const int unheld = g_root_path_owed;

    g_root_path_owed = -1;
    if (unheld < 0 || g_root_path_dumped || unheld >= navigable_realm_count()) return;
    g_root_path_dumped = JS_GCDumpRootPath(JS_GetRuntime(navigable_realm_at(unheld)), navigable_realm_at(unheld));
}
#endif
