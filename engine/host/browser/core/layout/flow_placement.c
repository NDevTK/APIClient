/* What a layout job knows about a box's placement, held in storage the job owns — see
   core/layout/flow_placement.h for why the walk reports rather than the caller remembers, and
   core/layout/layout_job.h for what keeps a record valid. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/css/css_length.h"
#include "core/layout/flow_placement.h"
#include "core/layout/flow_position.h"   /* FlowPoint — the second fact a pass holds about a box */
#include "core/layout/layout_cost.h"
#include "core/layout/layout_job.h"   /* the record of the job whose activation holds the thread */
#include "core/timing/thread_work.h"   /* a closed stack's boxes are appended again only in a residency span */
#include "solver/static_guard.h"   /* STATIC_INSTRUMENT, STATIC_ACTIVATION */
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

/* The facts a record holds about a box, one row each: its name, its type and the header entry that states it. A box
   holds the facts that were written for it and pays for no other, since a job holds an entry per box of the
   document and most facts are about few boxes (a float, a table, a run beside a block). The writers are different
   components at different moments, so any fact can be the first a box is given. */
typedef struct {
    FlowPoint                at;
    const lxb_dom_element_t *cb;   /* the containing block of CSS 2.1 §10.1's second case, NULL on every other arm */
} FpOrigin;

/* `v` is owned. `closed` is the stack having answered, and until then `by` the sizing context it is laid out in; `again`
   counts the boxes a re-derivation of the closed stack (layout_job_shed's residency span) has appended again, each asserted
   equal to the one recorded. */
typedef struct {
    BlockFlowAnonBox *v;
    size_t            n, cap, again;
    SizingContext     by;
    bool              closed;
} FpAnon;

/* `v` is owned; `closed` is the search having ended. */
typedef struct {
    lxb_dom_element_t **v;
    size_t              n, cap;
    bool                closed;
} FpFloats;

typedef lxb_dom_node_t *FpNode;

/* `at` is the last member whose style was asked, under the styles of the record's restyle `restyles`. */
typedef struct {
    BoxTreeChild at;
    uint32_t     restyles;
} FpStyleAsk;

#define FP_FACTS(X)                                                                                              \
    X(top, CssPx) X(origin, FpOrigin) X(bfc_entry, FlowBfcEntry) X(bfc_top, CssPx)                               \
    X(children_style, FpStyleAsk) X(inline_context, bool) X(inline_scan, BlockFlowInlineScan)                  \
    X(anon, FpAnon) X(run_first, FlowRunStart) X(run_after, FlowRunStart) X(run_top_first, CssPx)                \
    X(run_top_after, CssPx) X(table_box, CssPx) X(anon_table, CssPx) X(floats, FpFloats)                         \
    X(float_scan, FpNode) X(float_box, FlowFloatBox) X(float_avoid, FlowFloatAvoid)

typedef enum {
#define X(name, type) FP_##name,
    FP_FACTS(X)
#undef X
    FP_KINDS
} FpKind;

/* What follows a fact: the node of the answer whose computation wrote it (core/layout/layout_cost.h), which a reader's answer
   is computed from, and what that computation had asked of the sizing context (core/layout/sizing_context.h). */
typedef struct {
    LayoutCostNode cost;
    SizingReads    reads;
} FpFrom;
#define FP_SIZE(type) ((sizeof(type) + sizeof(FpFrom) + FP_FACT_ALIGN - 1) / FP_FACT_ALIGN * FP_FACT_ALIGN)
#define FP_FACT_ALIGN ((size_t)8)

static const uint16_t fp_size[FP_KINDS] = {
#define X(name, type) FP_SIZE(type),
    FP_FACTS(X)
#undef X
};

#define X(name, type) \
    _Static_assert(_Alignof(type) <= FP_FACT_ALIGN, "a placement fact needs more alignment than its entry gives");
FP_FACTS(X)
#undef X

/* One box's facts: `has` is the set of kinds present, and `v` holds them in the order of FpKind. */
typedef struct {
    uint32_t has;
    uint32_t bytes;   /* of `v` */
    uint64_t v[];
} FpEntry;
_Static_assert(FP_KINDS <= 32, "FpEntry.has is one bit per kind of fact");

/* One table slot: the key, and its entry, owned by the record. A box has a slot, numbered `v` from 0, for as many ways as a
   position of it was found in different sizing contexts; the facts no context decides are in the first. `el` NULL is empty;
   nothing is removed, so there are no tombstones. */
typedef struct FpSlot {
    const lxb_dom_element_t *el;
    unsigned                 v;
    FpEntry                 *e;
} FpSlot;

STATIC_INSTRUMENT static long long g_asks;
STATIC_INSTRUMENT static long long g_served;
STATIC_INSTRUMENT static long long g_walks;
STATIC_INSTRUMENT static long long g_placements;
STATIC_INSTRUMENT static long long g_origin_asks;
STATIC_INSTRUMENT static long long g_origin_served;
STATIC_INSTRUMENT static long long g_origin_derived;
STATIC_INSTRUMENT static long long g_anon_asks;
STATIC_INSTRUMENT static long long g_anon_served;
STATIC_INSTRUMENT static long long g_anon_derived;

/* THE ONE INITIAL CAPACITY, AND IT IS NOT A BOUND ON ANYTHING. §NO BOUNDS forbids deciding that work will not
   happen; this decides only how many placements fit before the table is rebuilt at twice the size, which is a
   question about when a `realloc` runs and never about which boxes get recorded. A document with more boxes
   than this gets a bigger table, without limit, exactly as it gets a bigger DOM. */
#define FP_CAP0 ((size_t)64)

/* A POINTER'S SLOT. The key is an ADDRESS, whose low bits are all alignment, so the mix is what stops an
   arena's evenly-spaced nodes from probing one cluster. This is splitmix64's finalizer, used for the property
   it is chosen for everywhere else: every input bit reaches every output bit. */
static size_t fp_slot(const lxb_dom_element_t *el, unsigned v, size_t cap)
{
    uint64_t h = (uint64_t)(uintptr_t)el + v;

    h ^= h >> 30; h *= 0xbf58476d1ce4e5b9ULL;
    h ^= h >> 27; h *= 0x94d049bb133111ebULL;
    h ^= h >> 31;
    return (size_t)h & (cap - 1);
}

/* THE PROBE, SHARED BY THE READ AND THE WRITE so that a key can never be looked up one way and stored another.
   Answers the slot the key occupies, or the first empty slot at which it would be inserted. */
static size_t fp_probe(FpSlot *tab, size_t cap, const lxb_dom_element_t *el, unsigned v)
{
    size_t i = fp_slot(el, v, cap);

    while (tab[i].el != NULL && (tab[i].el != el || tab[i].v != v)) i = (i + 1) & (cap - 1);
    return i;
}

static void fp_grow(FlowPlacementRecord *r)
{
    size_t cap = r->cap ? r->cap * 2 : FP_CAP0, i;
    LayoutJobCommit commit;
    FpSlot *tab;

    layout_job_commit_begin(&commit, NULL, NULL);
    tab = lexbor_calloc(cap, sizeof *tab);
    CHECK(tab != NULL, "flow-placement-oom: CSS 2.1 §9.4.1's placement record could not be grown. A dropped "
                       "position is not a slower answer, it is a box placed against a stack this pass has "
                       "already reported differently");
    for (i = 0; i < r->cap; i++)
        if (r->tab[i].el != NULL) tab[fp_probe(tab, cap, r->tab[i].el, r->tab[i].v)] = r->tab[i];
    free(r->tab);
    r->tab = tab;
    r->cap = cap;
    layout_job_commit_end(&commit);
}

/* Slot `v` of `el`, inserted when absent (its entry NULL until its first fact); NULL when no record is held. */
static FpSlot *fp_slot_for_write(const lxb_dom_element_t *el, unsigned v)
{
    FlowPlacementRecord *r = layout_job_placement();
    size_t i;

    if (r == NULL) return NULL;
    if (r->used * 2 >= r->cap) fp_grow(r);
    i = fp_probe(r->tab, r->cap, el, v);
    if (r->tab[i].el == NULL) {
        r->tab[i].el = el;
        r->tab[i].v = v;
        r->used++;
    }
    return &r->tab[i];
}

/* Where fact `k` of an entry begins, or would. */
static size_t fp_offset(const FpEntry *e, FpKind k)
{
    size_t at = 0;
    uint32_t below;

    for (below = e->has & ((UINT32_C(1) << k) - 1); below != 0; below &= below - 1) at += fp_size[__builtin_ctz(below)];
    return at;
}

static bool fp_has(const FpEntry *e, FpKind k) { return e != NULL && (e->has >> k & 1) != 0; }

static const void *fp_fact(const FpEntry *e, FpKind k)
{
    return fp_has(e, k) ? (const unsigned char *)e->v + fp_offset(e, k) : NULL;
}

static FpFrom *fp_from(const void *fact, FpKind k)
{
    return (FpFrom *)((unsigned char *)fact + fp_size[k] - sizeof(FpFrom));
}

/* The facts of the box tree's structure, which no sizing context decides. Every other fact is a position or an extent. */
#define FP_STRUCTURE (UINT32_C(1) << FP_children_style | UINT32_C(1) << FP_inline_context | UINT32_C(1) << FP_inline_scan | \
                      UINT32_C(1) << FP_floats | UINT32_C(1) << FP_float_scan)

/* Whether `a` is what a reader of a container's anonymous boxes, or the stack that `writes` them, finds in the current
   context. A stack being laid out has its boxes in no context but its own, and lays them out beside a closed list; a residency
   span lays the closed one out again. */
static bool fp_anon_is(const FpAnon *a, SizingReads reads, bool writes)
{
    if (!a->closed) return writes && a->by == layout_job_sizing_contexts()->current;
    return (!writes || thread_work_residency_open()) && sizing_reads_hold(reads);
}

/* Fact `k` of `el` as the current context finds it, or NULL, with `*v` the first slot that holds none of the kind. */
static void *fp_fact_find(const lxb_dom_element_t *el, FpKind k, bool writes, unsigned *v)
{
    const FlowPlacementRecord *r = layout_job_placement();
    bool free_slot = false;

    *v = 0;
    for (unsigned at = 0; r != NULL && r->cap != 0; at++) {
        const FpSlot *slot = &r->tab[fp_probe(r->tab, r->cap, el, at)];
        void *fact;

        if (slot->el == NULL) {
            if (!free_slot) *v = at;
            return NULL;
        }
        fact = (void *)fp_fact(slot->e, k);
        if (fact == NULL) {
            if (!free_slot) *v = at;
            free_slot = true;
            if (FP_STRUCTURE >> k & 1) return NULL;
            continue;
        }
        if (k == FP_anon ? fp_anon_is(fact, fp_from(fact, k)->reads, writes) : sizing_reads_hold(fp_from(fact, k)->reads))
            return fact;
    }
    return NULL;
}

/* Fact `k` of `el` in the current context, zeroed when this write is its first there (`*had` false); NULL when no record is
   held. The pointer is the caller's until the next fact written for the box, which moves the entry. */
static void *fp_fact_for_write(const lxb_dom_element_t *el, FpKind k, bool *had)
{
    LayoutJobCommit commit;
    FpSlot *slot;
    FpEntry *e;
    size_t at, was;
    unsigned v;
    void *fact;

    *had = false;
    if (layout_job_placement() == NULL) return NULL;
    fact = fp_fact_find(el, k, true, &v);
    *had = fact != NULL;
    if (*had) return fact;
    slot = fp_slot_for_write(el, v);
    was = slot->e != NULL ? slot->e->bytes : 0;
    layout_job_commit_begin(&commit, NULL, NULL);
    e = lexbor_realloc(slot->e, sizeof *e + was + fp_size[k]);
    CHECK(e != NULL, "flow-placement-oom: one box's placement fact could not be recorded");
    if (slot->e == NULL) e->has = 0;
    slot->e = e;
    layout_job_commit_end(&commit);
    at = fp_offset(e, k);
    memmove((unsigned char *)e->v + at + fp_size[k], (unsigned char *)e->v + at, was - at);
    memset((unsigned char *)e->v + at, 0, fp_size[k]);
    e->has |= UINT32_C(1) << k;
    e->bytes = (uint32_t)(was + fp_size[k]);
    fact = (unsigned char *)e->v + at;
    *fp_from(fact, k) = (FpFrom){ layout_cost_scope(), FP_STRUCTURE >> k & 1 ? 0 : sizing_reads_now() };
    return fact;
}

/* `fp_<fact>` reads a fact of an entry, NULL when it is absent; `fp_<fact>_for_write` is fp_fact_for_write. */
#define X(name, type)                                                                          \
    static inline const type *fp_##name(const FpEntry *e) { return fp_fact(e, FP_##name); }    \
    static inline type *fp_##name##_for_write(const lxb_dom_element_t *el, bool *had)          \
    {                                                                                          \
        return fp_fact_for_write(el, FP_##name, had);                                          \
    }
FP_FACTS(X)
#undef X

/* The entry of the box tree's structure (FP_STRUCTURE) `el` holds, or NULL. */
static const FpEntry *fp_entry_peek(const lxb_dom_element_t *el)
{
    const FlowPlacementRecord *r = layout_job_placement();
    size_t i;

    if (r == NULL || r->cap == 0) return NULL;
    i = fp_probe(r->tab, r->cap, el, 0);
    return r->tab[i].el == NULL ? NULL : r->tab[i].e;
}

/* Fact `k` of `el`, a position or an extent, as the current context finds it, or NULL. */
static const void *fp_fact_read(const lxb_dom_element_t *el, FpKind k)
{
    unsigned v;
    const void *fact = fp_fact_find(el, k, false, &v);

    if (fact == NULL) return NULL;
    sizing_reads_read(fp_from(fact, k)->reads);
    layout_cost_read(fp_from(fact, k)->cost);
    return fact;
}

void flow_placement_record_release(FlowPlacementRecord *r)
{
    size_t i;

    for (i = 0; i < r->cap; i++) {
        const FpEntry *e = r->tab[i].e;

        if (e == NULL) continue;
        if (fp_anon(e) != NULL) free(fp_anon(e)->v);
        if (fp_floats(e) != NULL) free(fp_floats(e)->v);
        free(r->tab[i].e);
    }
    free(r->tab);
    r->tab = NULL;
    r->cap = 0;
    r->used = 0;
}

void flow_placement_record_restyled(FlowPlacementRecord *r) { r->restyles++; }

size_t flow_placement_record_bytes(const FlowPlacementRecord *r)
{
    size_t i, bytes = r->cap * sizeof *r->tab;

    for (i = 0; i < r->cap; i++) {
        const FpEntry *e = r->tab[i].e;

        if (e == NULL) continue;
        bytes += sizeof *e + e->bytes;
        if (fp_anon(e) != NULL) bytes += fp_anon(e)->cap * sizeof *fp_anon(e)->v;
        if (fp_floats(e) != NULL) bytes += fp_floats(e)->cap * sizeof *fp_floats(e)->v;
    }
    return bytes;
}

bool flow_placement_is_held(void) { return layout_job_placement() != NULL; }

void flow_placement_record(const lxb_dom_element_t *el, CssPx top)
{
    CssPx *was;
    bool had;

    DCHECK(el != NULL, "CSS 2.1 §9.4.1's placement record was handed a position with no box to attach it to. "
                       "§9.2.1.1's anonymous block box is the one thing on that stack with no element, and "
                       "the walk skips it here rather than passing a null: an anonymous box is never asked "
                       "for by element, so a record entry for one could only ever be dead weight");
    was = fp_top_for_write(el, &had);
    if (was == NULL) return;
    /* The same box placed twice in one job is ordinary and must agree: a stack staged mid-step writes that
       step again, and the stack reads computed values and the child list and nothing else. A box may already
       hold an origin and no top: one key, facts written by two components in either order. */
    DCHECKF(!had || layout_example_same(*was, top),
            "CSS 2.1 §9.4.1's walk placed one box at two different tops inside ONE pass: %g then %g. The "
            "walk reads computed values and the child list and nothing else, so two runs of it over one "
            "document answer the same number — which makes this either a document that changed under the "
            "pass (core/layout/flow_placement.h names the three places that is asserted, and one of them "
            "has let something through) or a walk whose `pass` argument moves a position",
            was->px, top.px);
    g_placements++;
    *was = top;
}

/* THE LOOKUP, SHARED BY EVERY READER AND COUNTING NOTHING — see the header for why the census belongs to the
   ASK rather than to the lookup under it. Also where the pass's tree number is checked on the read side, so
   the FIRST served answer after a change is what crashes rather than a picture that is already drawn. */
bool flow_placement_peek(const lxb_dom_element_t *el, CssPx *out)
{
    const CssPx *v;

    DCHECK(el != NULL, "CSS 2.1 §9.4.1's placement record was asked about no box");
    DCHECK(out != NULL, "CSS 2.1 §9.4.1's placement record was asked with nowhere to put the answer");
    v = fp_fact_read(el, FP_top);
    if (v == NULL) return false;
    *out = *v;
    return true;
}

bool flow_placement_origin_peek(const lxb_dom_element_t *el, FlowPoint *out, const lxb_dom_element_t **cb_out)
{
    const FpOrigin *v;

    DCHECK(el != NULL, "CSS 2 §8.1 \"Box dimensions\"' border-box origin record was asked about no box");
    DCHECK(out != NULL, "CSS 2 §8.1 \"Box dimensions\"' border-box origin record was asked with nowhere "
                        "to put the answer");
    v = fp_fact_read(el, FP_origin);
    if (v == NULL) return false;
    *out = v->at;
    if (cb_out != NULL) *cb_out = v->cb;
    return true;
}

void flow_placement_origin_record(const lxb_dom_element_t *el, FlowPoint origin,
                                  const lxb_dom_element_t *derived_from)
{
    FpOrigin *was;
    bool had;

    DCHECK(el != NULL, "CSS 2 §8.1 \"Box dimensions\"' border-box origin record was handed a point with "
                       "no box to attach it to");
    /* The count is taken before the guard: a derivation made with no record held still happened, and
       `origin_derived` counts derivations, not entries. Counting here, once per derivation, is what keeps a
       caller from recording without counting. */
    g_origin_derived++;
    was = fp_origin_for_write(el, &had);
    if (was == NULL) return;
    /* One box's origin computed twice in one pass is unreachable: core/layout/flow_position.c asks this record
       before it computes, so a second computation is a read that missed where a write had landed. The numbers
       are compared rather than the state, because a disagreement is the finding. */
    DCHECKF(!had || (layout_example_same(was->at.x, origin.x) && layout_example_same(was->at.y, origin.y)),
            "CSS 2 §8.1 \"Box dimensions\"' border-box origin was computed twice in one pass for one box and "
            "the two disagree: (%g, %g) then (%g, %g). core/layout/flow_position.c reads this record before it "
            "computes, so a second computation at all means a read missed a key a write had landed — and "
            "two different answers mean the document moved under the pass on an axis its tree version "
            "cannot see",
            was->at.x.px, was->at.y.px, origin.x.px, origin.y.px);
    was->at = origin;
    was->cb = derived_from;
}

bool flow_placement_origin_ask(const lxb_dom_element_t *el, FlowPoint *out, const lxb_dom_element_t **cb_out)
{
    g_origin_asks++;
    if (!flow_placement_origin_peek(el, out, cb_out)) return false;
    g_origin_served++;
    return true;
}

bool flow_placement_anon_peek(const lxb_dom_element_t *el, const BlockFlowAnonBox **v, size_t *n)
{
    const FpAnon *a;

    DCHECK(el != NULL && v != NULL && n != NULL,
           "CSS 2.2 §9.2.1.1's anonymous-box record was asked about no box or with nowhere to answer");
    a = fp_fact_read(el, FP_anon);
    if (a == NULL || !a->closed) return false;
    *v = a->v;
    *n = a->n;
    return true;
}

bool flow_placement_anon_ask(const lxb_dom_element_t *el, const BlockFlowAnonBox **v, size_t *n)
{
    g_anon_asks++;
    if (!flow_placement_anon_peek(el, v, n)) return false;
    g_anon_served++;
    return true;
}

void flow_placement_anon_derived(void) { g_anon_derived++; }

void flow_placement_anon_append(const lxb_dom_element_t *el, BlockFlowAnonBox box)
{
    FpAnon *a;
    bool had;

    DCHECK(el != NULL, "CSS 2.2 §9.2.1.1's anonymous-box record was handed a box with no container");
    a = fp_anon_for_write(el, &had);
    if (a == NULL) return;
    if (!had) a->by = layout_job_sizing_contexts()->current;
    if (a->closed) {
        const BlockFlowAnonBox *was = a->again < a->n ? &a->v[a->again] : NULL;

        DCHECK(thread_work_residency_open(),
               "an anonymous block box was appended to a container whose stack already answered; the stack is "
               "asked once per job, and only a residency span re-derives an answer a shed released");
        DCHECKF(was != NULL && was->run.after == box.run.after && was->run.end == box.run.end &&
                    layout_example_same(was->content_x, box.content_x) &&
                    layout_example_same(was->content_y, box.content_y) && layout_example_same(was->height, box.height),
                "a re-derived stack appended anonymous block box %zu of a container whose stack recorded %zu, "
                "and the two differ; a re-derivation runs the paid body over the same inputs",
                a->again, a->n);
        a->again++;
        return;
    }
    if (a->n == a->cap) {
        size_t cap = a->cap != 0 ? a->cap * 2 : 4;
        LayoutJobCommit commit;
        BlockFlowAnonBox *v;

        layout_job_commit_begin(&commit, NULL, NULL);
        v = lexbor_realloc(a->v, cap * sizeof *v);
        layout_job_commit_end(&commit);
        CHECK(v != NULL, "out of memory recording one container's anonymous block boxes");
        a->v = v;
        a->cap = cap;
    }
    a->v[a->n++] = box;
}

void flow_placement_anon_close(const lxb_dom_element_t *el)
{
    FpAnon *a;
    bool had;

    DCHECK(el != NULL, "CSS 2.2 §9.2.1.1's anonymous-box record was closed for no container");
    a = fp_anon_for_write(el, &had);
    if (a == NULL) return;
    if (a->closed) {
        DCHECKF(thread_work_residency_open() && a->again == a->n,
                "a container's stack answered twice in one job with %zu anonymous block boxes against %zu "
                "recorded; only a residency span re-derives a closed stack, and it lays out the same boxes",
                a->again, a->n);
        a->again = 0;
        return;
    }
    a->closed = true;
    fp_from(a, FP_anon)->reads = sizing_reads_now();
}

static bool fp_same_run(FlowRunStart a, FlowRunStart b)
{
    return layout_example_same(a.pos, b.pos) && layout_example_same(a.run_pos, b.run_pos) &&
           layout_example_same(a.run_neg, b.run_neg) && a.escaping == b.escaping;
}

void flow_placement_run_record(const lxb_dom_element_t *container, const lxb_dom_element_t *after,
                               FlowRunStart s)
{
    FlowRunStart *was;
    bool had;

    DCHECK(container != NULL, "a run start was recorded for no container");
    was = after != NULL ? fp_run_after_for_write(after, &had) : fp_run_first_for_write(container, &had);
    if (was == NULL) return;
    DCHECKF(!had || fp_same_run(*was, s),
            "one run of CSS 2.2 §9.2.1.1 started at two different stack states in one job (position %g then %g); "
            "the stack reads only the tree and the cascade, so a resumed step writes the state it wrote before",
            was->pos.px, s.pos.px);
    *was = s;
}

bool flow_placement_run_peek(const lxb_dom_element_t *container, const lxb_dom_element_t *after,
                             FlowRunStart *out)
{
    const FlowRunStart *v;

    DCHECK(container != NULL && out != NULL, "a run start was asked for no container or with nowhere to put it");
    v = after != NULL ? fp_fact_read(after, FP_run_after) : fp_fact_read(container, FP_run_first);
    if (v == NULL) return false;
    *out = *v;
    return true;
}

void flow_placement_run_top_record(const lxb_dom_element_t *container, const lxb_dom_element_t *after, CssPx top)
{
    CssPx *was;
    bool had;

    DCHECK(container != NULL, "a run's line box top was recorded for no container");
    was = after != NULL ? fp_run_top_after_for_write(after, &had) : fp_run_top_first_for_write(container, &had);
    if (was == NULL) return;
    DCHECKF(!had || layout_example_same(*was, top),
            "one run's line boxes were put at two tops in one job: %g then %g", was->px, top.px);
    *was = top;
}

bool flow_placement_run_top_peek(const lxb_dom_element_t *container, const lxb_dom_element_t *after, CssPx *out)
{
    const CssPx *v;

    DCHECK(container != NULL && out != NULL, "a run's line box top was asked for no container or nowhere");
    v = after != NULL ? fp_fact_read(after, FP_run_top_after) : fp_fact_read(container, FP_run_top_first);
    if (v == NULL) return false;
    *out = *v;
    return true;
}

void flow_placement_table_box_record(const lxb_dom_element_t *table, CssPx top)
{
    CssPx *was;
    bool had;

    DCHECK(table != NULL, "a table box position was recorded for no table");
    was = fp_table_box_for_write(table, &had);
    if (was == NULL) return;
    DCHECKF(!had || layout_example_same(*was, top),
            "a table box was placed at two tops on its wrapper's stack in one job: %g then %g",
            was->px, top.px);
    *was = top;
}

/* The key of anonymous table `table`: its run's first part, an element (a cell or a proper table child). */
static const lxb_dom_element_t *fp_anon_table_key(TableRef table)
{
    DCHECK(table.element == NULL && table.first != NULL && table.first->type == LXB_DOM_NODE_TYPE_ELEMENT,
           "an anonymous table's placement was keyed by a table box an element generates, or by a run whose "
           "first part is not an element");
    return lxb_dom_interface_element(table.first);
}

void flow_placement_anon_table_record(TableRef table, CssPx top)
{
    bool had;
    CssPx *was = fp_anon_table_for_write(fp_anon_table_key(table), &had);

    if (was == NULL) return;
    DCHECKF(!had || layout_example_same(*was, top),
            "an anonymous table was placed at two tops on its container's stack in one job: %g then %g",
            was->px, top.px);
    *was = top;
}

void flow_placement_floats_append(const lxb_dom_element_t *root, lxb_dom_element_t *f)
{
    FpFloats *l;
    bool had;

    DCHECK(root != NULL && f != NULL, "a context's float was recorded for no context root or no float");
    l = fp_floats_for_write(root, &had);
    if (l == NULL) return;
    DCHECK(!l->closed, "a float was appended to a context whose list was already closed");
    if (l->n == l->cap) {
        size_t cap = l->cap != 0 ? l->cap * 2 : 4;
        LayoutJobCommit commit;
        lxb_dom_element_t **v;

        layout_job_commit_begin(&commit, NULL, NULL);
        v = lexbor_realloc(l->v, cap * sizeof *v);
        layout_job_commit_end(&commit);
        CHECK(v != NULL, "out of memory recording one block formatting context's floats");
        l->v = v;
        l->cap = cap;
    }
    l->v[l->n++] = f;
}

void flow_placement_floats_close(const lxb_dom_element_t *root)
{
    FpFloats *l;
    bool had;

    DCHECK(root != NULL, "a context's float list was closed for no context root");
    l = fp_floats_for_write(root, &had);
    if (l == NULL) return;
    l->closed = true;
}

bool flow_placement_floats_peek(const lxb_dom_element_t *root, lxb_dom_element_t *const **v, size_t *n)
{
    const FpFloats *l;

    DCHECK(root != NULL && v != NULL && n != NULL, "a context's floats were asked for no root or nowhere");
    l = fp_floats(fp_entry_peek(root));
    if (l == NULL || !l->closed) return false;
    *v = l->v;
    *n = l->n;
    return true;
}

void flow_placement_float_box_record(const lxb_dom_element_t *f, FlowFloatBox b)
{
    FlowFloatBox *was;
    bool had;

    DCHECK(f != NULL, "a float's placement was recorded for no float");
    was = fp_float_box_for_write(f, &had);
    if (was == NULL) return;
    DCHECK(!had || (layout_example_same(was->left, b.left) && layout_example_same(was->top, b.top)),
           "one float was placed at two positions in one job; §9.5.1 reads only earlier boxes");
    *was = b;
}

bool flow_placement_float_box_peek(const lxb_dom_element_t *f, FlowFloatBox *out)
{
    const FlowFloatBox *v;

    DCHECK(f != NULL && out != NULL, "a float's placement was asked for no float or with nowhere to put it");
    v = fp_fact_read(f, FP_float_box);
    if (v == NULL) return false;
    *out = *v;
    return true;
}

void flow_placement_bfc_entry_record(const lxb_dom_element_t *el, FlowBfcEntry b)
{
    FlowBfcEntry *was;
    bool had;

    DCHECK(el != NULL, "a box's place in its formatting context was recorded for no box");
    was = fp_bfc_entry_for_write(el, &had);
    if (was == NULL) return;
    DCHECKF(!had || (layout_example_same(was->base, b.base) && layout_example_same(was->run_pos, b.run_pos) &&
                      layout_example_same(was->run_neg, b.run_neg) && was->cleared == b.cleared),
            "one box was put at two places in its formatting context in one job: base %g then %g",
            was->base.px, b.base.px);
    *was = b;
}

bool flow_placement_bfc_entry_peek(const lxb_dom_element_t *el, FlowBfcEntry *out)
{
    const FlowBfcEntry *v;

    DCHECK(el != NULL && out != NULL, "a box's place in its formatting context was asked for no box or nowhere");
    v = fp_fact_read(el, FP_bfc_entry);
    if (v == NULL) return false;
    *out = *v;
    return true;
}

void flow_placement_bfc_frame_record(const lxb_dom_element_t *el, CssPx top)
{
    CssPx *was;
    bool had;

    DCHECK(el != NULL, "a box's content edge in its formatting context was recorded for no box");
    was = fp_bfc_top_for_write(el, &had);
    if (was == NULL) return;
    DCHECKF(!had || layout_example_same(*was, top),
            "one box's top content edge was put at two places in its formatting context in one job: %g then %g",
            was->px, top.px);
    *was = top;
}

bool flow_placement_bfc_frame_peek(const lxb_dom_element_t *el, CssPx *top)
{
    const CssPx *v;

    DCHECK(el != NULL && top != NULL, "a box's content edge in its formatting context was asked for no box or nowhere");
    v = fp_fact_read(el, FP_bfc_top);
    if (v == NULL) return false;
    *top = *v;
    return true;
}

void flow_placement_float_avoid_record(const lxb_dom_element_t *el, FlowFloatAvoid a)
{
    FlowFloatAvoid *was;
    bool had;

    DCHECK(el != NULL, "a box's placement beside floats was recorded for no box");
    was = fp_float_avoid_for_write(el, &had);
    if (was == NULL) return;
    DCHECKF(!had || (layout_example_same(was->left, a.left) && layout_example_same(was->width, a.width)),
            "one box was placed beside floats at two places in one job: left %g then %g", was->left.px,
            a.left.px);
    *was = a;
}

bool flow_placement_float_avoid_peek(const lxb_dom_element_t *el, FlowFloatAvoid *out)
{
    const FlowFloatAvoid *v;

    DCHECK(el != NULL && out != NULL, "a box's placement beside floats was asked for no box or nowhere");
    v = fp_fact_read(el, FP_float_avoid);
    if (v == NULL) return false;
    *out = *v;
    return true;
}

void flow_placement_float_scan_hold(const lxb_dom_element_t *root, lxb_dom_node_t *next)
{
    lxb_dom_node_t **at;
    bool had;

    DCHECK(root != NULL && next != NULL, "a float search's place was held for no context or no node");
    at = fp_float_scan_for_write(root, &had);
    CHECK(at != NULL, "a float search stopped with no placement record to hold its place; it stops only under a "
                      "resting drive, whose job holds one");
    DCHECK(fp_floats(fp_entry_peek(root)) == NULL || !fp_floats(fp_entry_peek(root))->closed,
           "a float search held its place after its context's answer was recorded");
    *at = next;
}

bool flow_placement_float_scan_peek(const lxb_dom_element_t *root, lxb_dom_node_t **out)
{
    lxb_dom_node_t *const *v;

    DCHECK(root != NULL && out != NULL, "a float search's place was asked for no context or nowhere to put it");
    v = fp_float_scan(fp_entry_peek(root));
    if (v == NULL) return false;
    *out = *v;
    return true;
}

void flow_placement_inline_scan_hold(const lxb_dom_element_t *el, const BlockFlowInlineScan *at)
{
    BlockFlowInlineScan *v;
    bool had;

    DCHECK(el != NULL && at != NULL, "an inline formatting context scan's place was held for no container");
    v = fp_inline_scan_for_write(el, &had);
    CHECK(v != NULL, "an inline formatting context scan stopped with no placement record to hold its place; it "
                     "stops only under a resting drive, whose job holds one");
    DCHECK(fp_inline_context(fp_entry_peek(el)) == NULL,
           "an inline formatting context scan held its place after its container's answer was recorded");
    *v = *at;
}

bool flow_placement_inline_scan_peek(const lxb_dom_element_t *el, BlockFlowInlineScan *out)
{
    const BlockFlowInlineScan *v;

    DCHECK(el != NULL && out != NULL, "an inline formatting context scan's place was asked for no container or "
                                      "nowhere to put it");
    if (fp_inline_context(fp_entry_peek(el)) != NULL) return false;   /* the answer ends the hold */
    v = fp_inline_scan(fp_entry_peek(el));
    if (v == NULL) return false;
    *out = *v;
    return true;
}

void flow_placement_inline_context_record(const lxb_dom_element_t *el, bool establishes)
{
    bool *was, had;

    DCHECK(el != NULL, "the inline formatting context condition was recorded for no container");
    was = fp_inline_context_for_write(el, &had);
    CHECK(was != NULL, "the inline formatting context condition was answered with no placement record held; every "
                       "computed-value read it made needs the job that holds one");
    DCHECKF(!had || *was == establishes,
            "one container's inline formatting context condition was answered both ways in one job (%d then %d)",
            (int)*was, (int)establishes);
    *was = establishes;
}

bool flow_placement_inline_context_peek(const lxb_dom_element_t *el, bool *out)
{
    const bool *v;

    DCHECK(el != NULL && out != NULL,
           "the inline formatting context condition was asked for no container or nowhere to answer");
    v = fp_inline_context(fp_entry_peek(el));
    if (v == NULL) return false;
    *out = *v;
    return true;
}

void flow_placement_children_style_hold(const lxb_dom_element_t *box, BoxTreeChild asked)
{
    const FlowPlacementRecord *r = layout_job_placement();
    FpStyleAsk *was;
    bool had;

    DCHECK(box != NULL, "a children style ask's place was held for no box");
    was = fp_children_style_for_write(box, &had);
    CHECK(was != NULL, "a children style ask ran under a resting drive with no placement record to hold its place; "
                     "a resting drive's job holds one");
    DCHECK(!had || was->restyles != r->restyles || box_tree_child_exists(was->at),
           "a children style ask held a place after it had asked every child of its box in this job");
    *was = (FpStyleAsk){ asked, r->restyles };
}

bool flow_placement_children_style_peek(const lxb_dom_element_t *box, BoxTreeChild *out)
{
    const FpStyleAsk *v;

    DCHECK(box != NULL && out != NULL, "a children style ask's place was asked for no box or nowhere to put it");
    v = fp_children_style(fp_entry_peek(box));
    if (v == NULL || v->restyles != layout_job_placement()->restyles) return false;
    *out = v->at;
    return true;
}

bool flow_placement_table_box_peek(const lxb_dom_element_t *table, CssPx *out)
{
    const CssPx *v;

    DCHECK(table != NULL && out != NULL, "a table box position was asked for no table or with nowhere to put it");
    v = fp_fact_read(table, FP_table_box);
    if (v == NULL) return false;
    *out = *v;
    return true;
}

bool flow_placement_anon_table_peek(TableRef table, CssPx *out)
{
    const CssPx *v;

    DCHECK(out != NULL, "an anonymous table's position was asked with nowhere to put it");
    v = fp_fact_read(fp_anon_table_key(table), FP_anon_table);
    if (v == NULL) return false;
    *out = *v;
    return true;
}

bool flow_placement_ask(const lxb_dom_element_t *el, CssPx *out)
{
    DCHECK(el != NULL, "CSS 2.1 §9.4.1's placement was asked for with no box");
    DCHECK(out != NULL, "CSS 2.1 §9.4.1's placement was asked for with nowhere to put the answer");
    g_asks++;
    if (!flow_placement_peek(el, out)) return false;
    g_served++;
    return true;
}

void flow_placement_walked(void) { g_walks++; }

void flow_placement_census(FlowPlacementCensus *out)
{
    DCHECK(out != NULL, "the placement census was asked for with nowhere to write it");
    /* THE TWO OUTCOMES WERE COUNTED AT THE SAME EVENT, ASSERTED RATHER THAN LEFT TO A READER. An ask is either
       answered out of the record or pays for §9.4.1's walk, and there is no third arm — so a total that does
       not close is one of the two having been counted somewhere the other is not, which is the defect that
       makes a ratio of them mean nothing while looking exactly like a measurement. */
    DCHECKF(g_asks == g_served + g_walks,
            "CSS 2.1 §9.4.1's placement census does not close: %lld asks against %lld served and %lld walks. "
            "The caller that asks is the caller that reports the walk, immediately, on the one arm where the "
            "record did not answer — so a gap is a return between the two, and the ratio a reader takes off "
            "these rows would be a share of a denominator that is not the population",
            g_asks, g_served, g_walks);
    /* AND THE ORIGIN PAIR, WHOSE SHORTFALL IS A DERIVATION AND NOT A WALK, which is why it is named `derived`
       and not `walks`: a missed origin ask runs CSS 2 §10.1's own step for that box — one equation over its
       containing block's recorded point — and the RECURSION it used to pay is what the record removes. The
       two close the same way the pair above does and for the same reason. */
    DCHECKF(g_origin_asks == g_origin_served + g_origin_derived,
            "CSS 2 §8.1 \"Box dimensions\"' border-box origin census does not close: %lld asks against %lld "
            "served and %lld "
            "derived. Every ask is answered out of this record or derives the point and records it, with no "
            "third arm — so a gap is a return between the ask and the record, and the share a reader takes "
            "off these rows would be over a denominator that is not the population",
            g_origin_asks, g_origin_served, g_origin_derived);
    out->asks = g_asks;
    out->served = g_served;
    out->walks = g_walks;
    out->placements = g_placements;
    out->origin_asks = g_origin_asks;
    out->origin_served = g_origin_served;
    out->origin_derived = g_origin_derived;
    DCHECKF(g_anon_asks == g_anon_served + g_anon_derived,
            "CSS 2.2 §9.2.1.1's anonymous-box census does not close: %lld asks against %lld served and %lld "
            "derived; every answered ask is served from the record or derives and records",
            g_anon_asks, g_anon_served, g_anon_derived);
}
