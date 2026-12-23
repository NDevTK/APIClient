/* A layout job's sizing contexts and what its answers read of them — see sizing_context.h. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/dom/flat_tree.h"
#include "core/layout/layout_job.h"
#include "core/layout/scroll_bars.h"
#include "core/layout/sizing_context.h"
#include "core/timing/thread_work.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

/* The containers of context `parent` and one more. None is in a context twice for its sizing, and a trial of one is entered
   inside a trial of it only to measure it, and none inside that (core/layout/scroll_bars.h), so a job's contexts are finite by
   construction, and a cycle through a sizing or a trial meets its own question. Around a trial are only the containers its box
   is not around (sizing_context_try). */
struct ScContext {
    SizingContext parent;
    uint64_t      key;           /* a question whose answer is yes in it */
};

/* A set's members are `n` items from `at`, ascending. A question's key is what it is about and its SizingKind, and an item is a
   key and the answer. */
struct ScSet {
    uint32_t at, n;
    uint64_t hash;
};

static uint64_t sc_key(const void *of, unsigned kind) { return (uint64_t)(uintptr_t)of << 4 | (uint64_t)kind; }
static uint64_t sc_item(uint64_t key, bool in) { return key << 1 | (uint64_t)in; }
static uint64_t sc_key_of(uint64_t item) { return item >> 1; }
static unsigned sc_kind(uint64_t key) { return (unsigned)(key & 15); }
static const void *sc_of(uint64_t key) { return (const void *)(uintptr_t)(key >> 4); }

static uint64_t sc_mix(uint64_t h, uint64_t v)
{
    h = (h ^ v) * 0x9E3779B97F4A7C15ull;
    return h ^ (h >> 29);
}

void sizing_contexts_release(SizingContexts *c)
{
    DCHECK(c->frame == NULL && c->current == 0, "a layout job's sizing contexts were released inside a computation");
    free(c->ctx);
    free(c->ctx_tab);
    free(c->item);
    free(c->set);
    free(c->set_tab);
    free(c->scratch);
    memset(c, 0, sizeof *c);
}

static SizingContexts *sc_held(void)
{
    SizingContexts *c = layout_job_sizing_contexts();

    CHECK(c != NULL, "a sizing context was asked with no layout job entered");
    return c;
}

/* The table at `v` with room for `n` members; what it leaves live is the job's. */
static void *sc_reserve(void *v, uint32_t n, uint32_t *cap, size_t size)
{
    LayoutJobCommit commit;

    if (n <= *cap) return v;
    CHECK(n <= UINT32_MAX / 4, "a layout job's sizing contexts ran out of names");
    while (*cap < n) *cap = *cap != 0 ? *cap * 2 : 16;
    layout_job_commit_begin(&commit, NULL, NULL);
    v = lexbor_realloc(v, *cap * size);
    layout_job_commit_end(&commit);
    CHECK(v != NULL, "a layout job's sizing contexts could not grow");
    return v;
}

/* An emptied table of twice the members' room. */
static uint32_t *sc_table(uint32_t *tab, uint32_t *cap)
{
    LayoutJobCommit commit;

    *cap = *cap != 0 ? *cap * 2 : 32;
    layout_job_commit_begin(&commit, NULL, NULL);
    free(tab);
    tab = lexbor_calloc(*cap, sizeof *tab);
    layout_job_commit_end(&commit);
    CHECK(tab != NULL, "a layout job's sizing contexts could not grow");
    return tab;
}

/* Whether the answer to `key` is yes in context `at`, of what the contexts hold. */
static bool sc_in(const SizingContexts *c, SizingContext at, uint64_t key)
{
    for (; at != 0; at = c->ctx[at - 1].parent)
        if (c->ctx[at - 1].key == key) return true;
    return false;
}

/* The innermost trial of `of` between contexts `at` and `base` around it, by its bars' bits, or -1. */
static int sc_trial(const SizingContexts *c, SizingContext at, SizingContext base, const void *of)
{
    for (; at != base && at != 0; at = c->ctx[at - 1].parent)
        if (sc_kind(c->ctx[at - 1].key) >= SIZING_TRIAL && sc_of(c->ctx[at - 1].key) == of)
            return (int)(sc_kind(c->ctx[at - 1].key) - SIZING_TRIAL);
    return -1;
}

/* Whether the container of `key` is in what trial `trial` lays out, whose box holds it: its content, and its own rows and lines
   but where it is they that ask for the content's height. What is around a trial decides nothing about these. */
static bool sc_inside(uint64_t trial, uint64_t key)
{
    const lxb_dom_node_t *of = sc_of(trial), *n = sc_of(key);

    if (n == of) return sc_kind(trial) < SIZING_TRIAL + 4;
    if (of->type == LXB_DOM_NODE_TYPE_DOCUMENT) return true;
    for (n = n->type == LXB_DOM_NODE_TYPE_DOCUMENT ? NULL : flat_tree_parent(n); n != NULL && n != of;)
        n = n->type == LXB_DOM_NODE_TYPE_DOCUMENT ? NULL : flat_tree_parent(n);
    return n == of;
}

/* Whether a trial between contexts `at` and `base`, entered from there, has `key`'s container inside it. */
static bool sc_enclosed(const SizingContexts *c, SizingContext at, SizingContext base, uint64_t key)
{
    for (; at != 0 && at != base; at = c->ctx[at - 1].parent)
        if (sc_kind(c->ctx[at - 1].key) >= SIZING_TRIAL && sc_inside(c->ctx[at - 1].key, key) &&
            !sc_in(c, base, c->ctx[at - 1].key))
            return true;
    return false;
}

static uint32_t sc_context_slot(const SizingContexts *c, SizingContext parent, uint64_t key)
{
    uint32_t i = (uint32_t)sc_mix(sc_mix(parent, key), 1) & (c->ctx_tab_cap - 1);

    while (c->ctx_tab[i] != 0 && (c->ctx[c->ctx_tab[i] - 1].parent != parent || c->ctx[c->ctx_tab[i] - 1].key != key))
        i = (i + 1) & (c->ctx_tab_cap - 1);
    return i;
}

static SizingContext sc_enter(uint64_t key)
{
    SizingContexts *c = sc_held();
    const SizingContext outer = c->current;
    uint32_t i;

    DCHECK(sc_of(key) != NULL, "a sizing context was entered for no container");
    if (sc_kind(key) >= SIZING_TRIAL ? sc_trial(c, outer, 0, sc_of(key)) == (int)(sc_kind(key) - SIZING_TRIAL)
                                     : sc_in(c, outer, key))
        return outer;
    if (c->nctx * 2 >= c->ctx_tab_cap) {
        c->ctx_tab = sc_table(c->ctx_tab, &c->ctx_tab_cap);
        for (i = 0; i < c->nctx; i++) c->ctx_tab[sc_context_slot(c, c->ctx[i].parent, c->ctx[i].key)] = i + 1;
    }
    i = sc_context_slot(c, outer, key);
    if (c->ctx_tab[i] == 0) {
        c->ctx = sc_reserve(c->ctx, c->nctx + 1, &c->ctx_cap, sizeof *c->ctx);
        c->ctx[c->nctx] = (struct ScContext){ outer, key };
        c->ctx_tab[i] = ++c->nctx;
    }
    c->current = c->ctx_tab[i];
    return outer;
}

SizingContext sizing_context_enter(const lxb_dom_element_t *container) { return sc_enter(sc_key(container, SIZING_SIZED)); }

SizingContext sizing_context_try(const lxb_dom_node_t *of, bool x, bool y, bool measured)
{
    SizingContexts *c = sc_held();
    const SizingContext outer = c->current;
    const uint64_t key = sc_key(of, SIZING_TRIAL + (x ? 1u : 0u) + (y ? 2u : 0u) + (measured ? 4u : 0u));

    if (sc_trial(c, outer, 0, of) == (int)(sc_kind(key) - SIZING_TRIAL)) return outer;
    /* The contexts around it of the containers around it, outermost first. */
    for (SizingContext at = outer; at != 0; at = c->ctx[at - 1].parent) {
        uint32_t n = 0;

        if (!sc_inside(key, c->ctx[at - 1].key)) continue;
        for (SizingContext s = outer; s != 0; s = c->ctx[s - 1].parent) n++;
        c->current = 0;
        for (; n > 0; n--) {
            SizingContext s = outer;

            for (uint32_t i = 1; i < n; i++) s = c->ctx[s - 1].parent;
            if (!sc_inside(key, c->ctx[s - 1].key)) (void)sc_enter(c->ctx[s - 1].key);
        }
        break;
    }
    (void)sc_enter(key);
    return outer;
}

void sizing_context_try_end(SizingContext outer)
{
    SizingContexts *c = sc_held();

    DCHECKF(c->current == outer || (c->current != 0 && sc_kind(c->ctx[c->current - 1].key) >= SIZING_TRIAL),
            "a trial of a container's bars, entered from sizing context %u, ended in %u, which is no trial's", (unsigned)outer,
            (unsigned)c->current);
    c->current = outer;
}

void sizing_context_leave(const lxb_dom_element_t *container, SizingContext outer)
{
    SizingContexts *c = sc_held();
    const uint64_t key = sc_key(container, SIZING_SIZED);

    DCHECKF(c->current == outer ? sc_in(c, outer, key)
                                : c->current != 0 && c->ctx[c->current - 1].key == key && c->ctx[c->current - 1].parent == outer,
            "a sizing context was left that is not the current one (current %u, leaving the one entered from "
            "%u); row and line sizings nest, so they end in reverse order", (unsigned)c->current, (unsigned)outer);
    c->current = outer;
}

void sizing_context_enter_as(const SizingContexts *from, SizingContext at)
{
    SizingContext s;
    uint32_t n = 0, i;

    for (s = at; s != 0; s = from->ctx[s - 1].parent) n++;
    while (n-- > 0) {
        for (s = at, i = 0; i < n; i++) s = from->ctx[s - 1].parent;
        (void)sc_enter(from->ctx[s - 1].key);
    }
}

/* ---- the sets ------------------------------------------------------------------------------------------- */

/* The set of the first `n` items of the scratch, which ascend, made where it is new. */
static SizingReads sc_intern(SizingContexts *c, uint32_t n)
{
    uint64_t h = n;
    uint32_t i, k;

    if (n == 0) return 0;
    for (k = 0; k < n; k++) h = sc_mix(h, c->scratch[k]);
    if (c->nset * 2 >= c->set_tab_cap) {
        c->set_tab = sc_table(c->set_tab, &c->set_tab_cap);
        for (k = 0; k < c->nset; k++) {
            for (i = (uint32_t)c->set[k].hash & (c->set_tab_cap - 1); c->set_tab[i] != 0;) i = (i + 1) & (c->set_tab_cap - 1);
            c->set_tab[i] = k + 1;
        }
    }
    for (i = (uint32_t)h & (c->set_tab_cap - 1); c->set_tab[i] != 0; i = (i + 1) & (c->set_tab_cap - 1)) {
        const struct ScSet *s = &c->set[c->set_tab[i] - 1];

        if (s->hash == h && s->n == n && memcmp(&c->item[s->at], c->scratch, n * sizeof *c->item) == 0) return c->set_tab[i];
    }
    c->set = sc_reserve(c->set, c->nset + 1, &c->set_cap, sizeof *c->set);
    c->item = sc_reserve(c->item, c->nitem + n, &c->item_cap, sizeof *c->item);
    memcpy(&c->item[c->nitem], c->scratch, n * sizeof *c->item);
    c->set[c->nset] = (struct ScSet){ c->nitem, n, h };
    c->nitem += n;
    c->set_tab[i] = ++c->nset;
    return c->nset;
}

static uint32_t sc_size(const SizingContexts *c, SizingReads s) { return s != 0 ? c->set[s - 1].n : 0; }

/* `s` and `item`. */
static SizingReads sc_with(SizingContexts *c, SizingReads s, uint64_t item)
{
    const uint32_t n = sc_size(c, s);
    const uint64_t *v;
    uint32_t i = 0;

    c->scratch = sc_reserve(c->scratch, n + 1, &c->scratch_cap, sizeof *c->scratch);
    v = n != 0 ? &c->item[c->set[s - 1].at] : NULL;
    while (i < n && v[i] < item) i++;
    if (i < n && v[i] == item) return s;
    memcpy(c->scratch, v != NULL ? v : c->scratch, i * sizeof *v);
    c->scratch[i] = item;
    if (n > i) memcpy(c->scratch + i + 1, v + i, (n - i) * sizeof *v);
    return sc_intern(c, n + 1);
}

/* ---- the frames ----------------------------------------------------------------------------------------- */

/* What a dev build's check or a residency span's re-derivation asks is asked already or no computation's. */
static bool sc_muted(void)
{
    return (APICLIENT_UNPRICED_OPEN() && !layout_job_is_checking()) || thread_work_residency_open();
}

/* Whether the current context answers `key` and context `base`, which the computation began in, has no say: what a trial, or a
   sizing, entered since then decides. */
static bool sc_own(const SizingContexts *c, SizingContext base, uint64_t key)
{
    if (sc_enclosed(c, c->current, base, key)) return true;
    if (sc_kind(key) != SIZING_SIZED) return sc_trial(c, c->current, base, sc_of(key)) >= 0;
    return sc_in(c, c->current, key) && !sc_in(c, base, key);
}

/* What the contexts themselves answer to `key`; false with `*in` unwritten for a bar of a container that is not tried. */
static bool sc_answer(const SizingContexts *c, uint64_t key, bool *in)
{
    const unsigned kind = sc_kind(key);
    int bars;

    if (kind == SIZING_SIZED) {
        *in = sc_in(c, c->current, key);
        return true;
    }
    bars = sc_trial(c, c->current, 0, sc_of(key));
    if (kind != SIZING_TRIED && bars < 0) return false;
    *in = kind == SIZING_TRIED ? bars >= 0 : (bars >> ((kind - SIZING_BAR_X) & 1) & 1) != 0;
    return true;
}

/* The innermost frame asked `key` and heard `in`. */
static void sc_note(SizingContexts *c, uint64_t key, bool in)
{
    SizingFrame *f = c->frame;

    if (f == NULL) return;
    if (sc_own(c, f->base, key)) f->own = sc_with(c, f->own, sc_item(key, in));
    else f->reads = sc_with(c, f->reads, sc_item(key, in));
}

static bool sc_ask(uint64_t key)
{
    SizingContexts *c = sc_held();
    bool in = false;

    DCHECK(sc_kind(key) <= SIZING_TRIED, "a scroll bar was asked of a sizing context, which knows it of a tried container alone");
    (void)sc_answer(c, key, &in);
    if (!sc_muted()) sc_note(c, key, in);
    return in;
}

bool sizing_context_has(const lxb_dom_element_t *container) { return sc_ask(sc_key(container, SIZING_SIZED)); }
bool sizing_context_tries(const lxb_dom_node_t *of) { return sc_ask(sc_key(of, SIZING_TRIED)); }

bool sizing_context_tried(const lxb_dom_node_t *of, bool *x, bool *y)
{
    const SizingContexts *c = sc_held();

    return sc_answer(c, sc_key(of, SIZING_BAR_X), x) && sc_answer(c, sc_key(of, SIZING_BAR_Y), y);
}

bool sizing_context_measures(const lxb_dom_node_t *of, bool *x, bool *y)
{
    const SizingContexts *c = sc_held();
    const int bars = sc_trial(c, c->current, 0, of);

    return bars >= 4 && sizing_context_tried(of, x, y);
}

void sizing_context_bar_read(const lxb_dom_node_t *of, bool side, bool has)
{
    SizingContexts *c = sc_held();
    const bool tried = sc_trial(c, c->current, 0, of) >= 0;

    if (!sc_muted()) sc_note(c, sc_key(of, (tried ? SIZING_BAR_X : SIZING_FOUND_X) + (side ? 1u : 0u)), has);
}

void sizing_reads_read(SizingReads reads)
{
    SizingContexts *c = sc_held();
    bool in;

    if (reads == 0 || (c->frame != NULL && c->frame->reads == reads)) return;
    /* A set is read by its index at each item, since a note may move the items. */
    for (uint32_t i = 0; i < sc_size(c, reads); i++) {
        const uint64_t item = c->item[c->set[reads - 1].at + i], key = sc_key_of(item);
        const unsigned kind = sc_kind(key);

        if ((kind == SIZING_BAR_X || kind == SIZING_BAR_Y) && !sc_answer(c, key, &in)) {
            /* It holds by what is found here, which its reader then rests on too. */
            scroll_bars_rest_on(sc_of(key), kind == SIZING_BAR_Y);
            if (!sc_muted()) sc_note(c, key + (SIZING_FOUND_X - SIZING_BAR_X), (item & 1) != 0);
        } else if (!sc_muted()) {
            sc_note(c, key, (item & 1) != 0);
        }
    }
}

/* Whether the current context answers the question of `item` as `item` has it. */
static bool sc_holds(const SizingContexts *c, uint64_t item)
{
    const uint64_t key = sc_key_of(item);
    bool in;

    if (!sc_answer(c, key, &in)) {
        if (sc_kind(key) >= SIZING_FOUND_X) return true;
        if (!scroll_bars_found(sc_of(key), sc_kind(key) == SIZING_BAR_Y, &in)) return false;
    }
    return in == ((item & 1) != 0);
}

bool sizing_reads_tell_of_bars(SizingReads reads)
{
    const SizingContexts *c = sc_held();

    for (uint32_t i = 0; i < sc_size(c, reads); i++)
        if (sc_kind(sc_key_of(c->item[c->set[reads - 1].at + i])) != SIZING_SIZED) return true;
    return false;
}

bool sizing_reads_hold(SizingReads reads)
{
    const SizingContexts *c = sc_held();

    for (uint32_t i = 0; i < sc_size(c, reads); i++)
        if (!sc_holds(c, c->item[c->set[reads - 1].at + i])) return false;
    return true;
}

SizingReads sizing_reads_now(void)
{
    SizingContexts *c = sc_held();
    SizingReads out = 0;
    const SizingFrame *f;

    for (f = c->frame; f != NULL; f = f->body ? NULL : f->outer) {
        const SizingReads of[] = { f->reads, f->own };

        for (int k = 0; k < 2; k++)
            for (uint32_t i = 0; i < sc_size(c, of[k]); i++) {
                const uint64_t item = c->item[c->set[of[k] - 1].at + i], key = sc_key_of(item);
                bool in = (item & 1) != 0;

                /* What it entered itself and has left decides nothing of the context it is in now. */
                if (k != 0 && !sc_own(c, f->base, key)) continue;
                (void)sc_answer(c, key, &in);
                out = sc_with(c, out, sc_item(key, in));
            }
    }
    return out;
}

void sizing_frame_begin(SizingFrame *f, SizingReads *held, bool body)
{
    SizingContexts *c = sc_held();

    f->outer = c->frame;
    f->base = c->current;
    f->reads = *held;
    f->own = 0;
    f->held = held;
    f->body = body;
    c->frame = f;
}

void sizing_frame_end(SizingFrame *f)
{
    SizingContexts *c = sc_held();

    DCHECK(c->frame == f, "a computation's sizing frame ended that is not the innermost");
    c->frame = f->outer;
    *f->held = f->reads;
    if (!f->body) sizing_reads_read(f->reads);
}
