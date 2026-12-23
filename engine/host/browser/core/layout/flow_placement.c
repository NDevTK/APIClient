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
   equal to the one recorded. A stack laid out again after a write writes over the `was` boxes of the last one, and `differs` is
   that one of its own is another. */
typedef struct {
    BlockFlowAnonBox *v;
    size_t            n, cap, again, was;
    SizingContext     by;
    bool              closed, differs;
} FpAnon;

/* A search below a box, `node` its cost node (core/layout/layout_cost.h): `at` where it stands, and `begun` that it does. */
typedef struct {
    LayoutCostNode      node;
    bool                begun, answered, known, establishes;   /* `known`: `establishes` is an answer, the last */
    BlockFlowInlineScan at;
} FpInline;

/* The same for floats: `v` is owned, and `was` and `differs` are as an FpAnon's. */
typedef struct {
    LayoutCostNode      node;
    bool                begun, answered, differs;
    lxb_dom_node_t     *at;
    lxb_dom_element_t **v;
    size_t              n, cap, was;
} FpFloats;

typedef struct {
    FlowFloatAvoid band;
    bool           beside;
} FpAvoid;

/* `at` is the last member whose style was asked, under the styles of the record's restyle `restyles`. */
typedef struct {
    BoxTreeChild at;
    uint32_t     restyles;
} FpStyleAsk;

#define FP_FACTS(X)                                                                                              \
    X(top, CssPx) X(origin, FpOrigin) X(bfc_entry, FlowBfcEntry) X(bfc_top, CssPx)                               \
    X(children_style, FpStyleAsk) X(inline_context, FpInline)                                                  \
    X(anon, FpAnon) X(run_first, FlowRunStart) X(run_after, FlowRunStart) X(run_top_first, CssPx)                \
    X(run_top_after, CssPx) X(table_box, CssPx) X(anon_table, CssPx) X(floats, FpFloats)                         \
    X(float_box, FlowFloatBox) X(float_avoid, FpAvoid)

typedef enum {
#define X(name, type) FP_##name,
    FP_FACTS(X)
#undef X
    FP_KINDS
} FpKind;

/* What follows a fact: its name for what is computed from it (core/layout/layout_cost.h), 0 for one of the box tree's structure,
   and what the computation that wrote it had asked of the sizing context (core/layout/sizing_context.h). */
typedef struct {
    LayoutCostFact fact;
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
#define FP_STRUCTURE (UINT32_C(1) << FP_children_style | UINT32_C(1) << FP_inline_context | UINT32_C(1) << FP_floats)

/* Whether `a` is what a reader of a container's anonymous boxes, or the stack that `writes` them, finds in the current
   context. A stack being laid out has its boxes in no context but its own, and lays them out beside a closed list; a residency
   span lays the closed one out again. */
static bool fp_anon_is(const FpAnon *a, SizingReads reads, bool writes)
{
    if (!a->closed) return writes && a->by == layout_job_sizing_contexts()->current;
    return (!writes || thread_work_residency_open()) && sizing_reads_hold(reads);
}

/* Whether the fact is what its writer writes after the last write to the document: its answer stands, or is being computed. */
static bool fp_is_now(const FpFrom *from)
{
    return layout_cost_fact_stands(from->fact, false) == LAYOUT_COST_STANDS;
}

/* Fact `k` of `el` as the current context finds it, or NULL; of two that contexts alike to this one found, the one that is known to
   stand. For one that writes it, `*v` is then the first slot that holds none
   of the kind, and `*old`, where it is not NULL, one that is no fact any more, which the write takes. */
static void *fp_fact_find(const lxb_dom_element_t *el, FpKind k, bool writes, unsigned *v, void **old)
{
    const FlowPlacementRecord *r = layout_job_placement();
    bool free_slot = false;
    void *held = NULL;

    *v = 0;
    if (writes) *old = NULL;
    for (unsigned at = 0; r != NULL && r->cap != 0; at++) {
        const FpSlot *slot = &r->tab[fp_probe(r->tab, r->cap, el, at)];
        void *fact;
        const FpFrom *from;

        if (slot->el == NULL) {
            if (!free_slot) *v = at;
            return held;
        }
        fact = (void *)fp_fact(slot->e, k);
        if (fact == NULL) {
            if (!free_slot) *v = at;
            free_slot = true;
            if (FP_STRUCTURE >> k & 1) return NULL;
            continue;
        }
        if (FP_STRUCTURE >> k & 1) return fact;
        from = fp_from(fact, k);
        if (writes ? !fp_is_now(from) : !layout_cost_fact_is(from->fact)) {
            if (writes && *old == NULL) *old = fact;
            continue;
        }
        if (!(k == FP_anon ? fp_anon_is(fact, from->reads, writes) : sizing_reads_hold(from->reads))) continue;
        if (writes || fp_is_now(from)) return fact;
        if (held == NULL) held = fact;
    }
    return held;
}

/* Fact `k` of `el` in the current context, zeroed when this write is its first there (`*had` false); NULL when no record is
   held. `*old` is whether it is one the open computation wrote before a write to the document, still as it was, for the caller to
   compare. The pointer is the caller's until the next fact written for the box, which moves the entry. */
static void *fp_fact_for_write(const lxb_dom_element_t *el, FpKind k, bool *had, bool *old)
{
    LayoutJobCommit commit;
    FpSlot *slot;
    FpEntry *e;
    size_t at, was;
    unsigned v;
    void *fact, *over = NULL;

    *had = *old = false;
    if (layout_job_placement() == NULL) return NULL;
    fact = fp_fact_find(el, k, true, &v, &over);
    *had = fact != NULL;
    if (*had) return fact;
    if (over != NULL) {
        FpFrom *from = fp_from(over, k);

        *old = layout_cost_fact_writer(from->fact) == layout_cost_scope();
        from->reads = sizing_reads_now();
        layout_cost_fact_wrote(from->fact, *old);
        return over;
    }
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
    if ((FP_STRUCTURE >> k & 1) == 0) {
        *fp_from(fact, k) = (FpFrom){ layout_cost_fact(), sizing_reads_now() };
        layout_cost_fact_wrote(fp_from(fact, k)->fact, false);
    }
    return fact;
}

/* `fp_<fact>` reads a fact of an entry, NULL when it is absent. */
#define X(name, type) static inline const type *fp_##name(const FpEntry *e) { return fp_fact(e, FP_##name); }
FP_FACTS(X)
#undef X

/* Writes `value`, fact `name` of `el`, where a record is held, and answers whether it agrees by `agree` with the one its
   computation wrote before, which a step taken again writes again. What is computed from the fact stands where `same` finds it is
   what it was before the last write to the document. */
#define FP_PUT(name, type, same_, agree)                                                       \
    static bool fp_put_##name(const lxb_dom_element_t *el, type value)                         \
    {                                                                                          \
        bool had, old, agrees = true;                                                          \
        type *was = fp_fact_for_write(el, FP_##name, &had, &old);                              \
                                                                                               \
        if (was == NULL) return true;                                                          \
        if (had) agrees = agree(*was, value);                                                  \
        if ((had || old) && !same_(*was, value))                                               \
            layout_cost_fact_wrote(fp_from(was, FP_##name)->fact, false);                      \
        *was = value;                                                                          \
        return agrees;                                                                         \
    }

static bool fp_point_same(FpOrigin a, FpOrigin b)
{
    return layout_px_same(a.at.x, b.at.x) && layout_px_same(a.at.y, b.at.y) && a.cb == b.cb;
}
static bool fp_point_agree(FpOrigin a, FpOrigin b)
{
    return layout_example_same(a.at.x, b.at.x) && layout_example_same(a.at.y, b.at.y);
}
static bool fp_run_same(FlowRunStart a, FlowRunStart b)
{
    return layout_px_same(a.pos, b.pos) && layout_px_same(a.run_pos, b.run_pos) && layout_px_same(a.run_neg, b.run_neg) &&
           a.escaping == b.escaping;
}
static bool fp_run_agree(FlowRunStart a, FlowRunStart b)
{
    return layout_example_same(a.pos, b.pos) && layout_example_same(a.run_pos, b.run_pos) &&
           layout_example_same(a.run_neg, b.run_neg) && a.escaping == b.escaping;
}
static bool fp_float_same(FlowFloatBox a, FlowFloatBox b)
{
    return layout_px_same(a.left, b.left) && layout_px_same(a.top, b.top) && layout_px_same(a.width, b.width) &&
           layout_px_same(a.height, b.height) && a.right == b.right;
}
static bool fp_float_agree(FlowFloatBox a, FlowFloatBox b)
{
    return layout_example_same(a.left, b.left) && layout_example_same(a.top, b.top);
}
static bool fp_bfc_same(FlowBfcEntry a, FlowBfcEntry b)
{
    return layout_px_same(a.base, b.base) && layout_px_same(a.run_pos, b.run_pos) && layout_px_same(a.run_neg, b.run_neg) &&
           a.cleared == b.cleared;
}
static bool fp_bfc_agree(FlowBfcEntry a, FlowBfcEntry b)
{
    return layout_example_same(a.base, b.base) && layout_example_same(a.run_pos, b.run_pos) &&
           layout_example_same(a.run_neg, b.run_neg) && a.cleared == b.cleared;
}
static bool fp_avoid_same(FpAvoid a, FpAvoid b)
{
    return a.beside == b.beside &&
           (!a.beside || (layout_px_same(a.band.left, b.band.left) && layout_px_same(a.band.width, b.band.width)));
}
static bool fp_avoid_agree(FpAvoid a, FpAvoid b)
{
    return a.beside == b.beside &&
           (!a.beside || (layout_example_same(a.band.left, b.band.left) && layout_example_same(a.band.width, b.band.width)));
}
FP_PUT(top, CssPx, layout_px_same, layout_example_same)
FP_PUT(origin, FpOrigin, fp_point_same, fp_point_agree)
FP_PUT(bfc_entry, FlowBfcEntry, fp_bfc_same, fp_bfc_agree)
FP_PUT(bfc_top, CssPx, layout_px_same, layout_example_same)
FP_PUT(run_first, FlowRunStart, fp_run_same, fp_run_agree)
FP_PUT(run_after, FlowRunStart, fp_run_same, fp_run_agree)
FP_PUT(run_top_first, CssPx, layout_px_same, layout_example_same)
FP_PUT(run_top_after, CssPx, layout_px_same, layout_example_same)
FP_PUT(table_box, CssPx, layout_px_same, layout_example_same)
FP_PUT(anon_table, CssPx, layout_px_same, layout_example_same)
FP_PUT(float_box, FlowFloatBox, fp_float_same, fp_float_agree)
FP_PUT(float_avoid, FpAvoid, fp_avoid_same, fp_avoid_agree)

/* The entry of the box tree's structure (FP_STRUCTURE) `el` holds, or NULL. */
static const FpEntry *fp_entry_peek(const lxb_dom_element_t *el)
{
    const FlowPlacementRecord *r = layout_job_placement();
    size_t i;

    if (r == NULL || r->cap == 0) return NULL;
    i = fp_probe(r->tab, r->cap, el, 0);
    return r->tab[i].el == NULL ? NULL : r->tab[i].e;
}

/* Whether it is told if fact `from` stands, its writer's answer found to where a question it waits for was asked again. */
static bool fp_told(const FpFrom *from, LayoutCostStanding *is)
{
    *is = layout_cost_fact_stands(from->fact, true);
    return *is != LAYOUT_COST_NOT_YET;
}

/* Fact `k` of `el`, a position or an extent, as the current context finds it, or NULL where there is none or it does not stand.
   Where `settle` a question that decides whether it does is asked again, a read; else such a fact is none yet, and the caller asks
   the question that writes it. */
static const void *fp_fact_read(const lxb_dom_element_t *el, FpKind k, bool settle)
{
    unsigned v;
    const void *fact;

    for (;;) {
        FpFrom from;
        LayoutCostStanding is;

        fact = fp_fact_find(el, k, false, &v, NULL);
        if (fact == NULL) return NULL;
        from = *fp_from(fact, k);
        if (fp_is_now(&from)) break;
        if (!settle) return NULL;
        LAYOUT_READ(fp_told(&from, &is));
        if (is == LAYOUT_COST_STALE) return NULL;
    }
    if (k == FP_float_avoid && !((const FpAvoid *)fact)->beside) {
        layout_cost_look_fact(fp_from(fact, k)->fact);
        return fact;
    }
    sizing_reads_read(fp_from(fact, k)->reads);
    layout_cost_read_fact(fp_from(fact, k)->fact);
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
    DCHECK(el != NULL, "CSS 2.1 §9.4.1's placement record was handed a position with no box to attach it to. "
                       "§9.2.1.1's anonymous block box is the one thing on that stack with no element, and "
                       "the walk skips it here rather than passing a null: an anonymous box is never asked "
                       "for by element, so a record entry for one could only ever be dead weight");
    if (layout_job_placement() == NULL) return;
    /* The same box placed twice in one job is ordinary and must agree: a stack staged mid-step writes that
       step again, and the stack reads computed values and the child list and nothing else. A box may already
       hold an origin and no top: one key, facts written by two components in either order. */
    if (!fp_put_top(el, top))
        DFAILF("CSS 2.1 §9.4.1's walk placed one box at two different tops inside ONE pass, the second %g. The "
            "walk reads computed values and the child list and nothing else, so two runs of it over one "
            "document answer the same number — which makes this either a document that changed under the "
            "pass (core/layout/flow_placement.h names the three places that is asserted, and one of them "
            "has let something through) or a walk whose `pass` argument moves a position", top.px);
    g_placements++;
}

/* THE LOOKUP, SHARED BY EVERY READER AND COUNTING NOTHING — see the header for why the census belongs to the
   ASK rather than to the lookup under it. Also where the pass's tree number is checked on the read side, so
   the FIRST served answer after a change is what crashes rather than a picture that is already drawn. */
bool flow_placement_peek(const lxb_dom_element_t *el, CssPx *out)
{
    const CssPx *v;

    DCHECK(el != NULL, "CSS 2.1 §9.4.1's placement record was asked about no box");
    DCHECK(out != NULL, "CSS 2.1 §9.4.1's placement record was asked with nowhere to put the answer");
    v = fp_fact_read(el, FP_top, false);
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
    v = fp_fact_read(el, FP_origin, false);
    if (v == NULL) return false;
    *out = v->at;
    if (cb_out != NULL) *cb_out = v->cb;
    return true;
}

void flow_placement_origin_record(const lxb_dom_element_t *el, FlowPoint origin,
                                  const lxb_dom_element_t *derived_from)
{
    DCHECK(el != NULL, "CSS 2 §8.1 \"Box dimensions\"' border-box origin record was handed a point with "
                       "no box to attach it to");
    /* The count is taken before the guard: a derivation made with no record held still happened, and
       `origin_derived` counts derivations, not entries. Counting here, once per derivation, is what keeps a
       caller from recording without counting. */
    g_origin_derived++;
    /* One box's origin computed twice in one pass is unreachable: core/layout/flow_position.c asks this record
       before it computes, so a second computation is a read that missed where a write had landed. */
    if (!fp_put_origin(el, (FpOrigin){ origin, derived_from }))
        DFAILF("CSS 2 §8.1 \"Box dimensions\"' border-box origin was computed twice in one pass for one box and the two "
               "disagree, the second (%g, %g): a read missed a point a write had landed, and the document moved under the pass",
               origin.x.px, origin.y.px);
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
    a = fp_fact_read(el, FP_anon, false);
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

/* The list of `el` the open stack writes, begun where it has written none yet. */
static FpAnon *fp_anon_for_write(const lxb_dom_element_t *el)
{
    bool had, old;
    FpAnon *a = fp_fact_for_write(el, FP_anon, &had, &old);

    if (a == NULL || had) return a;
    a->by = layout_job_sizing_contexts()->current;
    a->differs = !old || !a->closed;
    a->was = a->n;
    a->n = a->again = 0;
    a->closed = false;
    return a;
}

static bool fp_anon_box_same(const BlockFlowAnonBox *a, const BlockFlowAnonBox *b)
{
    return a->run.after == b->run.after && a->run.end == b->run.end && layout_px_same(a->content_x, b->content_x) &&
           layout_px_same(a->content_y, b->content_y) && layout_px_same(a->height, b->height);
}

void flow_placement_anon_append(const lxb_dom_element_t *el, BlockFlowAnonBox box)
{
    FpAnon *a;

    DCHECK(el != NULL, "CSS 2.2 §9.2.1.1's anonymous-box record was handed a box with no container");
    a = fp_anon_for_write(el);
    if (a == NULL) return;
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
    if (a->n >= a->was || !fp_anon_box_same(&a->v[a->n], &box)) a->differs = true;
    a->v[a->n++] = box;
}

void flow_placement_anon_close(const lxb_dom_element_t *el)
{
    FpAnon *a;

    DCHECK(el != NULL, "CSS 2.2 §9.2.1.1's anonymous-box record was closed for no container");
    a = fp_anon_for_write(el);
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
    if (a->differs || a->n != a->was) layout_cost_fact_wrote(fp_from(a, FP_anon)->fact, false);
}

void flow_placement_run_record(const lxb_dom_element_t *container, const lxb_dom_element_t *after,
                               FlowRunStart s)
{
    DCHECK(container != NULL, "a run start was recorded for no container");
    if (!(after != NULL ? fp_put_run_after(after, s) : fp_put_run_first(container, s)))
        DFAILF("one run of CSS 2.2 §9.2.1.1 started at two different stack states in one job, the second at position %g; "
               "the stack reads only the tree and the cascade, so a resumed step writes the state it wrote before", s.pos.px);
}

bool flow_placement_run_peek(const lxb_dom_element_t *container, const lxb_dom_element_t *after,
                             FlowRunStart *out)
{
    const FlowRunStart *v;

    DCHECK(container != NULL && out != NULL, "a run start was asked for no container or with nowhere to put it");
    v = after != NULL ? fp_fact_read(after, FP_run_after, false) : fp_fact_read(container, FP_run_first, false);
    if (v == NULL) return false;
    *out = *v;
    return true;
}

void flow_placement_run_top_record(const lxb_dom_element_t *container, const lxb_dom_element_t *after, CssPx top)
{
    DCHECK(container != NULL, "a run's line box top was recorded for no container");
    if (!(after != NULL ? fp_put_run_top_after(after, top) : fp_put_run_top_first(container, top)))
        DFAILF("one run's line boxes were put at two tops in one job, the second %g", top.px);
}

bool flow_placement_run_top_peek(const lxb_dom_element_t *container, const lxb_dom_element_t *after, CssPx *out)
{
    const CssPx *v;

    DCHECK(container != NULL && out != NULL, "a run's line box top was asked for no container or nowhere");
    v = after != NULL ? fp_fact_read(after, FP_run_top_after, false) : fp_fact_read(container, FP_run_top_first, false);
    if (v == NULL) return false;
    *out = *v;
    return true;
}

void flow_placement_table_box_record(const lxb_dom_element_t *table, CssPx top)
{
    DCHECK(table != NULL, "a table box position was recorded for no table");
    if (!fp_put_table_box(table, top))
        DFAILF("a table box was placed at two tops on its wrapper's stack in one job, the second %g", top.px);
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
    if (!fp_put_anon_table(fp_anon_table_key(table), top))
        DFAILF("an anonymous table was placed at two tops on its container's stack in one job, the second %g", top.px);
}

/* ---- searches --------------------------------------------------------------------------------------------- */

/* The node of a search about `el`, held in `*node`, as the next activation of it finds it: true where it goes on, and false where
   it starts, new or because what it found so far does not stand. */
static bool fp_search_goes_on(lxb_dom_element_t *el, LayoutCostNode *node, LayoutCostScan ask)
{
    if (*node == 0) {
        *node = layout_cost_scan(el, ask);
        return false;
    }
    if (layout_cost_stands(*node, false) == LAYOUT_COST_STANDS) return true;
    layout_cost_restart(*node);
    return false;
}

LayoutCostNode flow_placement_floats_begin(lxb_dom_element_t *root, LayoutCostScan ask, lxb_dom_node_t **at)
{
    FpFloats *l;
    bool had, old;

    DCHECK(root != NULL && at != NULL, "a float search was begun for no context or with nowhere to say where it stands");
    l = fp_fact_for_write(root, FP_floats, &had, &old);
    CHECK(l != NULL, "a float search was begun with no placement record to hold it");
    if (!fp_search_goes_on(root, &l->node, ask)) {
        l->differs = !l->answered;
        l->was = l->n;
        l->n = 0;
        l->begun = l->answered = false;
    }
    DCHECK(!l->answered, "a float search was begun whose answer stands");
    *at = l->begun ? l->at : NULL;
    return l->node;
}

void flow_placement_floats_append(const lxb_dom_element_t *root, lxb_dom_element_t *f)
{
    FpFloats *l;
    bool had, old;

    DCHECK(root != NULL && f != NULL, "a context's float was recorded for no context root or no float");
    l = fp_fact_for_write(root, FP_floats, &had, &old);
    if (l == NULL) return;
    DCHECK(!l->answered, "a float was appended to a context whose list was already closed");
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
    if (l->n >= l->was || l->v[l->n] != f) l->differs = true;
    l->v[l->n++] = f;
}

void flow_placement_floats_hold(const lxb_dom_element_t *root, lxb_dom_node_t *next)
{
    FpFloats *l;
    bool had, old;

    DCHECK(root != NULL && next != NULL, "a float search's place was held for no context or no node");
    l = fp_fact_for_write(root, FP_floats, &had, &old);
    DCHECK(had && !l->answered, "a float search held its place that was not begun, or after its context's answer was recorded");
    l->at = next;
    l->begun = true;
}

bool flow_placement_floats_close(const lxb_dom_element_t *root)
{
    FpFloats *l;
    bool had, old;

    DCHECK(root != NULL, "a context's float list was closed for no context root");
    l = fp_fact_for_write(root, FP_floats, &had, &old);
    DCHECK(had && !l->answered, "a context's float list was closed that was not begun, or twice");
    l->answered = true;
    return !l->differs && l->n == l->was;
}

bool flow_placement_floats_peek(const lxb_dom_element_t *root, lxb_dom_element_t *const **v, size_t *n)
{
    const FpFloats *l;

    DCHECK(root != NULL && v != NULL && n != NULL, "a context's floats were asked for no root or nowhere");
    l = fp_floats(fp_entry_peek(root));
    if (l == NULL || !l->answered || layout_cost_stands(l->node, false) != LAYOUT_COST_STANDS) return false;
    layout_cost_read(l->node);
    *v = l->v;
    *n = l->n;
    return true;
}

void flow_placement_float_box_record(const lxb_dom_element_t *f, FlowFloatBox b)
{
    DCHECK(f != NULL, "a float's placement was recorded for no float");
    if (!fp_put_float_box(f, b)) DFAIL("one float was placed at two positions in one job; §9.5.1 reads only earlier boxes");
}

static bool fp_float_box_read(const lxb_dom_element_t *f, bool settle, FlowFloatBox *out)
{
    const FlowFloatBox *v;

    DCHECK(f != NULL && out != NULL, "a float's placement was asked for no float or with nowhere to put it");
    v = fp_fact_read(f, FP_float_box, settle);
    if (v == NULL) return false;
    *out = *v;
    return true;
}

bool flow_placement_float_box_peek(const lxb_dom_element_t *f, FlowFloatBox *out) { return fp_float_box_read(f, false, out); }
bool flow_placement_float_box_read(const lxb_dom_element_t *f, FlowFloatBox *out) { return fp_float_box_read(f, true, out); }

void flow_placement_bfc_entry_record(const lxb_dom_element_t *el, FlowBfcEntry b)
{
    DCHECK(el != NULL, "a box's place in its formatting context was recorded for no box");
    if (!fp_put_bfc_entry(el, b))
        DFAILF("one box was put at two places in its formatting context in one job, the second at base %g", b.base.px);
}

bool flow_placement_bfc_entry_peek(const lxb_dom_element_t *el, FlowBfcEntry *out)
{
    const FlowBfcEntry *v;

    DCHECK(el != NULL && out != NULL, "a box's place in its formatting context was asked for no box or nowhere");
    v = fp_fact_read(el, FP_bfc_entry, false);
    if (v == NULL) return false;
    *out = *v;
    return true;
}

void flow_placement_bfc_frame_record(const lxb_dom_element_t *el, CssPx top)
{
    DCHECK(el != NULL, "a box's content edge in its formatting context was recorded for no box");
    if (!fp_put_bfc_top(el, top))
        DFAILF("one box's top content edge was put at two places in its formatting context in one job, the second %g", top.px);
}

static bool fp_bfc_top_read(const lxb_dom_element_t *el, bool settle, CssPx *top)
{
    const CssPx *v;

    DCHECK(el != NULL && top != NULL, "a box's content edge in its formatting context was asked for no box or nowhere");
    v = fp_fact_read(el, FP_bfc_top, settle);
    if (v == NULL) return false;
    *top = *v;
    return true;
}

bool flow_placement_bfc_frame_peek(const lxb_dom_element_t *el, CssPx *top) { return fp_bfc_top_read(el, false, top); }
bool flow_placement_bfc_frame_read(const lxb_dom_element_t *el, CssPx *top) { return fp_bfc_top_read(el, true, top); }

bool flow_placement_bfc_frame_settle_ask(const lxb_dom_element_t *el)
{
    LayoutCostStanding is;
    unsigned v;

    for (;;) {
        const void *fact = fp_fact_find(el, FP_bfc_top, false, &v, NULL);
        FpFrom from;

        if (fact == NULL) return true;
        from = *fp_from(fact, FP_bfc_top);
        if (fp_is_now(&from)) return true;
        if (!fp_told(&from, &is)) return false;
        if (is == LAYOUT_COST_STALE) return true;
    }
}

void flow_placement_float_avoid_record(const lxb_dom_element_t *el, const FlowFloatAvoid *a)
{
    FpAvoid v = { .beside = a != NULL };

    DCHECK(el != NULL, "a box's placement beside floats was recorded for no box");
    if (a != NULL) v.band = *a;
    if (!fp_put_float_avoid(el, v)) DFAIL("one box was placed beside floats at two places in one job");
}

bool flow_placement_float_avoid_read(const lxb_dom_element_t *el, FlowFloatAvoid *out)
{
    const FpAvoid *v;

    DCHECK(el != NULL && out != NULL, "a box's placement beside floats was asked for no box or nowhere");
    v = fp_fact_read(el, FP_float_avoid, true);
    if (v == NULL || !v->beside) return false;
    *out = v->band;
    return true;
}

LayoutCostNode flow_placement_inline_context_begin(lxb_dom_element_t *el, LayoutCostScan ask, bool *begun,
                                                   BlockFlowInlineScan *at)
{
    FpInline *v;
    bool had, old;

    DCHECK(el != NULL && begun != NULL && at != NULL, "an inline formatting context scan was begun for no container or with "
                                                      "nowhere to say where it stands");
    v = fp_fact_for_write(el, FP_inline_context, &had, &old);
    CHECK(v != NULL, "the inline formatting context condition was asked with no placement record held; every computed-value read "
                     "it makes needs the job that holds one");
    if (!fp_search_goes_on(el, &v->node, ask)) v->begun = v->answered = false;
    DCHECK(!v->answered, "an inline formatting context scan was begun whose answer stands");
    *begun = v->begun;
    if (v->begun) *at = v->at;
    return v->node;
}

void flow_placement_inline_context_hold(const lxb_dom_element_t *el, const BlockFlowInlineScan *at)
{
    FpInline *v;
    bool had, old;

    DCHECK(el != NULL && at != NULL, "an inline formatting context scan's place was held for no container");
    v = fp_fact_for_write(el, FP_inline_context, &had, &old);
    DCHECK(had && !v->answered, "an inline formatting context scan held its place that was not begun, or after its container's "
                                "answer was recorded");
    v->at = *at;
    v->begun = true;
}

bool flow_placement_inline_context_record(const lxb_dom_element_t *el, bool establishes)
{
    FpInline *v;
    bool had, old;

    DCHECK(el != NULL, "the inline formatting context condition was recorded for no container");
    v = fp_fact_for_write(el, FP_inline_context, &had, &old);
    DCHECK(had && !v->answered, "the inline formatting context condition was answered that was not asked, or twice");
    had = v->known && v->establishes == establishes;
    v->answered = v->known = true;
    v->establishes = establishes;
    return had;
}

bool flow_placement_inline_context_peek(const lxb_dom_element_t *el, bool *out)
{
    const FpInline *v;

    DCHECK(el != NULL && out != NULL,
           "the inline formatting context condition was asked for no container or nowhere to answer");
    v = fp_inline_context(fp_entry_peek(el));
    if (v == NULL || !v->answered || layout_cost_stands(v->node, false) != LAYOUT_COST_STANDS) return false;
    layout_cost_read(v->node);
    *out = v->establishes;
    return true;
}

void flow_placement_children_style_hold(const lxb_dom_element_t *box, BoxTreeChild asked)
{
    const FlowPlacementRecord *r = layout_job_placement();
    FpStyleAsk *was;
    bool had, old;

    DCHECK(box != NULL, "a children style ask's place was held for no box");
    was = fp_fact_for_write(box, FP_children_style, &had, &old);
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
    v = fp_fact_read(table, FP_table_box, false);
    if (v == NULL) return false;
    *out = *v;
    return true;
}

bool flow_placement_anon_table_peek(TableRef table, CssPx *out)
{
    const CssPx *v;

    DCHECK(out != NULL, "an anonymous table's position was asked with nowhere to put it");
    v = fp_fact_read(fp_anon_table_key(table), FP_anon_table, false);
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
