/* The layout job — see layout_job.h for the stack, the memo, the drive and the unwind of a body that read an
   unanswered question. */
#include <limits.h>
#include <setjmp.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/css/css_style_declaration.h"
#include "core/dom/pseudo_element.h"
#include "core/layout/block_flow.h"   /* the drive loop a residency span computes paid questions on */
#include "core/layout/float_placement.h"
#include "core/layout/layout_cost.h"
#include "core/layout/layout_job.h"
#include "core/layout/layout_question.h"
#include "core/layout/table_box.h"   /* the box an anonymous table's question is about */
#include "core/timing/thread_work.h"
#include "solver/c_alloc.h"  /* the C heap's live bytes, which a job's activations move */
#include "solver/decide.h"   /* the decisions of a path */
#include "solver/engine.h"   /* the engine work count a resting drive's activation spends */
#include "solver/flow.h"     /* the flow whose step enters a job, which a shed is ordered by */
#include "solver/metrics.h"
#include "solver/rest_unit.h"
#include "solver/static_guard.h"   /* STATIC_INSTRUMENT, STATIC_ACTIVATION */
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

typedef enum { LJ_COMPUTING = 1, LJ_SUSPENDED } LjState;

/* A block of an answer's out-of-line parts (`layout_job_answer_storage`), in its answer's list. */
typedef struct LjStorage {
    struct LjStorage *next;
    max_align_t       data[];
} LjStorage;

/* An answer's place: one a slot holds, or a link of the job's list of those none does. */
typedef union LjAnswer {
    LayoutAnswer    a;
    union LjAnswer *next;
} LjAnswer;

/* `staged` is whether `cur` holds the body's walk at its last step boundary, and `resumed` whether the body's current run
   took it back or staged it. `ctx` is the sizing context the question was asked in, which its body runs in wherever a drive
   computes it; `outer` is the context the job returns to when the body answers or suspends, and `v` which of the question's
   memo slots is its own. `reads` is what the body's runs asked of the context (core/layout/sizing_context.h), and `storage`
   what is held of its answer, owned, from `held` on what the staged walk holds and above it the current run's. */
typedef struct {
    LayoutQuestion q;
    LjState        state;
    bool           staged, resumed;
    SizingContext  ctx, outer;
    unsigned       v;
    SizingReads    reads;
    LjStorage     *storage, *held;
    LayoutWalkCursor cur;
} LjEntry;

/* One memo slot, live when `gen` equals its job's. `open` is whether its question is on the stack, which is what an
   ask that would be its own input finds. `paid` is whether the job has answered it. `rest` is the job's rest count when the answer was
   recorded, which is how a hit after a later rest is told apart. The answer is held out of line, in the job's
   answer chunks: it carries concolic lengths with their facts inline, so a slot holding it would make every
   probe and every growth of the table move kilobytes per question. A paid slot with no answer is one a shed released
   (layout_job_shed). A question has a slot, numbered `v` from 0, for each way its body found the sizing context: `reads` is
   what it asked of one, and the answer is every context's that `reads` holds in. `at` is the context an open slot's question
   is computed in, or a paid one's was. `cost` is its node (core/layout/layout_cost.h). An answer a write moved is asked again in
   its slot (lj_reopen): `again` is that there was one, `was` its digest, kept over a shed too, and `changed` the write it came
   out so after. */
typedef struct {
    const lxb_dom_element_t *el;
    LayoutQuestionKind       kind;
    unsigned                 code, v;
    SizingContext            at;
    SizingReads              reads;
    LayoutCostNode           cost;
    uint64_t                 gen;
    uint64_t                 rest;
    uint64_t                 take;      /* the job's `takes` when it was answered */
    uint32_t                 write;     /* the last write when it was (core/layout/layout_marks.h) */
    uint32_t                 changed;
    uint64_t                 was;
    bool                     open, paid, again;
    bool                     bar;       /* a LAYOUT_Q_SCROLL_BARS answer, which a shed leaves (layout_job_found_bar) */
    LayoutAnswer            *a;
    LjStorage               *storage;   /* `a`'s out-of-line parts, owned */
} LjSlot;

/* The slots of LAYOUT_Q_SCROLL_BARS whose holding is being told, innermost first (layout_job_found_bar). */
typedef struct LjFinding {
    const struct LjFinding *outer;
    const LjSlot           *slot;
} LjFinding;

/* A layout temporary's block. `job` is the job whose running body it is linked to, so an unwind frees it, or NULL for
   one no run holds. */
typedef struct LjScratch {
    struct LjScratch *next, *prev;   /* towards the older blocks, and the newer */
    LayoutJob        *job;
    const char       *file;   /* the site that asked for it */
    int               line;
    max_align_t       data[];
} LjScratch;

/* One run of a stacked question's body, on its driver's C frame: where a missed read unwinds to, and what the job
   and the C heap held as it began. `drives` is the job's count then, so a frame driving inside the run is told
   apart from the body. */
typedef struct LjRun {
    jmp_buf       env;
    struct LjRun *outer;
    size_t        at;       /* its question's entry */
    unsigned      drives;
    LjScratch    *scratch;
    LayoutJobCommit *commit;
    LayoutJobHold   *hold;
    SizingFrame   sizing;   /* the body's, whose reads are kept in `reads` while it runs */
    SizingReads   reads;
    LayoutCostDepth costs;  /* what is open of the costs as it began, its question's scope among it */
    int64_t       live, kept;
} LjRun;

/* What the running flow's layout is a function of beside the document it reads (lj_inputs_now): the two counts of its
   path's writes to what style and layout read, and the task and the decisions of a world whose layout ends with them. */
typedef struct {
    uint64_t cascade, layout;
    int64_t  task;
    int      decisions;
} LjInputs;

/* Answers per chunk of the job's answer storage. Chunks never move, so a slot's pointer survives the table's
   growth; they are freed with the job or its shed. */
#define LJ_ANSWER_CHUNK ((size_t)64)

/* A LAYOUT_Q_SCROLL_BARS answered, and as an activation ends what it holds in no trial. */
typedef struct { LayoutQuestion q; bool found, has; } LjBar;
/* The bars the last layout left container `of`, as the job read them first after write `write` (scroll_bars.c's pairs). */
typedef struct { const lxb_dom_node_t *of; int bars; uint32_t write; } LjLast;

struct LayoutJob {
    LjEntry  *stack;
    size_t    n, cap;
    size_t    base;      /* the innermost open drive's mark; entries below it belong to drives further out */
    unsigned  nest;      /* computing LAYOUT_Q_BF_BOX entries above `base` */
    unsigned  drives;    /* drives open on this job */
    size_t    rules;     /* style rules a resting drive's author matches may still test in this activation */
    size_t    emits;     /* rules its author origin's emission may still write in this activation */
    int64_t   work_end;     /* the count of the thread's work (engine_thread_work) at which a resting drive's activation has spent its own */
    bool      resting;   /* a resting drive is open, as the job's outermost */
    bool      undrained; /* …and its begin spent an allowance computing the last activation's questions, or the styles a restyle
                            let go */
    LjSlot   *memo;
    LjAnswer **answers;   /* chunks of LJ_ANSWER_CHUNK, owned */
    size_t    answer_chunks, answer_cap, answer_used;
    LjAnswer *answer_free;   /* the first that no slot holds, each naming the next */
    size_t    memo_cap;  /* a power of two, or zero before the first answer */
    size_t    memo_used;
    uint64_t  gen;       /* starts at 1, so a zeroed slot is never live */
    uint64_t  rests;
    LjRun              *run;       /* the innermost body run, on its driver's frame, or NULL */
    LjScratch          *scratch;   /* the newest block a body's run holds */
    LayoutJobCommit    *commit;    /* the innermost commit, on its body's frame, or NULL */
    LayoutJobHold      *hold;      /* the innermost object held for an unwind, on its body's frame, or NULL */
    int64_t             kept_bytes;   /* the C heap bytes the commits and the job's own tables left live */
    const char *drive_file;   /* the innermost open drive's site */
    int         drive_line;
    const LjFinding *finding;   /* on the C stack of who asks */
    SizingContexts sizing;   /* core/layout/sizing_context.h's, which the memo and the records below are read under */
    FlowPlacementRecord placement;   /* core/layout/flow_placement.h's three facts, for this job */
    CssCascadeRecord    cascade;     /* core/css/css_cascade_pass.h's cascaded values, for this job */
    CountersAttachmentRecord counters; /* core/layout/counters_attachment_context.h's walks, for this job */
    ControlTextRecord   control_texts; /* core/layout/control_text.h's texts, for this job; a shed keeps them */
    LayoutCosts         costs;       /* core/layout/layout_cost.h's nodes; a shed keeps them */
    LayoutMarks         marks;       /* core/layout/layout_marks.h's, as the costs name them */
    LineBoxRecord       line_boxes;  /* core/layout/line_box.h's fills, for this job */
    IntrinsicSizeRecord intrinsic;   /* core/layout/intrinsic_size.h's measurements, for this job */
    KeptPaint           paint;       /* the last whole paint read off these answers */
    StyleWriteLog       style_writes;
    SelectorUndet       decline;     /* a resting match's decline, borrowed, until layout_job_fork keeps it */
    SelectorPred        kept;        /* the decline's predicate, owned until its fork is answered */
    LayoutJob          *alive_prev, *alive_next;   /* the driven jobs alive, for layout_job_held */
    int64_t             own;         /* the C heap bytes of the job's own allocation */
    int64_t             held;        /* …and with what its activations left live */
    int64_t             shed_at;     /* `held` when it was last shed, 0 before */
    size_t              live_at_enter;
    bool                checking;    /* lj_checking */
    LjBar              *bars;        /* the scroll bars answered that scroll_bars_keep has not been told of, owned */
    size_t              bars_n, bars_cap;
    LjLast             *lasts;       /* owned; a shed keeps them */
    size_t              lasts_n, lasts_cap;
    const LayoutJob    *checked;     /* the job a checking one computes an answer of again, whose `lasts` are its own */
    bool                placing;     /* that one computes the walks above the answer's box, which the first may not have asked */
    LjInputs            inputs;      /* what its answers read, as its last activation ended; meaningful where `left` */
    bool                left;        /* an activation ended since it was made or restarted */
    uint64_t            takes;       /* how many steps took it from its flow */
    bool                picture;     /* layout_job_take_for_picture's, until layout_job_take takes it */
    bool                provisional, supposed;   /* layout_job_provisional's */
    const Flow         *flow;        /* the flow whose step entered it, NULL before its first activation */
};

/* The job whose activation holds the thread, entered by its driver. A fact about the current C activation, never
   about a flow: `layout_job_leave` asserts the entered job is empty before the thread is given back, so it carries
   no state from one flow's activation into another's. */
STATIC_ACTIVATION static LayoutJob *g_entered;
/* A registry read only by the session (layout_job_held's RAM census, layout_job_resting's shed list); each job
   records the flow whose step entered it, and a layout read reaches a job from that flow's step, never from here. */
STATIC_REGISTRY static size_t     g_alive;
STATIC_REGISTRY static LayoutJob *g_alive_head;
static long       g_sheds;
static int64_t    g_shed_bytes;
static int64_t    g_shed_placement_bytes;   /* what the kept placement records asked for, summed over the sheds */

/* Every layout read happens inside an entered job: a step machine owning a driven job enters it before laying
   out, so a read with none is an entry that does not, and the job is dereferenced on every path. */
static LayoutJob *lj_current(void)
{
    CHECK(g_entered != NULL, "layout was asked with no layout job entered. Every layout read happens inside an "
                             "entered job; BUILD the entry that reached here as a step machine owning a driven "
                             "job (layout_job_take, then layout_job_enter before its reads), as CSSOM VIEW §6's "
                             "members in core/dom/element_view.c are");
    return g_entered;
}

/* The job's own storage growing: what `stmt` leaves live is the job's, not a body's (LjRun). */
#define LJ_KEPT(job, stmt) do {                                    \
    int64_t lj_live_ = (int64_t)c_alloc_live();                    \
    stmt;                                                          \
    (job)->kept_bytes += (int64_t)c_alloc_live() - lj_live_;             \
} while (0)

/* Counts what `job` did, where it is a run's and not one a dev build checks an answer in. */
#define LJ_COUNT(job, row, n) do { if (!(job)->checking) METRIC_ADD(row, n); } while (0)

/* ---- the memo ------------------------------------------------------------------------------------------- */

static size_t lj_hash(const lxb_dom_element_t *el, LayoutQuestionKind kind, unsigned code, unsigned v, size_t cap)
{
    uint64_t h = (uint64_t)(uintptr_t)el * 0x9E3779B97F4A7C15ull ^
                 ((uint64_t)v << 40 | (uint64_t)code << 8 | (uint64_t)kind) * 0xC2B2AE3D27D4EB4Full;

    return (size_t)(h ^ (h >> 29)) & (cap - 1);
}

static LjSlot *lj_probe(LjSlot *tab, size_t cap, uint64_t gen, LayoutQuestion q, unsigned v)
{
    size_t i = lj_hash(q.element, q.kind, q.code, v, cap);

    while (tab[i].gen == gen &&
           (tab[i].el != q.element || tab[i].kind != q.kind || tab[i].code != q.code || tab[i].v != v))
        i = (i + 1) & (cap - 1);
    return &tab[i];
}

/* Whether paid slot `s`'s answer holds in the current context. */
static bool lj_holds(const LayoutJob *job, const LjSlot *s)
{
    LjFinding f = { .outer = job->finding, .slot = s };
    bool holds;

    if (s->kind != LAYOUT_Q_SCROLL_BARS) return sizing_reads_hold(s->reads);
    ((LayoutJob *)job)->finding = &f;
    holds = sizing_reads_hold(s->reads);
    ((LayoutJob *)job)->finding = f.outer;
    return holds;
}

/* The slot of `q` in the current context: the one computing it here, else the first whose answer holds here. NULL where there is
   neither, with `*v` the number a new one takes. In a residency span several may hold whose answers a shed released: one that
   was computed here is taken before one that was not, since computing another's again asks for what is open around this one. */
static LjSlot *lj_find(const LayoutJob *job, LayoutQuestion q, unsigned *v)
{
    LjSlot *other = NULL;
    unsigned at = 0;

    for (*v = 0; job->memo_cap != 0; ++*v) {
        LjSlot *s = lj_probe(job->memo, job->memo_cap, job->gen, q, *v);

        if (s->gen != job->gen) break;
        if (s->open ? s->at != job->sizing.current : !s->paid || !lj_holds(job, s)) continue;
        if (s->open && other != NULL) continue;
        if (s->open || s->a != NULL || s->at == job->sizing.current || !thread_work_residency_open()) return s;
        if (other == NULL) {
            other = s;
            at = *v;
        }
    }
    if (other != NULL) *v = at;
    return other;
}

/* The two §9.4.1 kinds, which the `_layoutBf*` census counts among the `_layoutStacked*` asks. */
static bool lj_is_bf(LayoutQuestionKind kind)
{
    return kind == LAYOUT_Q_BF_BOX || kind == LAYOUT_Q_BF_WALK;
}

static void lj_memo_grow(LayoutJob *job)
{
    size_t cap = job->memo_cap != 0 ? job->memo_cap * 2 : 64, i;
    LjSlot *tab = lexbor_calloc(cap, sizeof *tab);

    CHECK(tab != NULL, "a layout job's memo could not grow");
    for (i = 0; i < job->memo_cap; i++) {
        if (job->memo[i].gen != job->gen) continue;
        *lj_probe(tab, cap, job->gen, layout_question(job->memo[i].kind, (lxb_dom_element_t *)job->memo[i].el,
                                                      job->memo[i].code), job->memo[i].v) = job->memo[i];
    }
    free(job->memo);
    job->memo = tab;
    job->memo_cap = cap;
}

/* The blocks of `b` before `end`, freed. */
static void lj_storage_free(LjStorage *b, const LjStorage *end)
{
    while (b != end) {
        LjStorage *next = b->next;

        free(b);
        b = next;
    }
}

/* The storage for the next memoized answer: one a reopened question gave back, or the chunks' next. It lives until the job is freed
   or shed. */
static LayoutAnswer *lj_answer_alloc(LayoutJob *job)
{
    size_t c = job->answer_used / LJ_ANSWER_CHUNK;

    if (job->answer_free != NULL) {
        LjAnswer *cell = job->answer_free;

        job->answer_free = cell->next;
        return &cell->a;
    }
    if (c == job->answer_chunks) {
        if (job->answer_chunks == job->answer_cap) {
            size_t cap = job->answer_cap != 0 ? job->answer_cap * 2 : 16;
            LjAnswer **v;

            LJ_KEPT(job, v = lexbor_realloc(job->answers, cap * sizeof *v));
            CHECK(v != NULL, "a layout job's answer storage could not grow");
            job->answers = v;
            job->answer_cap = cap;
        }
        LJ_KEPT(job, job->answers[c] = lexbor_malloc(LJ_ANSWER_CHUNK * sizeof **job->answers));
        CHECK(job->answers[c] != NULL, "a layout job's answer storage could not grow");
        job->answer_chunks++;
    }
    return &job->answers[c][job->answer_used++ % LJ_ANSWER_CHUNK].a;
}

/* Frees every answer, `shed` where the job goes on: a slot that held one then says no more of it than its digest. */
static void lj_answers_free(LayoutJob *job, bool shed)
{
    size_t i;

    for (i = 0; i < job->memo_cap; i++) {
        LjSlot *s = &job->memo[i];

        if (s->gen != job->gen) continue;
        if (shed && s->a != NULL) s->was = layout_answer_digest(s->kind, s->a);
        s->a = NULL;
        lj_storage_free(s->storage, NULL);
        s->storage = NULL;
    }
    for (i = 0; i < job->answer_chunks; i++) free(job->answers[i]);
    free(job->answers);
    job->answers = NULL;
    job->answer_free = NULL;
    job->answer_chunks = job->answer_cap = job->answer_used = 0;
}

/* ---- the stack ------------------------------------------------------------------------------------------ */

static void lj_entry_push(LayoutJob *job, LayoutQuestion q, unsigned v)
{
    if (job->n == job->cap) {
        size_t cap = job->cap != 0 ? job->cap * 2 : 64;
        LjEntry *stack;

        LJ_KEPT(job, stack = lexbor_realloc(job->stack, cap * sizeof *stack));
        CHECK(stack != NULL, "a layout job's question stack could not grow");
        job->stack = stack;
        job->cap = cap;
    }
    job->stack[job->n].q = q;
    job->stack[job->n].state = LJ_SUSPENDED;
    job->stack[job->n].staged = job->stack[job->n].resumed = false;
    job->stack[job->n].ctx = job->stack[job->n].outer = job->sizing.current;
    job->stack[job->n].v = v;
    job->stack[job->n].reads = 0;
    job->stack[job->n].storage = job->stack[job->n].held = NULL;
    job->n++;
}

/* The memo slot `v` of `q`, made where there is none. A slot made moves the others. */
static LjSlot *lj_slot_for_write(LayoutJob *job, LayoutQuestion q, unsigned v)
{
    LjSlot *s;

    if (job->memo_used * 2 >= job->memo_cap) LJ_KEPT(job, lj_memo_grow(job));
    s = lj_probe(job->memo, job->memo_cap, job->gen, q, v);
    if (s->gen != job->gen) {
        memset(s, 0, sizeof *s);
        s->el = q.element;
        s->kind = q.kind;
        s->code = q.code;
        s->v = v;
        s->gen = job->gen;
        job->memo_used++;
    }
    return s;
}

/* The element whose box `q` is about: a table question may name an anonymous table by its first part. */
static lxb_dom_element_t *lj_about(LayoutQuestion q)
{
    return q.kind == LAYOUT_Q_TABLE_WIDTHS || q.kind == LAYOUT_Q_TABLE_HEIGHTS ? table_ref_key_holder(q.element) : q.element;
}

/* Pushes stacked question `q`, asked in the current context, suspended for its drive, and opens its memo slot `v`. */
static void lj_push_stacked(LayoutJob *job, LayoutQuestion q, unsigned v)
{
    LjSlot *s = lj_slot_for_write(job, q, v);
    const SizingContext asked = job->sizing.current;

    DCHECK(!s->open && s->a == NULL, "a stacked layout question was pushed that is on the stack or answered already");
    s->open = true;
    /* A paid one whose answer a shed released is computed in the context it was in, whoever asks for it (lj_rederive). */
    if (!s->paid) s->at = asked;
    if (s->cost == 0) s->cost = layout_cost_question(q, v, lj_about(q));
    job->sizing.current = s->at;
    lj_entry_push(job, q, v);
    job->sizing.current = asked;
}

/* The answered question of `s` does not stand after a write: it is asked again in its slot, and its next answer is compared with
   this one, so what was computed from it stands where the two are the same. */
static void lj_reopen(LayoutJob *job, LjSlot *s)
{
    DCHECK(s->paid && !s->open, "a layout question was asked again that was not answered");
    if (s->a != NULL) {
        LjAnswer *cell = (LjAnswer *)s->a;

        s->was = layout_answer_digest(s->kind, s->a);
        cell->next = job->answer_free;
        job->answer_free = cell;
        s->a = NULL;
    }
    LJ_KEPT(job, lj_storage_free(s->storage, NULL));
    s->storage = NULL;
    LJ_COUNT(job, asked_again, 1);
    s->paid = false;
    s->again = true;
    s->changed = layout_cost_changed(s->cost);
    layout_cost_restart(s->cost);
}

/* Whether every entry is suspended: the one shape a job may keep across a rest. */
static bool lj_all_suspended(const LayoutJob *job)
{
    size_t i;

    for (i = 0; i < job->n; i++)
        if (job->stack[i].state != LJ_SUSPENDED) return false;
    return true;
}

/* ---- driven jobs ---------------------------------------------------------------------------------------- */

/* The empty job's fields past the zeroed allocation: the state lj_new makes and lj_restart returns to. */
static void lj_init(LayoutJob *job)
{
    job->gen = 1;
    job->decline.over = JS_UNDEFINED;
    selector_pred_init(&job->kept);
}

/* Releases everything the job owns and leaves its fields dangling; the job's allocation and its alive links stay. */
static void lj_release(LayoutJob *job)
{
    sizing_contexts_release(&job->sizing);
    flow_placement_record_release(&job->placement);
    counters_attachment_record_release(&job->counters);
    control_text_record_release(&job->control_texts);
    line_box_record_release(&job->line_boxes);
    intrinsic_size_record_release(&job->intrinsic);
    layout_costs_release(&job->costs);
    layout_marks_release(&job->marks);
    kept_paint_release(&job->paint);
    lj_answers_free(job, false);
    for (size_t i = 0; i < job->n; i++) lj_storage_free(job->stack[i].storage, NULL);
    free(job->stack);
    free(job->memo);
    free(job->bars);
    free(job->lasts);
    css_cascade_record_release(&job->cascade);
    style_write_log_release(&job->style_writes);
}

/* Returns a left, resting job to the empty state lj_new makes, keeping its allocation, its alive links, the
   flow that entered it and its cascade record's mode (layout_job_take_after_change). A fork's arms continue from here
   (layout_job_fork): the sibling's clone is empty, so the asking arm and a replay re-derive from the same state
   rather than from the memo, records and suspended questions their own path left, which would charge work the
   sibling's recording did not. */
static void lj_restart(LayoutJob *job)
{
    LayoutJob *prev = job->alive_prev, *next = job->alive_next;
    const Flow *flow = job->flow;
    int64_t own = job->own;
    bool after_change = job->cascade.after_change, picture = job->picture;

    DCHECK(job != g_entered, "a layout job was restarted while its activation holds the thread");
    DCHECKF(lj_all_suspended(job) && job->drives == 0 && !job->resting,
            "a layout job was restarted with a computing question on its stack of %zu or %u drives open; a fork "
            "is answered only with its job left", job->n, job->drives);
    DCHECK(!job->decline.undetermined && !job->kept.held,
           "a layout job was restarted holding a decline; its fork settles and releases the predicate first");
    lj_release(job);
    memset(job, 0, sizeof *job);
    lj_init(job);
    job->alive_prev = prev;
    job->alive_next = next;
    job->flow = flow;
    job->own = job->held = own;
    job->cascade.after_change = after_change;
    job->picture = picture;
}

static LayoutJob *lj_new(void)
{
    size_t live = c_alloc_live();
    LayoutJob *job = lexbor_calloc(1, sizeof *job);

    CHECK(job != NULL, "a layout job could not be allocated");
    lj_init(job);
    job->own = job->held = (int64_t)c_alloc_live() - (int64_t)live;
    job->alive_next = g_alive_head;
    if (g_alive_head != NULL) g_alive_head->alive_prev = job;
    g_alive_head = job;
    g_alive++;
    METRIC_ADD(jobs_step, 1);
    return job;
}

void layout_job_discard(LayoutJob *job)
{
    DCHECK(job != NULL, "no layout job was freed");
    DCHECK(job != g_entered, "a layout job was freed while its activation still holds the thread");
    DCHECKF(lj_all_suspended(job) && job->drives == 0,
            "a layout job was freed with a computing question on its stack of %zu or %u drives open; a driver "
            "frees its job only after leaving it, and leaving asserts neither", job->n, job->drives);
    DCHECK(!job->decline.undetermined && !job->kept.held,
           "a layout job was freed holding an unanswered decline — its step machine's teardown releases the kept "
           "predicate (lj_step_destroy), and a borrowed one never outlives the activation that declined");
    DCHECK(g_alive > 0, "a layout job was freed with no driven job alive");
    g_alive--;
    if (job->alive_prev != NULL) job->alive_prev->alive_next = job->alive_next;
    else g_alive_head = job->alive_next;
    if (job->alive_next != NULL) job->alive_next->alive_prev = job->alive_prev;
    lj_release(job);
    free(job);
}

/* The one policy of how long a flow's layout is kept: until an input is written (layout_input_written and the cascade's
   two), and in a world that forks also no longer than the task whose page code asked, nor past a decision.
   A world that forks nothing keeps it from step to step and frame to frame, so the pointer's next event, the next
   frame and the page's next read find the last layout, as a browser's do. A world that forks is one of thousands, each
   layout is megabytes, and what its path paid for is in the job alone: an arm starts with none, so its parent and a
   replay of either drop theirs where the arm leaves. On the saved front page of a news site no forking world asked
   after its task what it had already laid out, and up to eleven of them laid out the one page: what is left to save
   there is sharing between worlds, not keeping. */
static bool lj_outlives_task(void)
{
    return !engine_session_forks();
}

static LjInputs lj_inputs_now(void)
{
    const Flow *f = flow_running();
    LjInputs in = { 0 };

    if (f == NULL) return in;
    (void)flow_running_cascade_writes(&in.cascade);
    in.layout = f->pc.layout_inputs;
    if (!lj_outlives_task()) {
        in.task = f->pc.task_at;
        in.decisions = decide_cursor();
    }
    return in;
}

/* Whether what `job`'s answers read is as it was when its last activation ended. */
static bool lj_inputs_stand(const LayoutJob *job)
{
    const LjInputs a = job->inputs, b = lj_inputs_now();

    return a.cascade == b.cascade && a.layout == b.layout && a.task == b.task && a.decisions == b.decisions;
}

/* Whether the running flow may hold a layout between two steps now. */
static bool lj_may_keep(void)
{
    return flow_running() != NULL && (lj_outlives_task() || engine_page_code_on_stack());
}

bool layout_job_kept(void)
{
    LayoutJob *const *slot = flow_running_layout();

    return slot != NULL && *slot != NULL && lj_may_keep() && lj_inputs_stand(*slot);
}

static LayoutJob *lj_take(bool picture)
{
    LayoutJob **slot = flow_running_layout(), *job;

    if (!layout_job_kept() || ((*slot)->provisional && !picture)) {
        flow_running_layout_drop();
        job = lj_new();
    } else {
        job = *slot;
        *slot = NULL;
        job->takes++;
        METRIC_ADD(jobs_kept, 1);
    }
    job->picture = picture;
    return job;
}

LayoutJob *layout_job_take(void) { return lj_take(false); }
LayoutJob *layout_job_take_for_picture(void) { return lj_take(true); }

bool layout_job_for_picture(void) { return g_entered != NULL && g_entered->picture; }

void layout_job_provisional(bool supposed)
{
    DCHECK(g_entered != NULL && g_entered->picture, "a test was answered for the picture under a layout page code asked for");
    g_entered->provisional = true;
    if (supposed) g_entered->supposed = true;
}

void layout_job_told_page(void)
{
    if (g_entered != NULL && g_entered->supposed) flow_mark_supposed();
}

CssCascadeRecord *layout_job_cascade_of(LayoutJob *job) { return &job->cascade; }

LayoutJob *layout_job_take_after_change(void)
{
    LayoutJob *job = lj_new();

    job->cascade.after_change = true;
    job->picture = true;   /* a style change event is the document's own, whoever caused it */
    return job;
}

void layout_job_release(LayoutJob *job)
{
    LayoutJob **slot = flow_running_layout();

    DCHECK(job != NULL, "no layout job was released");
    /* A question left suspended is another step's, and one after a fork or a decline is no answer to keep. */
    if (slot == NULL || job->flow != flow_running() || !job->left || job->n != 0 || layout_job_declined(job) ||
        job->cascade.after_change || !lj_may_keep() || !lj_inputs_stand(job)) {
        layout_job_discard(job);
        return;
    }
    flow_running_layout_drop();
    *slot = job;
}

void layout_job_restyled(LayoutJob *job, lxb_dom_element_t *el)
{
    DCHECK(job != g_entered && job->left && job->n == 0,
           "a layout job was restyled that is entered or holds a question; a flow keeps one with neither");
    css_cascade_record_restyle(&job->cascade, el);
    flow_placement_record_restyled(&job->placement);
}

void layout_job_inputs_moved(LayoutJob *job)
{
    job->inputs = lj_inputs_now();
    job->cascade.stamped = false;
}

bool layout_job_box_written(LayoutJob *job, lxb_dom_element_t *el)
{
    const size_t live = c_alloc_live();

    DCHECK(job != g_entered && job->left && job->n == 0,
           "a layout job lost its answers that is entered or holds a question; a flow keeps one with neither");
    if (job->counters.n != 0 || !css_cascade_record_boxes_written(&job->cascade, el)) return false;
    layout_marks_write(&job->marks, el);
    kept_paint_release(&job->paint);
    job->held += (int64_t)c_alloc_live() - (int64_t)live;
    return true;
}

bool layout_job_boxes_written(LayoutJob *job, const ElementTable *reached)
{
    for (size_t i = 0; i < reached->cap; i++)
        if (reached->v[i] != NULL && !layout_job_box_written(job, reached->v[i])) return false;
    return true;
}

bool layout_job_kept_names(const lxb_dom_element_t *el)
{
    const LayoutJob *job;

    DCHECK(layout_job_kept(), "what a kept layout names was asked with none kept");
    job = *flow_running_layout();
    return css_cascade_record_names(&job->cascade, el) || layout_marks_name(&job->marks, el) ||
           style_write_log_names(&job->style_writes, el) || element_table_has(&job->paint.written, el) ||
           element_table_has(&job->paint.above, el);
}

KeptPaint *layout_job_kept_paint(LayoutJob *job) { return &job->paint; }
StyleWriteLog *layout_job_style_writes(LayoutJob *job) { return &job->style_writes; }
KeptPaint *layout_job_entered_paint(void) { return &lj_current()->paint; }

void layout_input_written(void)
{
    flow_running_layout_written();
}

void layout_job_enter(LayoutJob *job)
{
    DCHECK(job != NULL, "no layout job was entered");
    DCHECK(g_entered == NULL,
           "a layout job was entered while another job's activation holds the thread — layout runs no page "
           "code, so a second driver can only be reached from inside the first one's activation");
    DCHECK(job->flow == NULL || job->flow == flow_running(),
           "a layout job was entered by a flow other than the one whose step entered it before — a job lives in "
           "one member's step state and a fork gives the arm its own, so the shed's order reads the wrong rank");
    DCHECKF(!job->left || lj_inputs_stand(job),
            "a layout job was entered again after an input of its answers was written: cascade inputs %llu, layout "
            "inputs %llu and %d decisions at its last activation's end, now %llu, %llu and %d. A step rests writing "
            "nothing it read, or releases the job before it writes or asks",
            (unsigned long long)job->inputs.cascade, (unsigned long long)job->inputs.layout, job->inputs.decisions,
            (unsigned long long)lj_inputs_now().cascade, (unsigned long long)lj_inputs_now().layout,
            lj_inputs_now().decisions);
    g_entered = job;
    job->flow = flow_running();
    job->live_at_enter = c_alloc_live();
}

/* Tells of the bars found in no trial, which are their containers' until the next layout. One answered in a trial alone waits
   for what that finds. */
static void lj_keep_bars(LayoutJob *job)
{
    size_t kept = 0;

    for (size_t i = 0; i < job->bars_n; i++) {
        if (job->bars[i].found) scroll_bars_keep(job->bars[i].q, job->bars[i].has);
        else job->bars[kept++] = job->bars[i];
    }
    job->bars_n = kept;
}

void layout_job_leave(LayoutJob *job)
{
    const bool keeps = !job->checking && !job->cascade.after_change;

    DCHECK(g_entered == job, "a layout job was left by a driver that did not enter it");
    DCHECKF(lj_all_suspended(job) && job->drives == 0,
            "a layout job was left with a computing question on its stack of %zu or %u drives open; a rest "
            "point taken now would carry live C-stack state, where only suspended questions may cross one",
            job->n, job->drives);
    DCHECKF(job->sizing.current == 0 && job->sizing.frame == NULL,
            "a layout job was left inside sizing context %u or a computation; each ends in the frame that began it",
            (unsigned)job->sizing.current);
    DCHECK(job->run == NULL && job->scratch == NULL && job->commit == NULL && job->hold == NULL,
           "a layout job was left with a body running, a scratch block held or a commit open; each ends in the frame "
           "that began it or at the unwind of its body's run");
    DCHECK(!thread_work_residency_open(), "a layout job was left inside a residency span; a paid key's "
                                          "re-derivation ends at the ask that opened it");
    for (size_t i = 0; keeps && i < job->bars_n; i++) job->bars[i].found = layout_job_found_bar(job->bars[i].q, &job->bars[i].has);
    g_entered = NULL;
    job->held += (int64_t)c_alloc_live() - (int64_t)job->live_at_enter;
    if (keeps) lj_keep_bars(job);
    job->inputs = lj_inputs_now();
    job->left = true;
}

void layout_job_rested(LayoutJob *job)
{
    DCHECK(job != NULL && job != g_entered,
           "a layout job was reported resting while it is entered — a driver leaves its job before it yields");
    DCHECK(!job->decline.undetermined,
           "a layout job rests holding a borrowed decline — its value and strings are valid only until the next "
           "match, so the owning machine calls layout_job_fork before it yields");
    job->rests++;
    METRIC_ADD(job_rests, 1);
    JS_FlowStepRest();
}

static void *lj_step_clone(JSContext *ctx, void *root, void **cursors[], int ncursors)
{
    LayoutJob *src = root, *copy;

    (void)cursors;
    DCHECK(ncursors == 0, "a layout job holds no interior pointer a step machine may keep");
    DCHECK(src != g_entered && lj_all_suspended(src),
           "a layout job was forked while its activation holds the thread — a job is entered only inside one "
           "step re-entry, and no fork is taken inside layout");
    DCHECK(!src->decline.undetermined, "a layout job was forked holding a borrowed decline it never kept");
    /* The clone is an empty job, the state every arm continues from once its fork settles (lj_restart), in its
       cascade mode, plus the kept predicate: the fork the sibling answers at its next entry. */
    copy = lj_new();
    copy->cascade.after_change = src->cascade.after_change;
    copy->picture = src->picture;
    if (src->kept.held) {
        copy->kept = src->kept;
        copy->kept.over = JS_DupValue(ctx, src->kept.over);
        copy->kept.attr = JS_DupValue(ctx, src->kept.attr);
        copy->kept.operand = JS_DupValue(ctx, src->kept.operand);
    }
    return copy;
}

static void lj_step_destroy(JSContext *ctx, void *root)
{
    LayoutJob *job = root;

    selector_pred_release(ctx, &job->kept);
    layout_job_release(job);
}

const JSStepTreeOps layout_job_step_ops = { lj_step_clone, lj_step_destroy };

bool layout_job_holds_thread(void)
{
    return g_entered != NULL;
}

size_t layout_job_alive(void)
{
    return g_alive;
}

void layout_job_held(LayoutJobHeld *out)
{
    const LayoutJob *job;

    out->jobs = 0;
    out->bytes = 0;
    for (job = g_alive_head; job != NULL; job = job->alive_next) {
        out->jobs++;
        out->bytes += job->held;
    }
    DCHECKF(out->jobs == g_alive, "the list of driven jobs alive holds %zu and the count %zu — a job was made or "
            "freed past lj_new or layout_job_discard", out->jobs, g_alive);
    out->sheds = g_sheds;
    out->shed_bytes = g_shed_bytes;
    out->shed_placement_bytes = g_shed_placement_bytes;
}

LayoutJobResting *layout_job_resting(size_t *n)
{
    LayoutJobResting *out;
    LayoutJob *job;
    size_t k = 0;

    DCHECK(g_entered == NULL, "the resting layout jobs were asked for while a job's activation holds the thread");
    *n = 0;
    if (g_alive == 0) return NULL;
    out = malloc(g_alive * sizeof *out);
    CHECK(out != NULL, "the list of resting layout jobs could not be allocated");
    for (job = g_alive_head; job != NULL; job = job->alive_next) {
        if (layout_job_declined(job) || job->held < 2 * job->shed_at) continue;
        out[k].job = job;
        out[k].flow = job->flow;
        out[k].bytes = job->held;
        k++;
    }
    *n = k;
    return out;
}

size_t layout_job_shed(LayoutJob *job)
{
    size_t live = c_alloc_live(), freed;

    DCHECK(job != NULL && job != g_entered, "a layout job was shed that is not a resting driven job");
    DCHECKF(job->drives == 0 && job->sizing.current == 0 && !job->resting && lj_all_suspended(job),
            "a layout job was shed with %u drives open or inside sizing context %u — a job rests only after its "
            "driver left it", job->drives, (unsigned)job->sizing.current);
    DCHECK(!layout_job_declined(job),
           "a layout job was shed holding an unanswered decline, whose fork has not been taken");
    lj_answers_free(job, true);
    css_cascade_record_shed(&job->cascade);
    counters_attachment_record_release(&job->counters);
    line_box_record_shed(&job->line_boxes);
    intrinsic_size_record_shed(&job->intrinsic);
    freed = live - c_alloc_live();
    g_shed_placement_bytes += (int64_t)flow_placement_record_bytes(&job->placement);
    job->shed_at = job->held;
    job->held -= (int64_t)freed;
    g_sheds++;
    g_shed_bytes += (int64_t)freed;
    return freed;
}

/* Whether `job` is one lj_check_served computes a fresh answer in, which asks and counts inside its assert's span. */
static bool lj_checking(const LayoutJob *job) { return job->checking; }
bool layout_job_is_checking(void) { return g_entered != NULL && g_entered->checking; }

SizingContexts *layout_job_sizing_contexts(void)
{
    return g_entered != NULL ? &g_entered->sizing : NULL;
}

FlowPlacementRecord *layout_job_placement(void)
{
    return g_entered != NULL ? &g_entered->placement : NULL;
}

CssCascadeRecord *layout_job_cascade(void)
{
    return g_entered != NULL ? &g_entered->cascade : NULL;
}

CountersAttachmentRecord *layout_job_counters(void)
{
    return g_entered != NULL ? &g_entered->counters : NULL;
}

LayoutCosts *layout_job_costs(void)
{
    return g_entered != NULL ? &g_entered->costs : NULL;
}

LayoutMarks *layout_job_marks(void)
{
    return g_entered != NULL ? &g_entered->marks : NULL;
}

ControlTextRecord *layout_job_control_texts(void)
{
    return g_entered != NULL ? &g_entered->control_texts : NULL;
}

LineBoxRecord *layout_job_line_boxes(void)
{
    return g_entered != NULL ? &g_entered->line_boxes : NULL;
}

IntrinsicSizeRecord *layout_job_intrinsic_sizes(void)
{
    return g_entered != NULL ? &g_entered->intrinsic : NULL;
}

/* ---- the drive ------------------------------------------------------------------------------------------ */

void layout_job_drive_begin_at(LayoutJobDrive *d, const char *file, int line, struct apiclient_gap_site *gap)
{
    LayoutJob *job = lj_current();

    DCHECK(gap != NULL && gap->message != NULL, "a layout drive was begun with no record of its caller's gap");
    d->gap = gap;
    d->job = job;
    d->base = job->base;
    d->nest = job->nest;
    d->rests = false;
    d->file = file;
    d->line = line;
    d->outer_file = job->drive_file;
    d->outer_line = job->drive_line;
    job->drive_file = file;
    job->drive_line = line;
    job->base = job->n;
    job->nest = 0;
    job->drives++;
}

bool layout_job_drive_begin_resting(LayoutJobDrive *d)
{
    LayoutJob *job = g_entered;

    DCHECK(job != NULL,
           "a resting drive was begun with no step machine's job entered; only a driver that yields can rest");
    DCHECKF(job->drives == 0 && lj_all_suspended(job),
            "a resting drive was begun under %u open drives or over a computing question; it is its job's "
            "outermost drive, and every entry it finds is a question the last activation left", job->drives);
    d->job = job;
    d->base = job->base;
    d->nest = job->nest;
    d->rests = true;
    d->gap = NULL;   /* the outermost drive: `next`'s nested-drive DFAIL is never its own */
    d->file = __FILE__;
    d->line = __LINE__;
    d->outer_file = job->drive_file;
    d->outer_line = job->drive_line;
    job->drive_file = d->file;
    job->drive_line = d->line;
    job->base = 0;
    job->nest = 0;
    job->drives++;
    job->rules = rest_unit_items(REST_UNIT_CASCADE_RULES);
    job->emits = rest_unit_items(REST_UNIT_CASCADE_EMITS);
    job->work_end = engine_thread_work() + (int64_t)rest_unit_items(REST_UNIT_LAYOUT_WORK);
    job->resting = true;
    job->undrained = !(block_flow_drive_deferred(d) && cssom_restyled_ask());
    return !job->undrained;
}

/* Whether the activation is to rest: its engine work is spent, the cascade's two counts are, or a match declined.
   Layout's own rest point is the work alone: its host work is charged in the opcode unit as it happens
   (core/timing/thread_work.h), so an activation rests at the first check after it has charged its allowance. */
static bool lj_allowance_spent(const LayoutJob *job)
{
    return job->rules == 0 || job->emits == 0 || layout_job_declined(job) || engine_thread_work() >= job->work_end;
}

bool layout_job_drive_pending(const LayoutJobDrive *d)
{
    DCHECK(d->job == lj_current(), "a drive was asked about under a job other than the one it began on");
    return d->job->n > d->job->base;
}

bool layout_job_deferred(void)
{
    const LayoutJob *job = lj_current();

    return job->n > job->base && job->stack[job->n - 1].state == LJ_SUSPENDED;
}

#if APICLIENT_DEV
/* How many bodies ran in the page's jobs and in the checks of them (lj_check_served), and what the second may come to while the
   check under way goes on. */
STATIC_INSTRUMENT static long long g_bodies, g_bodies_checking, g_bodies_may_check;
#endif

/* Whether `job` computes a check that has run for as long as it may, which is given up between two bodies. */
static bool lj_check_spent(const LayoutJob *job)
{
#if APICLIENT_DEV
    return job->checking && job->drives == 1 && g_bodies_checking >= g_bodies_may_check;
#else
    (void)job;
    return false;
#endif
}

bool layout_job_drive_spent(const LayoutJobDrive *d)
{
    DCHECK(d->job == lj_current(), "a drive was asked about under a job other than the one it began on");
    return d->rests ? lj_allowance_spent(d->job) : lj_check_spent(d->job);
}

/* Whether a box is deferred because a resting drive spent its allowance. Only while the resting drive is the
   innermost: a drive nested inside a body computes what it defers before returning, so deferring there buys
   no rest. */
static bool lj_quota_spent(const LayoutJob *job)
{
    return job->resting && job->drives == 1 && lj_allowance_spent(job);
}

bool layout_job_allowance_spent(void)
{
    return lj_quota_spent(lj_current());
}

/* An allowance is about to be taken from the innermost resting drive. A take is engine work: no assert's
   condition and no dev-only region makes one, since its count would move a dev build's rests alone. A dev
   region that lays out (a second derivation) opens a nested drive, under which nothing is taken. */
#define LJ_TAKE_PRICED() \
    DCHECK_PRICED("a resting drive's allowance was taken inside an unpriced span — an assert's condition or a " \
                  "dev-only region that lays out without a nested drive of its own")

bool layout_job_rests_innermost(void)
{
    LayoutJob *job = lj_current();

    return job->resting && job->drives == 1;
}

void layout_job_line_items_charge(size_t n)
{
    LayoutJob *job = lj_current();

    thread_work_charge(THREAD_WORK_LAYOUT_LINE, n);
    if (job->resting && job->drives == 1) LJ_COUNT(job, line_items, n);
}

void layout_job_line_metrics_charge(size_t n)
{
    (void)lj_current();
    thread_work_charge(THREAD_WORK_LAYOUT_LINE, n * THREAD_WORK_LINE_ITEMS_PER_METRIC);
}

void layout_job_served_begin(LayoutJobServed *s, const char *asker)
{
#if APICLIENT_DEV
    ThreadWorkCensus tw;

    DCHECK(s != NULL && asker != NULL, "a served read was bracketed with no record or no asker named");
    thread_work_census(&tw);
    s->asker = asker;
    s->box = tw.charged_input[THREAD_WORK_LAYOUT_BOX];
    s->line = tw.charged_input[THREAD_WORK_LAYOUT_LINE];
    s->rules = tw.charged_input[THREAD_WORK_SELECTOR_MATCH];
#else
    (void)s; (void)asker;
#endif
}

void layout_job_served_end_at(const LayoutJobServed *s, const char *file, int line)
{
#if APICLIENT_DEV
    ThreadWorkCensus tw;

    thread_work_census(&tw);
    DCHECKF(tw.charged_input[THREAD_WORK_LAYOUT_BOX] == s->box && tw.charged_input[THREAD_WORK_LAYOUT_LINE] == s->line
                && tw.charged_input[THREAD_WORK_SELECTOR_MATCH] == s->rules,
            "%s:%d read layout as served and computed it: %llu box questions, %llu line items and %llu selector steps "
            "inside the read. %s asks what this read needs under its resting drive before the read; ask the "
            "missing producer there",
            file, line, (unsigned long long)tw.charged_input[THREAD_WORK_LAYOUT_BOX] - s->box,
            (unsigned long long)tw.charged_input[THREAD_WORK_LAYOUT_LINE] - s->line,
            (unsigned long long)tw.charged_input[THREAD_WORK_SELECTOR_MATCH] - s->rules, s->asker);
#else
    (void)s; (void)file; (void)line;
#endif
}

bool layout_job_rule_take(void)
{
    LayoutJob *job = lj_current();

    DCHECK(job->resting && job->drives == 1,
           "an author match's rule was taken from a resting drive's allowance with no resting drive innermost "
           "— only a resting build asks, and a build under any other drive runs to completion");
    if (lj_quota_spent(job)) return false;
    LJ_TAKE_PRICED();
    job->rules--;
    return true;
}

void layout_job_decline(const SelectorUndet *u)
{
    LayoutJob *job = lj_current();

    DCHECK(job->resting && job->drives == 1,
           "an author match declined into a job with no resting drive innermost — only a resting build passes a "
           "record to keep a decline in");
    DCHECK(u->undetermined && u->forkable, "a decline was kept that no fork can realise");
    DCHECK(!layout_job_declined(job),
           "an author match declined while the job still holds an unanswered decline — the first stops every "
           "allowance, so a second match ran under a drive that should have stopped");
    job->decline = *u;
}

bool layout_job_declined(const LayoutJob *job)
{
    return job->decline.undetermined || job->kept.held;
}

int layout_job_fork(JSContext *ctx, JSStepHdr *hdr, LayoutJob *job)
{
    int arm, rc;

    DCHECK(job != NULL && job != g_entered, "a layout job forked while its activation holds the thread");
    if (job->decline.undetermined) {
        /* Kept before the fork: the borrowed record is valid only until the next match, and the fork parks. */
        selector_pred_keep(ctx, &job->kept, &job->decline);
        memset(&job->decline, 0, sizeof job->decline);
        job->decline.over = JS_UNDEFINED;
    }
    if (!job->kept.held) return 0;
    /* Completion 0 is "does not hold", the arm the match already ran under, and the arm a run with no forking
       policy takes.
       Named residual. Not covered: the real arm is unstated, though a value with an example has bytes the
       predicate could be run on, so the arm its example fails keeps the example. Next diff: the example's
       ToString supplied to one match at the value seam, so the real arm is stated and the other arm's example
       contradicted (concolic_contradict_example). Absence shows as: a world reporting the unknown's example
       where it took the arm that example fails. */
    rc = step_fork_run(ctx, hdr, job->kept.over, job->kept.key, 2, JS_OUTCOME_REAL_UNSTATED, &arm);
    if (rc) return rc;
    DCHECKF(arm == 0 || arm == 1, "a §6 predicate's fork answered completion %d of the two it declared", arm);
    /* The arm is now settled in the flow's constraint, where the value seam reads it when the match runs again. */
    selector_pred_settle(ctx, &job->kept, arm == 1);
    selector_pred_release(ctx, &job->kept);
    lj_restart(job);
    return 0;
}

int layout_job_activate(JSContext *ctx, JSStepHdr *hdr, LayoutJob *job, LayoutJobRun run, void *arg)
{
    LayoutJobDrive d;
    bool done;
    int rc = layout_job_fork(ctx, hdr, job);

    if (rc) return rc;
    rest_unit_begin(REST_UNIT_LAYOUT_WORK);
    layout_job_enter(job);
    done = layout_job_drive_begin_resting(&d) && run(ctx, arg, &d);
    layout_job_drive_end(&d);
    layout_job_leave(job);
    rest_unit_end();
    if (layout_job_declined(job)) {
        DCHECK(!done, "a step's layout run answered done over a match that declined, so it read a style no arm of "
                      "that match's fork decided");
        rc = layout_job_fork(ctx, hdr, job);
        return rc ? rc : JS_STEP_YIELD;
    }
    if (done) return 0;
    layout_job_rested(job);
    return JS_STEP_YIELD;
}

bool layout_job_parse_take(void)
{
    LayoutJob *job = lj_current();

    DCHECK(job->resting && job->drives == 1,
           "a style sheet parse step was taken from a resting drive's allowance with no resting drive innermost "
           "— only a resting build asks, and a build under any other drive runs to completion");
    return !lj_quota_spent(job);
}

bool layout_job_emit_take(void)
{
    LayoutJob *job = lj_current();

    DCHECK(job->resting && job->drives == 1,
           "a rule of the author origin's emission was taken from a resting drive's allowance with no resting "
           "drive innermost — only a resting build asks, and a build under any other drive runs to completion");
    if (lj_quota_spent(job)) return false;
    LJ_TAKE_PRICED();
    job->emits--;
    return true;
}

bool layout_job_drive_next(LayoutJobDrive *d, LayoutQuestion *q, size_t *at)
{
    LayoutJob *job = d->job;
    LjEntry *e;

    DCHECK(job == lj_current(), "a drive was continued under a job other than the one it began on");
    if (job->n == job->base) return false;
    e = &job->stack[job->n - 1];
    DCHECKF(e->state == LJ_SUSPENDED, "a drive found the question of kind %d at the top of its stack computing; a "
            "body run answers or suspends its entry before the drive loop takes the next", (int)e->q.kind);
    DCHECK(!layout_job_drive_spent(d),
           "a resting drive was continued after it spent its allowance; its driver rests instead");
    if (job->resting && job->drives > 1 && !thread_work_residency_open()) {
        DCHECK(d->gap != NULL && d->file == job->drive_file && d->line == job->drive_line,
               "a nested drive under a resting job is not the job's innermost drive, or carries no record of its "
               "caller's gap");
#if APICLIENT_DEV
        char ask[LAYOUT_QUESTION_ASK_CAP], chain[LAYOUT_QUESTION_CHAIN_CAP];
        bool cut = false;

        /* A body's read unwinds to its own drive loop, so the reader is a step machine's frame. */
        DCHECK(job->run == NULL, "a drive was opened inside a layout body's run outside a residency span");
        DFAILF("%s:%d drives %s in place, outside every layout body, so the step machine whose resting drive is open "
               "cannot rest there (open: %s). BUILD that read as an ask under the step's resting drive", d->file,
               d->line, layout_question_ask(e->q, ask, sizeof ask), layout_question_chain(8, chain, sizeof chain, &cut));
#else
        /* The release DFAIL, recorded at the caller that opened this drive. */
        apiclient_gap_reach(d->gap, d->gap->message);
#endif
    }
    e->state = LJ_COMPUTING;
    e->outer = job->sizing.current;
    job->sizing.current = e->ctx;
    job->nest++;
    *q = e->q;
    *at = job->n - 1;
    return true;
}

void layout_job_drive_end(LayoutJobDrive *d)
{
    LayoutJob *job = d->job;

    DCHECK(job == lj_current(), "a drive was ended under a job other than the one it began on");
    /* A resting drive computes what its activation deferred before its step rests, up to the allowance, so no
       step rests over a question nothing drives; the step's next activation asks again over the answers. */
    if (d->rests) (void)block_flow_drive_deferred(d);
    DCHECKF(!d->rests || job->n == job->base || lj_allowance_spent(job),
            "a resting drive ended with %zu questions suspended and every allowance unspent, so its step would "
            "rest over a deferral nothing computes", job->n - job->base);
    DCHECKF((d->rests || lj_check_spent(job) ? lj_all_suspended(job) : job->n == job->base) && job->nest == 0,
            "a drive ended with %zu entries above its mark and %u bodies computing — a drive returns only "
            "after its own walk answered, which leaves nothing it deferred, and a resting drive leaves only "
            "suspended questions", job->n - job->base, job->nest);
    DCHECK(job->drives > 0, "a drive was ended with none open");
    job->base = d->base;
    job->nest = d->nest;
    job->drives--;
    job->drive_file = d->outer_file;
    job->drive_line = d->outer_line;
    if (d->rests) job->resting = job->undrained = false;
}

/* ---- the stacked questions ------------------------------------------------------------------------------ */

/* Re-derives paid question `q` of memo slot `v`, whose answer a shed released, inside a residency span: a
   drive nested at the ask computes `q` and every question its body defers, takes no allowance (only the job's outermost
   drive spends) and retires nothing on the flow's clock, so the asker goes on as its no-pressure twin did. The span
   rests at the host's turn its charges offer (thread_work_charge), with the drive on the stack. It is computed in the context it
   was in, which asks what it asked then: one served by the bars found for its container may hold here before they are. */
static void lj_rederive(LayoutJob *job, LayoutQuestion q, unsigned v)
{
    const SizingContext outer = job->sizing.current;
    LayoutJobDrive d;

    thread_work_residency_begin();
    layout_job_drive_begin(&d);
    job->sizing.current = lj_probe(job->memo, job->memo_cap, job->gen, q, v)->at;
    lj_push_stacked(job, q, v);
    (void)block_flow_drive_deferred(&d);
    layout_job_drive_end(&d);
    job->sizing.current = outer;
    thread_work_residency_end();
}

#if APICLIENT_DEV
/* Whether `held`, the memo's answer of `q` under node `cost`, is what a job that holds nothing answers in the current
   context, and in `costs` what it costs here and there, the same where that cannot be told. One computed from an answer that
   tells of scroll bars may cost otherwise: a container's trials each compute their own, and whose a box's place is read off
   (flow_placement.c) is a matter of what the path asked first. `placed` is whether the walks above its box go first there. `told`
   is false of a check given up (lj_check_spent), which tells nothing. */
static bool lj_answers_as_fresh(LayoutJob *job, LayoutQuestion q, const LayoutAnswer *held, LayoutCostNode cost, bool placed,
                                bool *told, uint64_t costs[2])
{
    LayoutJob *fresh;
    LayoutJobDrive d;
    LayoutAnswer a;
    unsigned v;
    bool same, bars[2];

    LJ_KEPT(job, {
        fresh = lj_new();
        fresh->checking = true;
        fresh->checked = job;
        fresh->flow = job->flow;
        fresh->cascade.after_change = job->cascade.after_change;
        fresh->picture = job->picture;
        fresh->costs.unpriced = APICLIENT_UNPRICED_DEPTH();
        g_entered = fresh;
        sizing_context_enter_as(&job->sizing, job->sizing.current);
        layout_job_drive_begin(&d);
        /* A question the walks above its box ask is asked after what they write for it, or, for a box's part of a stack, by them. */
        for (;;) {
            fresh->placing = placed && !block_flow_placed_ask(q.element, lj_is_bf(q.kind));
            *told = !fresh->placing && layout_job_ask(q, &a);
            if (*told || !block_flow_drive_deferred(&d)) break;
        }
        layout_job_drive_end(&d);
        same = !*told || layout_answer_same(q.kind, held, &a);
        if (!*told || !layout_cost_under(&job->costs, cost, &costs[0], &bars[0]) ||
            !layout_cost_under(&fresh->costs, lj_find(fresh, q, &v)->cost, &costs[1], &bars[1]) || bars[0] || bars[1])
            costs[0] = costs[1] = 0;
        fresh->sizing.current = 0;
        g_entered = job;
        layout_job_discard(fresh);
    });
    return same;
}

/* How many answers were served that a context, a step or a write stands between, and which of each is checked next. */
STATIC_INSTRUMENT static long long g_served_elsewhere, g_served_kept, g_served_stood, g_check_elsewhere, g_check_kept, g_check_stood;
/* The bodies of the checks are at most one for this many of the page's own. */
#define LJ_BODIES_PER_CHECKED 16
/* How many a check is to have before it: twice what the last had where it was given up, and else half, down to the least. */
#define LJ_CHECK_LEAST 16
STATIC_INSTRUMENT static long long g_check_wants = LJ_CHECK_LEAST;
#endif

/* A dev build answers `q` afresh, as far as the checks' share of the work goes (LJ_BODIES_PER_CHECKED): the first time, the second,
   the fourth and so on that a context is served an answer `s` another computed, and that a step is served one an earlier step
   computed; and, about eight times for as many as the job holds, one that stood over a write. A read or a write that a context
   decides and that did not count itself, a write of an input that did not call layout_input_written, and a read of another box that
   was not stated show here. */
static void lj_check_served(LayoutJob *job, LayoutQuestion q, const LjSlot *s)
{
#if APICLIENT_DEV
    const bool elsewhere = s->at != job->sizing.current, earlier = s->take != job->takes, stood = s->write != layout_marks_now();
    char abuf[LAYOUT_QUESTION_ASK_CAP];
    uint64_t costs[2] = { 0, 1 };
    long long *served, *next;
    bool told;

    if ((!elsewhere && !earlier && !stood) || job->checking || APICLIENT_UNPRICED_OPEN() || thread_work_residency_open()) return;
    /* A pseudo-element's record is the job's that holds it, so an empty one cannot be asked of it. Nor may one resolve a style
       while a match asks a container's extent. */
    if (pseudo_element_from(q.element) != NULL || cssom_match_is_building()) return;
    /* Nor is a stack asked before the walks above it wrote its place (block_flow.c's bf_stack_ask), which alone is the check. */
    if (!stood && q.kind == LAYOUT_Q_BF_WALK) return;
    served = stood ? &g_served_stood : elsewhere ? &g_served_elsewhere : &g_served_kept;
    next = stood ? &g_check_stood : elsewhere ? &g_check_elsewhere : &g_check_kept;
    g_bodies_may_check = g_bodies / LJ_BODIES_PER_CHECKED;
    if (++*served < *next || g_bodies_may_check - g_bodies_checking < g_check_wants) return;
    *next = stood ? *served + 1 + (long long)(job->memo_used / 8) : *served * 2;
    /* A box's part of a stack is asked by the walk of that stack alone, so the walks above the box go before it, as they do before
       an answer that stood over a write, which reads what they write now. Any other is asked first, as the page asks it. */
    DCHECKF(lj_answers_as_fresh(job, q, s->a, s->cost, stood || lj_is_bf(q.kind), &told, costs),
            "%s was answered in sizing context %u %s, and answers otherwise in context %u: %s",
            layout_question_ask(q, abuf, sizeof abuf), (unsigned)s->at,
            stood ? "before a write" : elsewhere ? "with reads this one answers alike" : "for an earlier step",
            (unsigned)job->sizing.current,
            stood ? "its computation read of a box outside its element's what it did not state (core/layout/layout_cost.h)"
            : elsewhere ? "its body found out what a context sizes by another way than core/layout/sizing_context.h"
                        : "a write of what it reads did not call layout_input_written");
    g_check_wants = !told ? g_check_wants * 2 : g_check_wants > LJ_CHECK_LEAST ? g_check_wants / 2 : g_check_wants;
    /* What the walks above it wrote decides what an answer that stood over a write reads of them, and so what it costs. */
    if (stood) return;
    DCHECKF(costs[0] == costs[1], "%s, served, costs %llu units and %llu where nothing else was asked before: a charge its "
            "computation makes depends on what the job held already, or is made in no account of its own "
            "(core/layout/layout_cost.h)", layout_question_ask(q, abuf, sizeof abuf), (unsigned long long)costs[0],
            (unsigned long long)costs[1]);
#else
    (void)job; (void)q; (void)s;
#endif
}

int layout_job_last_bars(const lxb_dom_node_t *of, int (*read)(const lxb_dom_node_t *of))
{
    LayoutJob *job = lj_current();
    const LayoutJob *from = job->checked != NULL ? job->checked : job;
    const uint32_t write = layout_marks_now();
    size_t i;

    for (i = 0; i < from->lasts_n && from->lasts[i].of != of; i++) {}
    if (job->checked != NULL) {
        DCHECK(i < from->lasts_n || job->placing,
               "an answer computed again read a container's last scroll bars, which its first computation did not");
        /* Bars that stood over the last write were not asked of again, and are what that layout left; and so are those that only a
           walk above the box reads. */
        return i < from->lasts_n && from->lasts[i].write == from->marks.writes ? from->lasts[i].bars : read(of);
    }
    if (i < job->lasts_n && job->lasts[i].write == write) return job->lasts[i].bars;
    if (i == job->lasts_n) {
        if (job->lasts_n == job->lasts_cap) {
            job->lasts_cap = job->lasts_cap ? job->lasts_cap * 2 : 8;
            LJ_KEPT(job, job->lasts = lexbor_realloc(job->lasts, job->lasts_cap * sizeof *job->lasts));
            CHECK(job->lasts != NULL, "a layout job's containers' last scroll bars could not be listed");
        }
        job->lasts_n++;
    }
    job->lasts[i] = (LjLast){ of, read(of), write };
    return job->lasts[i].bars;
}

bool layout_job_found_bar(LayoutQuestion q, bool *out)
{
    const LayoutJob *job = lj_current();
    unsigned v;
    const LjSlot *s;

    DCHECK(q.kind == LAYOUT_Q_SCROLL_BARS, "the bars a job has found were read of another question");
    for (const LjFinding *f = job->finding; f != NULL; f = f->outer)
        if (f->slot->el == q.element && f->slot->code == q.code) {
            *out = f->slot->bar;
            return true;
        }
    s = lj_find(job, q, &v);
    if (s == NULL || s->open || layout_cost_stands(s->cost, false) != LAYOUT_COST_STANDS) return false;
    *out = s->bar;
    return true;
}

void layout_job_rest_on_bar(LayoutQuestion q)
{
    LayoutJob *job = lj_current();
    const LjSlot *s;
    unsigned v;

    for (const LjFinding *f = job->finding; f != NULL; f = f->outer)
        if (f->slot->el == q.element && f->slot->code == q.code) return;
    s = lj_find(job, q, &v);
    DCHECK(s != NULL && !s->open, "an answer that holds on a scroll bar was served where that is not found");
    if (s != NULL) {
        LjFinding f = { .outer = job->finding, .slot = s };

        job->finding = &f;
        sizing_reads_read(s->reads);
        job->finding = f.outer;
        layout_cost_read_aside(s->cost);
    }
}

/* `q`'s answer in slot `s`, which holds here, is read. */
static void lj_read(LayoutQuestion q, const LjSlot *s)
{
    sizing_reads_read(s->reads);
    if (q.kind == LAYOUT_Q_SCROLL_BARS) layout_cost_read_aside(s->cost);
    else layout_cost_read(s->cost);
}

bool layout_job_peek(LayoutQuestion q, LayoutAnswer *out)
{
    LayoutJob *job = lj_current();
    LjSlot *s;
    unsigned v;

    DCHECK(q.element != NULL && q.code != 0 && out != NULL,
           "a layout question was peeked with no element, no parameter or nowhere to put the answer");
    s = lj_find(job, q, &v);
    if (s == NULL || s->a == NULL || layout_cost_stands(s->cost, false) != LAYOUT_COST_STANDS) return false;
    lj_read(q, s);
    *out = *s->a;
    return true;
}

bool layout_job_ask(LayoutQuestion q, LayoutAnswer *out)
{
    LayoutJob *job = lj_current();
    bool bf = lj_is_bf(q.kind);
    LjSlot *s;
    unsigned v;

    DCHECK(q.element != NULL && q.code != 0, "a layout question was asked with no element or no parameter");
    DCHECK(job->drives > 0,
           "a stacked layout question was asked with no drive open — its asker is a body or a reader, and a "
           "reader that cannot propagate \"not yet\" is itself a drive, so a drive is always beneath it");
    DCHECK(!job->undrained,
           "a step asked a layout question after its resting drive's begin answered false: the activation spent "
           "an allowance computing the last one's questions, so the ask could meet one still suspended; the step "
           "rests asking nothing");
    LJ_COUNT(job, stacked_asks, 1);
    if (bf) LJ_COUNT(job, bf_asks, 1);
    s = lj_find(job, q, &v);
    if (s != NULL && s->paid && !s->open) {
        const LayoutCostStanding is = layout_cost_stands(s->cost, true);

        if (is == LAYOUT_COST_NOT_YET) return false;
        s = lj_probe(job->memo, job->memo_cap, job->gen, q, v);   /* what was asked again may have moved the slots */
        if (is == LAYOUT_COST_STALE) lj_reopen(job, s);
    }
    if (s != NULL && s->a != NULL) {
        LJ_COUNT(job, stacked_served, 1);
        if (bf) LJ_COUNT(job, bf_served, 1);
        if (s->rest < job->rests) LJ_COUNT(job, served_across_rest, 1);
        lj_check_served(job, q, s);
        lj_read(q, s);
        *out = *s->a;
        return true;
    }
    if (!lj_checking(job))
        DCHECK_PRICED("a stacked layout question was deferred inside an assert's condition or a dev build's second "
                      "derivation — the entry it leaves on the job is one a release build does not have. Read what "
                      "the job already holds (a peek), or ask under the drive before the check");
    if (s != NULL && s->open) {
        char abuf[LAYOUT_QUESTION_ASK_CAP];

        /* Each miss pushes a question that is not on the stack, so a run of misses ends; one that is on it is its own
           input, which the spec's own rule for the cycle must answer. The release arm answers it as zero, unmemoized. */
        DFAILF("%s is its own input: it is already open on the layout job's stack. BUILD the spec's answer for the "
               "cycle at the rule that re-enters", layout_question_ask(q, abuf, sizeof abuf));
        (void)abuf;
        memset(out, 0, sizeof *out);
        return true;
    }
    if (s != NULL && s->paid && !thread_work_residency_open()) {
        lj_rederive(job, q, v);
        s = lj_find(job, q, &v);
        DCHECK(s != NULL && s->a != NULL,
               "a paid layout question was re-derived in a residency span and its ask still misses; the asker "
               "would see a miss its no-pressure twin did not");
        LJ_COUNT(job, stacked_served, 1);
        if (bf) LJ_COUNT(job, bf_served, 1);
        lj_read(q, s);
        *out = *s->a;
        return true;
    }
    lj_push_stacked(job, q, v);
    LJ_COUNT(job, stacked_deferred, 1);
    if (bf) LJ_COUNT(job, bf_deferred, 1);
    return false;
}

/* The context `q`, answered in memo slot `v`, is asked again in for an answer that read it and is checked in the current one: that
   one, where the slot is what `q` finds there, as a computation of the answer there would ask; and else its own, as a container's
   bars are, which are not asked where they are tried. */
static SizingContext lj_reask_at(const LayoutJob *job, LayoutQuestion q, unsigned v)
{
    unsigned found;

    if (q.kind != LAYOUT_Q_SCROLL_BARS && lj_find(job, q, &found) != NULL && found == v) return job->sizing.current;
    return lj_probe(job->memo, job->memo_cap, job->gen, q, v)->at;
}

bool layout_job_reask_is_open(LayoutQuestion q, unsigned v)
{
    const LayoutJob *job = lj_current();
    const SizingContext at = lj_reask_at(job, q, v);

    for (size_t i = job->n; i > 0; i--)
        if (job->stack[i - 1].ctx == at && layout_question_same(job->stack[i - 1].q, q)) return true;
    return false;
}

bool layout_job_reask(LayoutQuestion q, unsigned v)
{
    LayoutJob *job = lj_current();
    const SizingContext outer = job->sizing.current;
    SizingReads unused = 0;
    SizingFrame frame;
    LayoutAnswer a;
    FlowFloatBox b;
    bool done;

    /* With nothing it reads or costs stated of who found that it does not stand. */
    job->sizing.current = lj_reask_at(job, q, v);
    sizing_frame_begin(&frame, &unused, true);
    layout_cost_open_none();
    switch (q.kind) {
    case LAYOUT_Q_BF_WALK:     done = block_flow_walk_question_ask(q); break;
    case LAYOUT_Q_FLOAT_PLACE: done = float_placement_ask(q.element, &b); break;
    default:                   done = layout_job_ask(q, &a); break;
    }
    layout_cost_close_none();
    sizing_frame_end(&frame);
    job->sizing.current = outer;
    return done;
}

void *layout_job_answer_storage(size_t bytes)
{
    LayoutJob *job = lj_current();
    LjEntry *e;
    LjStorage *b;

    DCHECK(bytes > 0, "an answer asked for no storage");
    CHECK(layout_job_body_open(), "an answer asked for storage with no body running");
    e = &job->stack[job->run->at];
    LJ_KEPT(job, b = lexbor_malloc(sizeof *b + bytes));
    CHECK(b != NULL, "a layout job's answer storage could not grow");
    b->next = e->storage;
    e->storage = b;
    return b->data;
}

static void lj_bar_answered(LayoutJob *job, LayoutQuestion q)
{
    for (size_t i = 0; i < job->bars_n; i++)
        if (job->bars[i].q.element == q.element && job->bars[i].q.code == q.code) return;
    if (job->bars_n == job->bars_cap) {
        job->bars_cap = job->bars_cap ? job->bars_cap * 2 : 8;
        LJ_KEPT(job, job->bars = lexbor_realloc(job->bars, job->bars_cap * sizeof *job->bars));
        CHECK(job->bars != NULL, "a layout job's scroll bars could not be listed");
    }
    job->bars[job->bars_n++].q = q;
}

/* The computing body at `at` completed: pops it and memoizes `answer`. */
static void lj_answer(LayoutJob *job, size_t at, const LayoutAnswer *answer)
{
    LjEntry *e;
    LjSlot *s;

    DCHECKF(at + 1 == job->n, "a stacked layout question answered at entry %zu of a stack of %zu — a body "
            "answers only when every question it asked is closed", at, job->n);
    e = &job->stack[at];
    DCHECK(e->state == LJ_COMPUTING, "a layout body answered an entry that is not computing");
    DCHECK(job->nest > 0, "a layout body answered with no body computing above its drive");
    DCHECK(!e->staged || e->resumed,
           "a contribution body answered with a staged walk it never resumed; the body's run took a path to "
           "its answer that does not pass through the walk it stopped in");
    DCHECKF(job->sizing.current == e->ctx, "a layout body answered in sizing context %u, asked in %u; a sizing its "
            "body began ends before the body answers", (unsigned)job->sizing.current, (unsigned)e->ctx);
    s = lj_probe(job->memo, job->memo_cap, job->gen, e->q, e->v);
    DCHECK(s->gen == job->gen && s->open && s->a == NULL,
           "a stacked layout question answered that its memo slot does not hold open and unanswered");
    if (s->paid) {
        DCHECK(thread_work_residency_open(), "a paid layout question was computed outside a residency span; the ask "
                                             "re-derives a paid key in one");
    } else {
        DCHECK(!thread_work_residency_open(),
               "a residency span answered a layout question the job's path never paid for, so the re-derivation "
               "computed work its no-pressure twin charged elsewhere: a paid answer's body asked what it did not "
               "ask when it was paid for");
        s->reads = e->reads;
        s->paid = true;
    }
    s->open = false;
    s->take = job->takes;
    s->write = layout_marks_now();
    s->rest = job->rests;
    s->a = lj_answer_alloc(job);
    *s->a = *answer;
    s->storage = e->storage;
    if (e->q.kind == LAYOUT_Q_SCROLL_BARS) {
        s->bar = answer->scroll_bar;
        lj_bar_answered(job, e->q);
    }
    if (s->again && layout_answer_digest(s->kind, s->a) == s->was) {
        layout_cost_same(s->cost, s->changed);
        LJ_COUNT(job, asked_again_same, 1);
    }
    s->again = false;
    job->n--;
    job->nest--;
    job->sizing.current = e->outer;
}

/* The computing body at `at` answered "not yet" or read an unanswered question. */
static void lj_suspend(LayoutJob *job, size_t at)
{
    size_t i;

    DCHECKF(at < job->n && at >= job->base, "a body suspended entry %zu outside its drive's range [%zu, %zu)",
            at, job->base, job->n);
    DCHECK(job->stack[at].state == LJ_COMPUTING, "a body suspended an entry that is not computing");
    for (i = at + 1; i < job->n; i++)
        DCHECK(job->stack[i].state == LJ_SUSPENDED,
               "a body returned \"not yet\" while a question above it is still computing — \"not yet\" "
               "propagates from the deferred ask down, so every entry above a suspending body is suspended");
    DCHECK(at + 1 < job->n || lj_quota_spent(job),
           "a body returned \"not yet\" with no deferred question above it and its drive's "
           "allowance unspent; only a walk stopped by a spent quota, or a style ask parked on one, suspends "
           "with nothing above it");
    DCHECKF(job->sizing.current == job->stack[at].ctx, "a layout body suspended in sizing context %u, asked in %u; a "
            "sizing its body began ends before the body returns", (unsigned)job->sizing.current,
            (unsigned)job->stack[at].ctx);
    LJ_KEPT(job, lj_storage_free(job->stack[at].storage, job->stack[at].held));
    job->stack[at].storage = job->stack[at].held;
    job->stack[at].state = LJ_SUSPENDED;
    job->nest--;
    job->sizing.current = job->stack[at].outer;
    if (lj_is_bf(job->stack[at].q.kind) && !job->stack[at].staged) LJ_COUNT(job, bf_replays, 1);
}

/* ---- a body's run --------------------------------------------------------------------------------------- */

#if APICLIENT_DEV
/* The C heap's live bytes less the scratch blocks', which the job frees itself. */
static int64_t lj_live(const LayoutJob *job)
{
    const LjScratch *b;
    int64_t scratch = 0;

    for (b = job->scratch; b != NULL; b = b->next) scratch += (int64_t)c_alloc_block(b);
    return (int64_t)c_alloc_live() - scratch;
}
#endif

static LjScratch *lj_scratch_of(void *p)
{
    return (LjScratch *)((char *)p - offsetof(LjScratch, data));
}

/* Points `b`'s neighbours, or the job's list, at it where it stands now. */
static void lj_scratch_relink(LjScratch *b)
{
    if (b->job == NULL) return;
    if (b->next != NULL) b->next->prev = b;
    if (b->prev != NULL) b->prev->next = b;
    else b->job->scratch = b;
}

void *layout_job_scratch_alloc_at(size_t bytes, const char *file, int line)
{
    LayoutJob *job = g_entered;
    LjScratch *b = lexbor_malloc(sizeof *b + bytes);

    CHECK(b != NULL, "a layout temporary could not be allocated");
    b->job = job != NULL && job->run != NULL && job->commit == job->run->commit ? job : NULL;
    b->file = file;
    b->line = line;
    b->prev = NULL;
    b->next = b->job != NULL ? job->scratch : NULL;
    lj_scratch_relink(b);
    return b->data;
}

void *layout_job_scratch_calloc_at(size_t n, size_t size, const char *file, int line)
{
    void *p;

    CHECK(size == 0 || n <= SIZE_MAX / 2 / size, "a layout temporary's size overflows");
    p = layout_job_scratch_alloc_at(n * size, file, line);
    memset(p, 0, n * size);
    return p;
}

void *layout_job_scratch_realloc_at(void *p, size_t bytes, const char *file, int line)
{
    LjScratch *b;

    if (p == NULL) return layout_job_scratch_alloc_at(bytes, file, line);
    b = lexbor_realloc(lj_scratch_of(p), sizeof *b + bytes);
    CHECK(b != NULL, "a layout temporary could not be grown");
    lj_scratch_relink(b);
    return b->data;
}

void layout_job_scratch_free(void *p)
{
    LjScratch *b;

    if (p == NULL) return;
    b = lj_scratch_of(p);
    if (b->job != NULL) {
        DCHECK(b->job == g_entered, "a layout temporary a body's run holds was freed with its job not entered");
        if (b->next != NULL) b->next->prev = b->prev;
        if (b->prev != NULL) b->prev->next = b->next;
        else b->job->scratch = b->next;
    }
    free(b);
}

void layout_job_commit_begin_at(LayoutJobCommit *c, void (*restart)(void *held), void *held, const char *file,
                                int line)
{
    LayoutJob *job = g_entered;

    c->entered = job != NULL;
    if (job == NULL) return;
    c->outer = job->commit;
    c->restart = restart;
    c->held = held;
    c->file = file;
    c->line = line;
#if APICLIENT_DEV
    c->live = lj_live(job);
    c->kept = job->kept_bytes;
#endif
    job->commit = c;
}

void layout_job_commit_end(LayoutJobCommit *c)
{
    LayoutJob *job = g_entered;

    DCHECK(c->entered == (job != NULL), "a commit ended with a layout job entered or left since it began");
    if (job == NULL) return;
    DCHECK(job->commit == c, "a commit ended that is not the layout job's innermost; commits end in the frame that "
                             "began them");
    job->commit = c->outer;
#if APICLIENT_DEV
    job->kept_bytes = c->kept + (lj_live(job) - c->live);
#endif
}

void layout_job_hold_begin(LayoutJobHold *h, void (*release)(void *held), void *held)
{
    LayoutJob *job = lj_current();

    h->outer = job->hold;
    h->release = release;
    h->held = held;
    job->hold = h;
}

void layout_job_hold_end(LayoutJobHold *h)
{
    LayoutJob *job = lj_current();

    DCHECK(job->hold == h, "a hold ended that is not the layout job's innermost");
    job->hold = h->outer;
}

bool layout_job_body_open(void)
{
    const LayoutJob *job = lj_current();

    return job->run != NULL && job->run->drives == job->drives;
}

void layout_job_miss_at(const char *file, int line)
{
    LayoutJob *job = lj_current();
    LjRun *run = job->run;

    CHECK(run != NULL && run->drives == job->drives,
          "a layout read missed with no body's run to unwind to; a reader outside a body drives its question in place");
    DCHECKF(layout_job_deferred() || lj_quota_spent(job),
            "%s:%d missed with no question deferred and the drive's allowance unspent, so its body's next run would "
            "miss again over the same state", file, line);
    while (job->commit != run->commit) {
        LayoutJobCommit *c = job->commit;

        DFAILF("%s:%d read a layout question nothing had answered inside the commit begun at %s:%d, whose record is "
               "half-written. BUILD the ask of what that step reads before its commit begins", file, line, c->file,
               c->line);
        if (c->restart != NULL) c->restart(c->held);
        job->commit = c->outer;
    }
    while (job->sizing.frame != &run->sizing) sizing_frame_end(job->sizing.frame);
    for (; job->hold != run->hold; job->hold = job->hold->outer) job->hold->release(job->hold->held);
    LJ_COUNT(job, body_unwinds, 1);
    longjmp(run->env, 1);
}

/* The one frame a miss unwinds to. It changes no local after setjmp, so none is indeterminate. */
static __attribute__((noinline)) bool lj_body_enter(LjRun *run, LayoutBody body, LayoutQuestion q, LayoutAnswer *a,
                                                    bool *missed)
{
    if (setjmp(run->env) != 0) {
        *missed = true;
        return false;
    }
    return body(q, a);
}

void layout_job_body_run(LayoutQuestion q, size_t at, LayoutBody body)
{
    LayoutJob *job = lj_current();
    LjRun run;
    LayoutAnswer a;
    ThreadWorkSpan tw;
    LayoutCostNode cost;
    bool done, missed = false;

    DCHECK(at + 1 == job->n && job->stack[at].state == LJ_COMPUTING, "a layout body was run that is not the computing "
                                                                     "question its drive took");
    cost = lj_probe(job->memo, job->memo_cap, job->gen, q, job->stack[at].v)->cost;
    memset(&a, 0, sizeof a);
    job->stack[at].resumed = false;
    run.outer = job->run;
    run.at = at;
    run.drives = job->drives;
    run.scratch = job->scratch;
    run.commit = job->commit;
    run.reads = job->stack[at].reads;
    sizing_frame_begin(&run.sizing, &run.reads, true);
    run.hold = job->hold;
    job->run = &run;
    layout_cost_open(cost);
    run.costs = layout_cost_depth();
    thread_work_begin(&tw);
#if APICLIENT_DEV
    if (job->checking) g_bodies_checking++;
    else g_bodies++;
    run.live = lj_live(job);
    run.kept = job->kept_bytes;
#endif
    done = lj_body_enter(&run, body, q, &a, &missed);
    if (missed) {
        size_t i, n = at + 1;

        /* What the dead frames held: their scratch, their context and the questions they opened for themselves. */
        while (job->scratch != run.scratch) layout_job_scratch_free(job->scratch->data);
        for (i = n; i < job->n; i++)
            if (job->stack[i].state == LJ_SUSPENDED) job->stack[n++] = job->stack[i];
        job->n = n;
        job->sizing.current = job->stack[at].ctx;
        layout_cost_unwind(run.costs);
    }
    if (done) thread_work_charge(THREAD_WORK_LAYOUT_BOX, 1);
    layout_cost_close(cost, done);
    sizing_frame_end(&run.sizing);
    job->stack[at].reads = run.reads;
    DCHECK(job->run == &run && job->commit == run.commit && job->hold == run.hold,
           "a layout body ended with a commit, an activation or a hold open");
    DCHECKF(job->scratch == run.scratch, "a layout body ended holding the scratch block %s:%d asked for; its frame "
            "returned without freeing it", job->scratch != NULL ? job->scratch->file : "(none)",
            job->scratch != NULL ? job->scratch->line : 0);
#if APICLIENT_DEV
    {
        int64_t left = (lj_live(job) - run.live) - (job->kept_bytes - run.kept);
        char abuf[LAYOUT_QUESTION_ASK_CAP];

        DCHECKF(left == 0, "the body of %s %s with %lld bytes live that no record keeps and no scratch block holds: a "
                "frame between it and the read holds a block an unwind loses (layout_job_scratch_alloc), or a record "
                "was written outside a commit (layout_job_commit_begin)", layout_question_ask(q, abuf, sizeof abuf),
                missed ? "missed a read" : done ? "answered" : "returned \"not yet\"", (long long)left);
    }
#endif
    thread_work_end(&tw, THREAD_WORK_LAYOUT_BOX, done ? 1 : 0);
    job->run = run.outer;
    if (done) lj_answer(job, at, &a);
    else lj_suspend(job, at);
}

/* The entry of the running body, whose question is `kind`'s about `el`. */
static LjEntry *lj_body(LayoutJob *job, LayoutQuestionKind kind, const lxb_dom_element_t *el)
{
    LjEntry *e;

    DCHECK(layout_job_body_open(), "a walk was staged or resumed with no body running");
    e = &job->stack[job->run->at];
    DCHECK(e->state == LJ_COMPUTING && e->q.kind == kind && e->q.element == el,
           "a walk ran under a body whose question is another kind's, or about another element");
    return e;
}

void layout_job_walk_stage(LayoutQuestionKind kind, const lxb_dom_element_t *el, const LayoutWalkCursor *c)
{
    LjEntry *e = lj_body(lj_current(), kind, el);

    e->cur = *c;
    e->held = e->storage;
    e->staged = e->resumed = true;
}

bool layout_job_walk_resume(LayoutQuestionKind kind, const lxb_dom_element_t *el, LayoutWalkCursor *c)
{
    LjEntry *e = lj_body(lj_current(), kind, el);

    if (!e->staged) return false;
    *c = e->cur;
    e->resumed = true;
    return true;
}

bool layout_job_walk_step(void)
{
    LayoutJob *job = lj_current();

    DCHECKF(layout_job_body_open() && job->run->at + 1 == job->n,
            "a walk took a step on a stack of %zu whose top is not the running body", job->n);
    return !lj_quota_spent(job);
}

/* ---- the cycle test ------------------------------------------------------------------------------------- */

unsigned layout_question_repeat(LayoutQuestion q)
{
    LayoutJob *job = lj_current();
    const LjSlot *s;
    unsigned up = 0, v;
    size_t i;

    if (q.element == NULL) return 0;
    /* The slot holds whether the question is on the stack, so only a repeat pays the walk that says how far down. */
    s = lj_find(job, q, &v);
    if (s == NULL || !s->open) return 0;
    for (i = job->n; i > 0; i--) {
        up++;
        if (job->stack[i - 1].ctx == job->sizing.current && layout_question_same(job->stack[i - 1].q, q)) return up;
    }
    return 0;
}

const char *layout_question_chain(unsigned frames, char *buf, size_t cap, bool *cut)
{
    LayoutJob *job = lj_current();
    char abuf[LAYOUT_QUESTION_ASK_CAP];
    size_t at = 0, i;
    unsigned k = 0;

    if (cut != NULL) *cut = false;
    if (buf == NULL || cap == 0) return "(nowhere to compose an open chain)";
    buf[0] = '\0';
    for (i = job->n; i > 0 && k < frames; i--, k++) {
        const LjEntry *e = &job->stack[i - 1];
        int w = snprintf(buf + at, cap - at, "%s%s%s", at == 0 ? "" : " <- ",
                         layout_question_ask(e->q, abuf, sizeof abuf),
                         e->state == LJ_SUSPENDED ? " (suspended)" : "");

        if (w < 0 || (size_t) w >= cap - at) { if (cut != NULL) *cut = true; break; }
        at += (size_t) w;
    }
    return buf;
}
