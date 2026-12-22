/* The flow's pending register — see pending.h. */
#include "solver/pending.h"
#include "solver/paged.h"
#include "solver/cow.h"   /* the register is the SCHEDULER's bookkeeping: no delta may capture a write here */
/* THE FRONTIER'S SIDE OF THE SAME SET. Every mutation of a register runs in this file (pending.h: "one place,
   because every mutation is in this file"), which is exactly why the frontier-wide set of OUTSTANDING records
   is maintained from here and from nowhere else — a park site asked to remember a second call is the list
   beside a list that PENDING_FIELDS' default column exists to abolish. */
#include "solver/pending_index.h"
#include "core/crypto/secure_hash.h"   /* the digests of a request's header list and body in its key */
#include "check.h"
#include "core/loader/script_type.h"   /* PEND_SCRIPT_TYPE's "nothing yet": §4.12.1.1's null type */

#include <stdlib.h>
#include <string.h>

/* THE SESSION'S CONTEXT. Every entry point here takes only the register, because the caller that matters has
   nothing else: the per-opcode preempt hook asks whether the running flow is blocked and holds a Flow. Named
   by the host exactly as cow_set_ctx and dom_cow_set_ctx are, and for the same reason. */
static JSContext *g_ctx;

/* THE FIELD NAMES, INTERNED ONCE — interning per read would allocate an atom on every register read there is. */
static JSAtom g_field[PEND_FIELD_COUNT];
static JSAtom g_len_atom;
/* AND THE ONE THING THE REGISTER SAYS ABOUT ITSELF: how many unanswered SYNCHRONOUS requests it holds. See
   pending.h at `pending_blocked` for why this one classification may be counted and the rest may not.
   IT LIVES ON THE REGISTER ARRAY AND NOT IN A C TABLE KEYED BY ITS POINTER, and that is not a shortcut past
   plumbing — it is the plumbing. The count and the entries it counts then have ONE lifetime and ONE fork:
   there is no create to pair with a destroy, no key to go stale when `pending_free` drops the array, and no
   way for the two to be separated by a path that handles one and not the other. It is scheduler bookkeeping
   and not platform data, so §State-isolation's obligation on it is only that no delta capture it — which is
   the same bracket every other write in this file already runs inside.
   The second slot counts the unanswered ASYNC rendezvous (pending_mark_async moves one from the first slot to
   it), so the two together are every rendezvous the host still owes, which is the join's skip. */
enum { PEND_RV_SYNC = 0, PEND_RV_ASYNC, PEND_RV_CLASSES };
static JSAtom g_rv_owed_atom[PEND_RV_CLASSES];
static int    g_atoms_ready;

/* The registers owed at least one rendezvous of either class, so the host's join visits those and no other flow.
   The entries are borrowed, since a register leaves only through pending_free, which takes it out first. Kept by
   pend_rv_owed_set, the one writer of the counts membership is a predicate over.
   A member's position is kept in C, in `g_rv_ix` (register object -> index into `g_rv_regs`), and not on the
   register: the set spans every flow's registers, so it is engine bookkeeping across flows rather than data a
   flow queued, and a removal moves another flow's member. On the register, that move was a write into the JS
   heap from a parked flow's teardown (pending_free under cow_release_scope_begin), which the delta refuses. An
   open-addressed table with linear probing and backward-shift deletion, so a removal leaves no tombstone.
   Both are held in pages (solver/paged.h), so a join never asks for a block sized by the set. */
PAGED_DEFINE(PendRvRegs, JSValue)
static PendRvRegs g_rv_regs = { PAGED_INIT(JSValue, calloc) };
static int        g_rv_n;
#define RV_REG(i) PendRvRegs_at(&g_rv_regs, (size_t)(i))
typedef struct { const void *reg; int at; } PendRvSlot;
PAGED_DEFINE(PendRvIx, PendRvSlot)
static PendRvIx g_rv_ix = { PAGED_INIT(PendRvSlot, calloc) };
static int      g_rv_ix_cap, g_rv_ix_n;
#define RV_IX(h) PendRvIx_at(&g_rv_ix, (size_t)(h))

/* WHAT THE FORK DOES WITH EACH FIELD, from the one list in pending.h. */
static const int PEND_COPY_MODE[PEND_FIELD_COUNT] = {
#define PEND_COPY(id, name, copy, dflt) copy,
    PENDING_FIELDS(PEND_COPY)
#undef PEND_COPY
};

JSContext *pending_ctx(void)
{
    DCHECK(g_ctx != NULL, "the pending register was reached before pending_set_ctx named the session's "
                          "context — every read and write here uses it");
    return g_ctx;
}
#define pend_ctx() pending_ctx()

/* The register's arrival bound (pending_arrival_by): [entry ordinal, due point], or absent. It is
   the register's and not the record's because an owed record is one object every arm holding it names (the host
   fills it), while the bound is one arm's premise. */
static JSAtom g_arrival_by_atom;
/* The register's arrival order (pending_order_due): [entry ordinal, stamp, ...], replaced whole at each write, so a
   fork shares it; absent for none. The register's for the bound's reason. */
static JSAtom g_arrival_order_atom;
static JSAtom g_resting_atom;   /* a register's mark that it is an unwritten stub's (pend_resting) */
static uint32_t pend_bound(JSValueConst reg, int64_t *due);
static int64_t pend_due_with(JSValueConst reg, int i, uint32_t bound, int64_t bound_due);
static int pend_next_due_at(JSValueConst reg, int64_t *due);
static void pend_list_put(JSValueConst list, uint32_t i, JSValue v);

static void pend_atoms(void)
{
    static const char *const NAMES[PEND_FIELD_COUNT] = {
#define PEND_NAME(id, name, copy, dflt) name,
        PENDING_FIELDS(PEND_NAME)
#undef PEND_NAME
    };
    int i;
    if (g_atoms_ready) return;
    for (i = 0; i < PEND_FIELD_COUNT; i++) g_field[i] = JS_NewAtom(pend_ctx(), NAMES[i]);
    g_len_atom = JS_NewAtom(pend_ctx(), "length");
    g_rv_owed_atom[PEND_RV_SYNC] = JS_NewAtom(pend_ctx(), "syncOwed");
    g_rv_owed_atom[PEND_RV_ASYNC] = JS_NewAtom(pend_ctx(), "asyncOwed");
    g_arrival_by_atom = JS_NewAtom(pend_ctx(), "arrivalBy");
    g_arrival_order_atom = JS_NewAtom(pend_ctx(), "arrivalOrder");
    g_resting_atom = JS_NewAtom(pend_ctx(), "resting");
    g_atoms_ready = 1;
}

/* NAMED BY THE ONE FLOW CONSTRUCTOR, and only the FIRST time. Every flow is born in flow_new, so no host can
   forget this the way a per-host line can be forgotten — which is the same failure the world registry's release
   already had in one of the three. It keeps the FIRST context because that is the agent's root realm: a child
   realm's context can be freed while the frontier that outlives it still holds registers to read. */
void pending_set_ctx(JSContext *ctx) { if (!g_ctx) g_ctx = ctx; }

void pending_free_ctx(JSContext *ctx)
{
    int i;
    /* AND THE FRONTIER-WIDE SET BUILT OUT OF THESE REGISTERS, released here for the atoms' reason exactly: it
       holds a counted reference to every outstanding record, so an index left standing across a runtime
       boundary is a handle into a freed heap that the next session's first reply would write through. Its own
       closing assert is that nothing is left in it — see pending_index_reset. */
    pending_index_reset(ctx);
    DCHECK(g_rv_n == 0, "registers owed a rendezvous outlived the session's context — every register leaves the "
                        "owed set at pending_free, so one was dropped without it");
    DCHECKF(g_rv_ix_n == 0, "the owed set's index still holds %d registers with the set empty", g_rv_ix_n);
    PendRvRegs_free(&g_rv_regs);
    g_rv_n = 0;
    PendRvIx_free(&g_rv_ix);
    g_rv_ix_cap = g_rv_ix_n = 0;
    if (g_atoms_ready) {
        for (i = 0; i < PEND_FIELD_COUNT; i++) JS_FreeAtom(ctx, g_field[i]);
        JS_FreeAtom(ctx, g_len_atom);
        JS_FreeAtom(ctx, g_rv_owed_atom[PEND_RV_SYNC]);
        JS_FreeAtom(ctx, g_rv_owed_atom[PEND_RV_ASYNC]);
        JS_FreeAtom(ctx, g_arrival_by_atom);
        JS_FreeAtom(ctx, g_arrival_order_atom);
        JS_FreeAtom(ctx, g_resting_atom);
        g_atoms_ready = 0;
    }
    g_ctx = NULL;
}

/* ---- reads ------------------------------------------------------------------------------------------------
   A read is never captured, so none of these brackets anything. They go through JS_GetOwnSlot rather than
   JS_GetProperty for the reason the COW delta does: it is the SLOT — no prototype walk, no accessor, no Proxy
   trap — and these records are null-prototype precisely so a page cannot answer a question the scheduler asks. */

static JSValue pend_own(JSValueConst obj, JSAtom a)
{
    JSValue v;
    if (JS_GetOwnSlot(pend_ctx(), &v, obj, a) <= 0) return JS_UNDEFINED;
    return v;
}

/* How many entries this register holds, asserted with CHECK in every build. JS_GetOwnSlot writes JS_UNDEFINED
   (int payload 0) before it looks, and JS_VALUE_GET_INT reads the int field whatever the tag, so a register with
   no `length`, or a non-integer one, would answer empty. An empty answer is a lost flow, not a wrong reading:
   every walk here is `for (i = 0; i < pend_len(reg); i++)`, so pending_ready delivers nothing and
   pending_count_kind reports no debt, and the next push lands at `pend_list_put(reg, pend_len(reg), e)`,
   overwriting index 0 and dropping one outstanding request per append, in every session that resumes the
   frontier. The invariant is this file's own: the register is the Array allocated here, its elements are
   defined (pend_list_put) so no setter a page puts on %Array.prototype% answers for it, and `length` is present
   from its first instant, so a violation is a register something outside this file created, not input. */
static int pend_len(JSValueConst arr)
{
    JSValue v;
    int n = 0;
    if (!JS_IsObject(arr)) return 0;
    pend_atoms();
    CHECK(JS_GetOwnSlot(pend_ctx(), &v, arr, g_len_atom) > 0,
          "engine: a pending register has no own `length` — it is not the Array this file builds. Reading past "
          "this would answer EMPTY for a register that holds outstanding requests, so every flow parked on one "
          "of them is never resumed and the next append overwrites index 0");
    CHECK(JS_VALUE_GET_TAG(v) == JS_TAG_INT,
          "engine: a pending register's length is not a small integer — the register is this file's own Array "
          "and nothing outside it appends, so the int this would read out of another tag's payload is not a "
          "count of anything and decides both which entries are walked and where the next one lands");
    n = JS_VALUE_GET_INT(v);
    JS_FreeValue(pend_ctx(), v);
    return n;
}

/* HOW MANY UNANSWERED RENDEZVOUS OF ONE CLASS THIS REGISTER HOLDS — the blocking class is the ONE fact
   `pending_blocked` is a predicate over — read without touching an entry. 0 for a register that has never
   held anything, which is JS_UNDEFINED and answers with a tag test, as `pend_len` does and for its reason.
   `CHECK` AND NOT `DCHECK`, AND THIS DIFF IS WHAT MADE THAT SO. The value is load-bearing in RELEASE — the
   per-opcode preempt hook decides on it there — so a DCHECK would be compiled out in precisely the build where
   the read happens, and what it guards is not a crash but a PLAUSIBLE ANSWER: `JS_GetOwnSlot` writes
   JS_UNDEFINED into `*pval` before it looks, so a missing slot reads back as 0 through JS_VALUE_GET_INT and
   the register says "this flow is not blocked" for the rest of the session. That is §Architecture's
   defaulted-field defect exactly, with the default supplied by the accessor rather than by an author, and its
   consequence here is a flow spinning on an answer the host only gives between scheduler steps. Every register
   is built in this file with the slot present from its first instant, so the absence is this file's own
   invariant broken and must not be proceeded past in production either. */
static int pend_rv_owed(JSValueConst reg, int cls)
{
    JSValue v;
    int n;

    DCHECK(cls == PEND_RV_SYNC || cls == PEND_RV_ASYNC, "a rendezvous count was read for no class");
    if (!JS_IsObject(reg)) return 0;
    pend_atoms();
    CHECK(JS_GetOwnSlot(pend_ctx(), &v, reg, g_rv_owed_atom[cls]) > 0,
          "engine: a pending register carries no count of one class of rendezvous it is owed — every register "
          "is built in solver/pending.c with that slot present, so its absence is a register something outside "
          "this file created, and the preempt hook would read a BLOCKED flow as runnable and spin it on a "
          "question the host only answers between scheduler steps");
    CHECK(JS_VALUE_GET_TAG(v) == JS_TAG_INT,
          "engine: a pending register's count of one class of rendezvous it is owed is not a small integer — "
          "this file is that slot's only writer and writes an int at every one of them");
    n = JS_VALUE_GET_INT(v);
    JS_FreeValue(pend_ctx(), v);
    return n;
}

static size_t pend_rv_ix_home(const void *reg)
{
    uint64_t h = (uint64_t)(uintptr_t)reg * 0x9E3779B97F4A7C15ull;
    return (size_t)(h >> 17) & (size_t)(g_rv_ix_cap - 1);
}

/* The slot holding `reg`, or the empty slot where it would go. */
static size_t pend_rv_ix_find(const void *reg)
{
    size_t m = (size_t)g_rv_ix_cap - 1, h = pend_rv_ix_home(reg);

    while (RV_IX(h)->reg && RV_IX(h)->reg != reg) h = (h + 1) & m;
    return h;
}

/* A register's index in the owed set, -1 when it is not a member. */
static int pend_rv_at(JSValueConst reg)
{
    size_t h;
    int at;

    if (g_rv_ix_cap == 0) return -1;
    h = pend_rv_ix_find(JS_VALUE_GET_PTR(reg));
    if (!RV_IX(h)->reg) return -1;
    at = RV_IX(h)->at;
    DCHECKF(at >= 0 && at < g_rv_n && JS_VALUE_GET_PTR(*RV_REG(at)) == JS_VALUE_GET_PTR(reg),
            "the owed set's index places a register at %d of %d members, and the member there is another "
            "register — the index and the set are written together in pend_rv_join and pend_rv_leave only",
            at, g_rv_n);
    return at;
}

/* Records that `reg` stands at `at`, adding it to the index or moving it within it. */
static void pend_rv_ix_put(const void *reg, int at)
{
    size_t h;

    if ((g_rv_ix_n + 1) * 2 > g_rv_ix_cap) {
        PendRvIx old = g_rv_ix;
        int ocap = g_rv_ix_cap, i;

        g_rv_ix_cap = ocap ? ocap * 2 : 128;
        g_rv_ix = (PendRvIx){ PAGED_INIT(PendRvSlot, calloc) };
        CHECK(PendRvIx_grow(&g_rv_ix, (size_t)g_rv_ix_cap),
              "engine: OOM growing the index of the set of registers owed a rendezvous");
        for (i = 0; i < ocap; i++) {
            const PendRvSlot *o = PendRvIx_at(&old, (size_t)i);
            if (o->reg) *RV_IX(pend_rv_ix_find(o->reg)) = *o;
        }
        PendRvIx_free(&old);
    }
    h = pend_rv_ix_find(reg);
    if (!RV_IX(h)->reg) { RV_IX(h)->reg = reg; g_rv_ix_n++; }
    RV_IX(h)->at = at;
}

/* Removes `reg` from the index, shifting back every later member of its probe run so no lookup stops early. */
static void pend_rv_ix_del(const void *reg)
{
    size_t m = (size_t)g_rv_ix_cap - 1, hole = pend_rv_ix_find(reg), j;

    DCHECK(RV_IX(hole)->reg == reg, "a register left the owed set's index without being in it");
    RV_IX(hole)->reg = NULL;
    g_rv_ix_n--;
    for (j = (hole + 1) & m; RV_IX(j)->reg; j = (j + 1) & m) {
        size_t home = pend_rv_ix_home(RV_IX(j)->reg);
        /* The entry at j may fill the hole when its home is not cyclically within (hole, j]. */
        if (((j - home) & m) >= ((j - hole) & m)) {
            *RV_IX(hole) = *RV_IX(j);
            RV_IX(j)->reg = NULL;
            hole = j;
        }
    }
}

/* Puts `reg` at the end of the owed set. */
static void pend_rv_join(JSValueConst reg)
{
    CHECK(PendRvRegs_grow(&g_rv_regs, (size_t)g_rv_n + 1), "engine: OOM growing the set of registers owed a rendezvous");
    *RV_REG(g_rv_n) = (JSValue)reg;
    pend_rv_ix_put(JS_VALUE_GET_PTR(reg), g_rv_n++);
    DCHECKF(g_rv_ix_n == g_rv_n && pend_rv_at(reg) == g_rv_n - 1,
            "a register joined the owed set and the index disagrees: %d indexed against %d members, the "
            "newcomer at %d", g_rv_ix_n, g_rv_n, pend_rv_at(reg));
}

/* Takes `reg` out of the owed set, moving the last member into its place. */
static void pend_rv_leave(JSValueConst reg, int at)
{
    DCHECK(at >= 0 && at < g_rv_n && JS_VALUE_GET_PTR(*RV_REG(at)) == JS_VALUE_GET_PTR(reg),
           "a register's index into the owed set names another member — the index and the set are written "
           "together here and in pend_rv_join only");
    pend_rv_ix_del(JS_VALUE_GET_PTR(reg));
    *RV_REG(at) = *RV_REG(--g_rv_n);
    if (at < g_rv_n) pend_rv_ix_put(JS_VALUE_GET_PTR(*RV_REG(at)), at);
    DCHECKF(g_rv_ix_n == g_rv_n && pend_rv_at(reg) == -1 && (at == g_rv_n || pend_rv_at(*RV_REG(at)) == at),
            "a register left the owed set and the index disagrees: %d indexed against %d members, the leaver "
            "at %d, the member moved into %d at %d", g_rv_ix_n, g_rv_n, pend_rv_at(reg), at,
            at < g_rv_n ? pend_rv_at(*RV_REG(at)) : -2);
}

static void pend_put(JSValueConst obj, int field, JSValue v);

/* Whether the register is an unwritten stub's (pending_stand_ins_take), whose flow reads no record's heap fields. */
static bool pend_resting(JSValueConst reg)
{
    JSValue v = pend_own(reg, g_resting_atom);
    const bool resting = JS_VALUE_GET_TAG(v) == JS_TAG_BOOL && JS_VALUE_GET_BOOL(v);

    DCHECK(JS_VALUE_GET_TAG(v) == JS_TAG_BOOL, "a pending register carries no resting mark — pend_register_new "
                                               "defines it with the counts");
    JS_FreeValue(pend_ctx(), v);
    return resting;
}

/* The fields of a record that hold its asker's heap, given back once only unwritten stubs name it; an answered
   record's value goes with them, since a rebuild rows its id, slot and due point. Every field exists on every
   record, so the writes replace values and allocate nothing. */
static void pend_strip(JSValueConst e)
{
    static const int strip[] = { PEND_RESOLVE, PEND_SCRIPT_EL, PEND_ADDRESS_VALUE, PEND_ADDRESS_URL };

    cow_engine_write_begin();
    for (size_t s = 0; s < sizeof strip / sizeof strip[0]; s++) pend_put(e, strip[s], JS_UNDEFINED);
    if (pending_get_int(e, PEND_REPLY_ID) != 0) pend_put(e, PEND_VALUE, JS_UNDEFINED);
    cow_engine_write_end();
}

/* A register lets `e` go; the last one that reads it leaves it to unwritten stubs, which need none of its heap. */
static void pend_unname(JSValueConst e, bool reads)
{
    if (pending_index_unname(e, reads)) pend_strip(e);
}

/* A new register, its two counts zero from its first instant, so no reader meets a missing slot. */
static JSValue pend_register_new(void)
{
    JSValue reg;
    int r = 0;

    pend_atoms();
    reg = JS_NewArray(pend_ctx());
    CHECK(!JS_IsException(reg), "engine: OOM allocating a flow's pending register");
    cow_engine_write_begin();
    r |= JS_DefinePropertyValue(pend_ctx(), reg, g_rv_owed_atom[PEND_RV_SYNC], JS_NewInt32(pend_ctx(), 0),
                                JS_PROP_C_W_E) < 0;
    r |= JS_DefinePropertyValue(pend_ctx(), reg, g_rv_owed_atom[PEND_RV_ASYNC], JS_NewInt32(pend_ctx(), 0),
                                JS_PROP_C_W_E) < 0;
    r |= JS_DefinePropertyValue(pend_ctx(), reg, g_resting_atom, JS_FALSE, JS_PROP_C_W_E) < 0;
    cow_engine_write_end();
    CHECK(!r, "engine: OOM defining a new pending register's counts");
    return reg;
}

/* …AND EVERY SITE THAT MOVES IT, IN ONE PLACE. Stated as an ABSOLUTE rather than a delta, so a caller cannot
   pass a new value computed from a read this file did not make. Bracketed like every other register write
   (pending.h: no delta may capture this register); the brackets nest, so a caller already inside one pays
   nothing for this. The owed set follows the sum of the two counts here. */
static void pend_rv_owed_set(JSValueConst reg, int cls, int n)
{
    int r, at, owed;

    DCHECK(cls == PEND_RV_SYNC || cls == PEND_RV_ASYNC, "a rendezvous count was written for no class");
    DCHECK(JS_IsObject(reg), "a synchronous-request count was written onto something that is not a register");
    DCHECK(n >= 0, "a pending register was told it is owed a NEGATIVE number of synchronous requests — the "
                   "count is one per unanswered entry of that kind, so this is a second decrement for one "
                   "entry, or a decrement for an entry this register never held");
    pend_atoms();
    cow_engine_write_begin();
    r = JS_DefinePropertyValue(pend_ctx(), reg, g_rv_owed_atom[cls], JS_NewInt32(pend_ctx(), n), JS_PROP_C_W_E);
    cow_engine_write_end();
    DCHECK(r >= 0, "a pending register's synchronous-request count could not be defined — the register is the "
                   "plain Array this file allocated");
    (void)r;
    at = pend_rv_at(reg);
    owed = pend_rv_owed(reg, PEND_RV_SYNC) + pend_rv_owed(reg, PEND_RV_ASYNC) > 0;
    if (owed && at < 0) {
        pend_rv_join(reg);
    } else if (!owed && at >= 0) {
        pend_rv_leave(reg, at);
    }
}

int pending_owed_register_count(void) { return g_rv_n; }

JSValueConst pending_owed_register(int i)
{
    DCHECK(i >= 0 && i < g_rv_n, "the owed set was read past its members");
    return *RV_REG(i);
}

int pending_count(JSValueConst reg) { return pend_len(reg); }

void pend_recs_push(PendRecs *l, JSValue rec)
{
    CHECK(paged_grow(&l->p, (size_t)l->n + 1), "engine: OOM listing the records a write reaches");
    *(JSValue *)paged_at(&l->p, (size_t)l->n++) = rec;
}

void pend_recs_free(JSContext *ctx, PendRecs *l)
{
    for (int i = 0; i < l->n; i++) JS_FreeValue(ctx, *(JSValue *)paged_at(&l->p, (size_t)i));
    paged_free(&l->p);
    l->n = 0;
}

/* …AND HOW MANY OF ONE KIND — see pending.h. Written here beside the whole count so the two are read together:
   a caller that wants "what does this register owe" almost always wants it per kind, because the two debts are
   settled through different doors. */
int pending_count_kind(JSValueConst reg, int kind)
{
    int n = pend_len(reg), i, c = 0;

    for (i = 0; i < n; i++) {
        JSValue e = pending_entry(reg, i);
        if (pending_get_int(e, PEND_KIND) == kind) c++;
        JS_FreeValue(pend_ctx(), e);
    }
    return c;
}

JSValue pending_entry(JSValueConst reg, int i)
{
    JSValue e;
    DCHECK(i >= 0 && i < pend_len(reg), "a pending entry was asked for past the end of its register");
    e = JS_GetPropertyUint32(pend_ctx(), reg, (uint32_t)i);
    DCHECK(JS_IsObject(e), "a pending register held something that is not an entry record");
    return e;
}

JSValue pending_get(JSValueConst e, int field)
{
    DCHECK(field >= 0 && field < PEND_FIELD_COUNT, "a pending field was read by an id the record does not have");
    pend_atoms();
    return pend_own(e, g_field[field]);
}

int64_t pending_get_int(JSValueConst e, int field)
{
    JSValue v = pending_get(e, field);
    int64_t n = 0;
    if (JS_VALUE_GET_TAG(v) == JS_TAG_INT) n = JS_VALUE_GET_INT(v);
    else if (JS_VALUE_GET_TAG(v) == JS_TAG_BOOL) n = JS_VALUE_GET_BOOL(v);
    else JS_ToInt64(pend_ctx(), &n, v);
    JS_FreeValue(pend_ctx(), v);
    return n;
}

/* IS THE HOST OWED THIS ENTRY — the ONE condition the three questions below are made of, and the same one
   engine_pending_fetches and engine_host_requests skip a record on. An entry carries a value or it does not;
   what DIFFERS between the callers is which kinds they are asking about, never what "owed" means. Written once
   here so the predicates and the list the host is actually shown cannot drift apart. Cheap by construction — one own-slot read of a boolean — and
   the reason that matters has MOVED rather than gone: it used to be that `pending_blocked` asked it at every
   suspend point the interpreter offers, and that path no longer reads an entry at all. What still reads it is
   every walking predicate below (`pending_ready`, `pending_deliverable_count`, `pending_outstanding`),
   each of which pays this once per ENTRY over a register
   that only grows — so the cost of this line is multiplied by a number nothing bounds, which is the residual
   pending.h names at `pending_ready`. */
static int pend_owed(JSValueConst e)
{
    return !pending_get_int(e, PEND_HAVE_VALUE);
}

/* …AND THE HALF OF IT THE HOST CAN STILL ACT ON, WHICH IS A DIFFERENT QUESTION AND USED TO BE THE SAME ONE.
   The paragraph above is right that "owed" has one meaning; what it did not have was a second thing to ask,
   and a decline is that second thing. An entry the trusted zone has REFUSED is still unanswered — its flow is
   parked at the line that asked, so `pending_outstanding` above must go on saying so or the flow reads as
   FINISHED and its whole timeline is torn down — and the host is nonetheless owed NOTHING for it: no reply is
   coming and the joins do not list it.
   So the two diverge here and nowhere else: "is this flow still waiting" is `pend_owed`, and "can the host
   still be asked" is this. */
int pending_entry_host_owed(JSValueConst e)
{
    return pend_owed(e) && !pending_entry_declined(e);
}

int pending_entry_owed(JSValueConst e)
{
    return pend_owed(e);
}

int pending_entry_declined(JSValueConst e)
{
    JSValue d = pending_get(e, PEND_DECLINED);
    int hit;

    /* THE REASON OR NOTHING, AND NOTHING IS A POSITIVE STATEMENT. JS_NULL is "this zone has refused nothing
       about this request"; a STRING is the refusal, and it carries the sentence that explains it. A third
       shape would be a caller writing this field from outside engine_decline, so it crashes rather than
       being read as either answer. */
    DCHECK(JS_IsNull(d) || JS_IsString(d),
           "a pending record's refusal is neither the JS_NULL that means `nothing has been refused` nor the "
           "reason string a refusal is — engine_decline is the field's one writer and it writes the trusted "
           "zone's own words, so a third shape is a write from somewhere that does not hold a refusal");
    hit = JS_IsString(d);
    JS_FreeValue(pend_ctx(), d);
    return hit;
}

/* A refusal whose arms the register has not forked, landed or not: it arrives at the entry's due point, as an
   answer does (pending_land_due). */
static int pend_decline_untaken(JSValueConst e)
{
    return pending_entry_declined(e) && !pending_get_int(e, PEND_DECLINE_TAKEN);
}

#if APICLIENT_DEV
/* THE SCAN THE COUNT REPLACED, KEPT AS THE ORACLE AND NEVER AS A PATH. Nothing returns its answer: it is only
   ever compared against the count, at the two sites that already walk the whole register anyway — the fork and
   the release — so there is no predicate anywhere choosing between two implementations of one question
   (§A-superseded-system-is-DELETED-in-the-same-diff), and the audit costs nothing that was not already paid.
   IT IS DELIBERATELY NOT CALLED FROM `pending_blocked`. engine.c makes the identical statement about the value
   yield's membership assert — "membership is an O(flows) scan and the read is per-opcode, so putting it there
   would make the dev build's hot path linear in the frontier" — and this is that rule about this register: an
   audit ON the hook's read would rebuild in dev exactly the walk this removes, so the dev and release builds
   would no longer be the same scheduler. */
static int pend_rv_owed_walk(JSValueConst reg, int cls)
{
    int n = pend_len(reg), i, c = 0;

    for (i = 0; i < n; i++) {
        JSValue e = pending_entry(reg, i);
        if (pending_get_int(e, PEND_KIND) == FLOW_PENDING_HOSTREQ && pend_owed(e) &&
            !pending_get_int(e, PEND_ASYNC) == (cls == PEND_RV_SYNC)) c++;
        JS_FreeValue(pend_ctx(), e);
    }
    return c;
}

/* WHICH SLOT OF THIS REGISTER NAMES THIS RECORD, or -1 — the half of `pending_answer_rendezvous`'s pairing that only
   the register can confirm, since a record carries no way back to the registers that name it (which is the
   whole reason that door takes one). O(entries) and affordable for exactly the reason the walk above is: it
   runs once per synchronous answer and never on the hook's path. */
static int pend_slot_of(JSValueConst reg, JSValueConst rec)
{
    int n = pend_len(reg), i;

    for (i = 0; i < n; i++) {
        JSValue e = pending_entry(reg, i);
        int hit = JS_VALUE_GET_PTR(e) == JS_VALUE_GET_PTR(rec);
        JS_FreeValue(pend_ctx(), e);
        if (hit) return i;
    }
    return -1;
}
#endif

int pending_blocked(JSValueConst reg) { return pend_rv_owed(reg, PEND_RV_SYNC) > 0; }


/* CAN flow_deliver_one_reply TAKE THIS ENTRY — the one condition the two questions below are made of, written
   once here for the reason `pend_owed` above is: what differs between the callers is whether they want to know
   THAT there is one or HOW MANY there are, never what "deliverable" means, and a second spelling of it would let
   the arm's guard and the arm's debt disagree about the same register.
   THE KIND IS HALF THE QUESTION — see pending.h. A HOSTREQ's answer belongs to the machine that is parked at the
   call site which asked for it; flow_deliver_one_reply never delivers one, so a register holding nothing else is
   not ready and its flow must go on waiting for its own resume rather than be sent to a delivery that would take
   the answer away from it. */
static int pend_deliverable(JSValueConst e)
{
    int kind = (int)pending_get_int(e, PEND_KIND);

    /* A parsing-blocking script's reply is taken by the parse task that waits on it, never delivered. */
    return pending_get_int(e, PEND_HAVE_VALUE) != 0 && pending_get_int(e, PEND_DUE) == 0 &&
           kind != FLOW_PENDING_PARSER_SCRIPT && (kind != FLOW_PENDING_HOSTREQ || pending_get_int(e, PEND_ASYNC));
}

/* WHICH ENTRY THE NEXT DELIVERY WILL TAKE — the ONE answer to that question in this engine, and the reason it
   is a function rather than a walk each caller writes. Three callers need it and they needed it for three
   different-looking reasons: `pending_ready` asks WHETHER there is one, `pending_ready_next_seq` asks for its
   ARRIVAL STAMP so the ladder can order against it, and flow_deliver_one_reply asks for the INDEX so it can
   settle it. Those are one question, and this is §A-FIX-OF-THE-FORM-"X-IS-NOT-HOW-TO-ASK-Q"'s canonical
   spelling: a second correct answer beside it is the shape that drifts, and it DID drift — see
   `pending_ready_next_seq`, whose retired wording is kept there because the drift is re-derivable.
   FIRST BY INDEX, which is what makes it an ANSWER and not a choice: the delivery walks from 0 and takes the
   first entry past `pend_deliverable`, so the first such index IS the next reply by definition, whatever order
   the register happens to be in. Nothing here needs the register to be sorted and nothing here asserts that it
   is. −1 for a register that can deliver nothing, which is the same positive statement `pending_ready` used to
   make as a boolean. */
int pending_next_deliverable(JSValueConst reg)
{
    int n = pend_len(reg), i;
    for (i = 0; i < n; i++) {
        JSValue e = pending_entry(reg, i);
        int hit = pend_deliverable(e);
        JS_FreeValue(pend_ctx(), e);
        if (hit) return i;
    }
    return -1;
}

void pending_restamp_answered(JSValueConst reg, uint64_t (*next)(void))
{
    int n = pend_len(reg), i;

    DCHECK(next != NULL, "the answered replies were re-stamped with no clock to stamp them from");
    for (i = 0; i < n; i++) {
        JSValue e = pending_entry(reg, i);
        int hit = pend_deliverable(e);

        JS_FreeValue(pend_ctx(), e);
        if (!hit) continue;
        e = pending_unshare(reg, i);
        pending_set_int(e, PEND_WORK_SEQ, (int64_t)next());
        JS_FreeValue(pend_ctx(), e);
    }
    /* An answer the clock passed and no step boundary has landed arrives after the deadline's task too, so the stamp
       that task's push reserved for it (pending_order_due) goes, and its landing mints one. */
    if (!JS_IsObject(reg)) return;
    cow_engine_write_begin();
    CHECK(JS_DefinePropertyValue(pend_ctx(), reg, g_arrival_order_atom, JS_UNDEFINED, JS_PROP_C_W_E) >= 0,
          "engine: a register's arrival order could not be dropped");
    cow_engine_write_end();
}

/* The stamp the register's arrival order holds for entry ordinal `entry`, 0 for none. */
static uint64_t pend_order_seq(JSValueConst reg, uint32_t entry)
{
    JSValue l = JS_GetProperty(pend_ctx(), reg, g_arrival_order_atom);
    int64_t v = 0;

    for (uint32_t i = 0, n = JS_IsArray(l) ? (uint32_t)pend_len(l) : 0; i < n && v == 0; i += 2) {
        JSValue k = JS_GetPropertyUint32(pend_ctx(), l, i), s = JS_GetPropertyUint32(pend_ctx(), l, i + 1);
        int64_t at = 0;

        CHECK(JS_ToInt64(pend_ctx(), &at, k) == 0 && (at != (int64_t)entry || JS_ToInt64(pend_ctx(), &v, s) == 0),
              "engine: a register's arrival order holds something other than numbers");
        JS_FreeValue(pend_ctx(), k);
        JS_FreeValue(pend_ctx(), s);
    }
    JS_FreeValue(pend_ctx(), l);
    return (uint64_t)v;
}

void pending_order_due(JSValueConst reg, int64_t now, uint64_t (*next)(void))
{
    int64_t due;

    if (!JS_IsObject(reg) || pend_len(reg) == 0) return;
    if (pend_next_due_at(reg, &due) < 0 || due > now) return;
    for (;;) {
        int n = pend_len(reg), at = -1;
        int64_t best = 0, bound_due;
        uint32_t bound = pend_bound(reg, &bound_due), k = 0;
        JSValue l;

        for (int i = 0; i < n; i++) {
            JSValue e = pending_entry(reg, i);
            int64_t d = pend_due_with(reg, i, bound, bound_due);

            if (d > 0 && d <= now && (pending_get_int(e, PEND_HAVE_VALUE) || pending_entry_host_owed(e)) &&
                (at < 0 || d < best) && pend_order_seq(reg, pending_entry_ordinal(reg, i)) == 0) {
                at = i;
                best = d;
            }
            JS_FreeValue(pend_ctx(), e);
        }
        if (at < 0) return;
        /* The record is this engine's own, made where the flow happened to pass the point. */
        JS_FlowRealizeBegin();
        cow_engine_write_begin();
        l = JS_NewArray(pend_ctx());
        CHECK(!JS_IsException(l), "engine: OOM ordering a register's arrivals");
        for (int i = 0; i < n; i++) {
            uint32_t entry = pending_entry_ordinal(reg, i);
            uint64_t seq = i == at ? next() : pend_order_seq(reg, entry);

            if (seq == 0) continue;
            pend_list_put(l, k++, JS_NewInt64(pend_ctx(), entry));
            pend_list_put(l, k++, JS_NewInt64(pend_ctx(), (int64_t)seq));
        }
        CHECK(JS_DefinePropertyValue(pend_ctx(), reg, g_arrival_order_atom, l, JS_PROP_C_W_E) >= 0,
              "engine: a register's arrival order could not be defined");
        cow_engine_write_end();
        JS_FlowRealizeEnd();
    }
}

void pending_land_due(JSValueConst reg, int64_t now, uint64_t (*next)(void))
{
    DCHECK(next != NULL && now >= 0, "answers were landed with no clock to stamp them, or at a negative point");
    /* In due order, a tie by index; an unanswered entry the host owes stops the walk, since everything due after
       it arrives after it. A refusal is an answer here: it lands with its due cleared and takes no arrival
       stamp, since its arms are forked (flow_decline_fork) rather than delivered. */
    for (;;) {
        int n = pend_len(reg), i, at = -1, answered = 0, have_at = 0;
        int64_t best = 0, bound_due;
        uint32_t bound = pend_bound(reg, &bound_due);
        JSValue e;

        for (i = 0; i < n; i++) {
            int64_t due;
            int have, refused;

            due = pend_due_with(reg, i, bound, bound_due);
            e = pending_entry(reg, i);
            have = (int)pending_get_int(e, PEND_HAVE_VALUE);
            refused = pend_decline_untaken(e);
            if (due > 0 && due <= now && (have || refused || pending_entry_host_owed(e)) && (at < 0 || due < best)) {
                at = i;
                best = due;
                answered = have || refused;
                have_at = have;
            }
            JS_FreeValue(pend_ctx(), e);
        }
        if (at < 0 || !answered) return;
        if (bound != 0 && pending_entry_ordinal(reg, at) == bound) {
            /* The bound's entry lands, and the bound with it. */
            cow_engine_write_begin();
            CHECK(JS_DeleteProperty(pend_ctx(), reg, g_arrival_by_atom, 0) >= 0,
                  "engine: a register's arrival bound could not be deleted");
            cow_engine_write_end();
        }
        e = pending_unshare(reg, at);
        pending_set_int(e, PEND_DUE, 0);
        pending_set_int(e, PEND_LANDED, best);
        if (have_at) {
            uint64_t seq = pend_order_seq(reg, pending_entry_ordinal(reg, at));

            pending_set_int(e, PEND_WORK_SEQ, (int64_t)(seq ? seq : next()));
        }
        JS_FreeValue(pend_ctx(), e);
    }
}

int pending_answer_ahead(JSValueConst reg)
{
    int n = pend_len(reg), i, hit = 0;

    for (i = 0; i < n && !hit; i++) {
        JSValue e = pending_entry(reg, i);
        hit = pending_get_int(e, PEND_DUE) > 0 && pending_get_int(e, PEND_HAVE_VALUE);
        JS_FreeValue(pend_ctx(), e);
    }
    return hit;
}

/* The index of the entry pending_next_due reads, -1 for none, and its due point in `*due` (0 for none). */
static int pend_next_due_at(JSValueConst reg, int64_t *due)
{
    int n = pend_len(reg), i, at = -1;
    int64_t best = 0, bound_due;
    uint32_t bound = pend_bound(reg, &bound_due);

    for (i = 0; i < n; i++) {
        JSValue e = pending_entry(reg, i);
        int64_t d = pend_due_with(reg, i, bound, bound_due);

        if (d > 0 && (pending_get_int(e, PEND_HAVE_VALUE) || pending_entry_host_owed(e) ||
                      pend_decline_untaken(e)) && (best == 0 || d < best)) {
            best = d;
            at = i;
        }
        JS_FreeValue(pend_ctx(), e);
    }
    *due = best;
    return at;
}

int64_t pending_next_due(JSValueConst reg)
{
    int64_t due;

    pend_next_due_at(reg, &due);
    return due;
}

int pending_next_due_owed(JSValueConst reg)
{
    int64_t due;
    int i = pend_next_due_at(reg, &due), owed;
    JSValue e;

    if (i < 0) return 0;
    e = pending_entry(reg, i);
    owed = pending_entry_host_owed(e);
    JS_FreeValue(pend_ctx(), e);
    return owed;
}

uint32_t pending_entry_ordinal(JSValueConst reg, int i)
{
    JSValue e;
    int64_t k;

    DCHECKF(i >= 0 && i < pend_len(reg), "entry %d of a register of %d was asked its ordinal", i, pend_len(reg));
    e = pending_entry(reg, i);
    k = pending_get_int(e, PEND_ENTRY);
    JS_FreeValue(pend_ctx(), e);
    DCHECK(k > 0 && k <= UINT32_MAX, "a register entry holds no path ordinal — pending_push refuses one without");
    return (uint32_t)k;
}


/* The register's arrival bound: its entry ordinal (0 for none) and its due point at `*due`. */
static uint32_t pend_bound(JSValueConst reg, int64_t *due)
{
    JSValue b, v;
    int64_t entry = 0;

    *due = 0;
    if (!JS_IsObject(reg)) return 0;   /* a flow that never parked holds no register */
    pend_atoms();
    b = JS_GetProperty(pend_ctx(), reg, g_arrival_by_atom);
    if (JS_IsArray(b)) {
        v = JS_GetPropertyUint32(pend_ctx(), b, 0);
        CHECK(JS_ToInt64(pend_ctx(), &entry, v) == 0, "engine: a register's arrival bound names no entry");
        JS_FreeValue(pend_ctx(), v);
        v = JS_GetPropertyUint32(pend_ctx(), b, 1);
        CHECK(JS_ToInt64(pend_ctx(), due, v) == 0, "engine: a register's arrival bound holds no due point");
        JS_FreeValue(pend_ctx(), v);
        DCHECKF(entry > 0 && *due > 0, "a register's arrival bound names entry %lld by %lld", (long long)entry,
                (long long)*due);
    }
    JS_FreeValue(pend_ctx(), b);
    return (uint32_t)entry;
}

/* Entry `i`'s due point on this register's timeline: the record's, or the arrival bound's where that names the
   entry and is sooner. 0 for an entry landed or never given one. */
static int64_t pend_due_with(JSValueConst reg, int i, uint32_t bound, int64_t bound_due)
{
    JSValue e = pending_entry(reg, i);
    int64_t d = pending_get_int(e, PEND_DUE);

    JS_FreeValue(pend_ctx(), e);
    if (d > 0 && bound != 0 && bound_due < d && pending_entry_ordinal(reg, i) == bound) d = bound_due;
    return d;
}

int64_t pending_entry_due(JSValueConst reg, int i)
{
    int64_t bd;
    uint32_t b = pend_bound(reg, &bd);

    return pend_due_with(reg, i, b, bd);
}

void pending_arrival_by(JSValueConst reg, uint32_t entry, int64_t due)
{
    int n = pend_len(reg), i, k;
    int64_t held_due;
    uint32_t held = pend_bound(reg, &held_due);

    /* A bound whose entry landed or left the register (an aborted request) bounds nothing any more. */
    for (k = 0; k < n && pending_entry_ordinal(reg, k) != held; k++) {}
    if (k == n || pend_due_with(reg, k, 0, 0) == 0) held = 0;
    for (i = 0; i < n && pending_entry_ordinal(reg, i) != entry; i++) {}
    if (i == n) {
        DFAILF("the arrival of entry %u was placed on a register that does not hold the entry — the race names an "
               "entry the register's own selectors chose", (unsigned)entry);
        return;
    }
    DCHECKF(held == 0 || held == entry || pend_due_with(reg, i, 0, 0) <= held_due,
            "entry %u's arrival was placed by %lld while entry %u's bound by %lld stands unlanded — the race asks "
            "about the earliest arrival, and a bound is the next reply-clock unit, which nothing precedes",
            (unsigned)entry, (long long)due, (unsigned)held, (long long)held_due);
    if (pend_due_with(reg, i, held, held_due) > due) {
        JSValue b = JS_NewArray(pend_ctx());

        CHECK(!JS_IsException(b), "engine: OOM placing an arrival on a register");
        cow_engine_write_begin();
        pend_list_put(b, 0, JS_NewInt64(pend_ctx(), entry));
        pend_list_put(b, 1, JS_NewInt64(pend_ctx(), due));
        CHECK(JS_DefinePropertyValue(pend_ctx(), reg, g_arrival_by_atom, b, JS_PROP_C_W_E) >= 0,
              "engine: a register's arrival bound could not be defined");
        cow_engine_write_end();
    }
}

JSValue pending_arrival_example(JSValueConst reg, uint32_t entry, JSValue example)
{
    int n = pend_len(reg);

    for (int i = 0; i < n; i++) {
        JSValue e, held;

        if (pending_entry_ordinal(reg, i) != entry) continue;
        e = pending_entry(reg, i);
        held = pending_get(e, PEND_ARRIVAL_EXAMPLE);
        if (JS_IsUndefined(held)) {
            if (!JS_IsUndefined(example)) pending_set(e, PEND_ARRIVAL_EXAMPLE, JS_DupValue(pend_ctx(), example));
        } else {
            JS_FreeValue(pend_ctx(), example);
            example = held;
        }
        JS_FreeValue(pend_ctx(), e);
        return example;
    }
    DFAILF("the arrival of entry %u was asked its example of a register that does not hold the entry — both "
           "races name an entry the register's own selectors chose", (unsigned)entry);
    return example;
}

uint32_t pending_next_arrival(JSValueConst reg, int64_t *due)
{
    int n = pend_len(reg), i = pending_next_deliverable(reg);

    *due = 0;
    if (i >= 0) return pending_entry_ordinal(reg, i);
    for (i = 0; i < n; i++) {
        JSValue e = pending_entry(reg, i);
        int landed = pend_decline_untaken(e) && pending_get_int(e, PEND_DUE) == 0;

        JS_FreeValue(pend_ctx(), e);
        if (landed) return pending_entry_ordinal(reg, i);
    }
    i = pend_next_due_at(reg, due);
    return i >= 0 ? pending_entry_ordinal(reg, i) : 0;
}

int pending_due_owed(JSValueConst reg, int64_t now)
{
    int n = pend_len(reg), i, hit = 0;
    int64_t bound_due;
    uint32_t bound = pend_bound(reg, &bound_due);

    for (i = 0; i < n && !hit; i++) {
        JSValue e = pending_entry(reg, i);
        int64_t due = pend_due_with(reg, i, bound, bound_due);

        hit = due > 0 && due <= now && pending_entry_host_owed(e);
        JS_FreeValue(pend_ctx(), e);
    }
    return hit;
}

int pending_ready(JSValueConst reg)
{
    return pending_next_deliverable(reg) >= 0;
}

/* THE ARRIVAL STAMP OF THE ENTRY THE NEXT DELIVERY WILL TAKE — `pending_next_deliverable` decides WHICH entry
   that is and this only reads its stamp, which is the whole of why it is correct. The ladder orders the
   delivery arm against this number and then the delivery settles that same entry, so the two cannot be about
   different replies: there is one selector and this is a reader of it.
   THE RETIRED VERSION TOOK THE MINIMUM AND IS KEPT HERE BECAUSE IT IS WHAT A READER RE-DERIVES, and it was
   wrong in both build regimes. It read: walks for the minimum rather than taking the first hit, because a
   register is not ordered — `pending_push` appends and `pending_remove` compacts, and a fork copies the array,
   so index order is push order within one flow and says nothing across the ones a reply's own out-of-order
   answer leaves; the minimum over a set is the only reading that does not depend on that. The PREMISE is
   exactly right and the CONCLUSION does not follow: the consumer does not want a well-defined quantity over an
   unordered set, it wants THE STAMP OF THE REPLY THAT WILL BE DELIVERED, and the delivery takes the first by
   index. A minimum is a second answer to that question, and after any mid-register removal it is a DIFFERENT
   answer — so in release the arm earned its precedence from one reply's stamp and handed the turn to another.
   AND THE ASSERT THAT STOOD HERE WAS BOTH VACUOUS AND FALSE, which is why it is DELETED rather than repaired.
   It was `DCHECK(best == 0, …)` inside the deliverable branch, under a message about the register not being in
   arrival order — and `best` is set on the FIRST deliverable entry, so it fired on the SECOND one whatever the
   order. A COUNT test wearing an ordering message, and `pending_deliverable_count` exists precisely because a
   register may owe several. Its comment claimed the ordering holds by construction because `pending_remove`
   compacts and preserves relative order, and named a swap-remove as the thing that would break it:
   `pending_remove` IS the swap-remove, by its own comment, and the delivery performs one whenever it skipped
   an unanswered or HOSTREQ entry, which on a real page is the ordinary case. So it asserted a state the
   register's own removal primitive routinely produces — §Offensive-programming's concession rule, and it
   aborted the engine on every real site it was driven against. MEASURED: 12 corpus passes of 12 on two sites
   named this one line, 15 engine runs of 15 crashed, every census row null.
   0 FOR A REGISTER THAT CAN DELIVER NOTHING, which is the same positive statement `pending_ready` makes as a
   boolean and is why the two are read together at the ladder: a caller that asked this of an unready register
   and compared the 0 would put the delivery arm in front of everything, which is exactly backwards.
   RETIREMENT: this record goes when the ladder and the delivery take the entry through ONE call rather than two
   reads of one selector — the arm holding the index it ordered on and handing it to the settle — because the
   two cannot then be about different entries even in principle. MEASURED ABSENT with the command, so this
   condition is not born met: `grep -c 'pending_next_deliverable' engine/host/solver/engine.c` answers 0
   against `grep -c 'flow_pending_ready' engine/host/solver/engine.c` answering 3 as the armed control. */
JSValue pending_ready_next_asked_at(JSValueConst reg)
{
    int i = pending_next_deliverable(reg);
    JSValue e, at;

    if (i < 0) return JS_UNDEFINED;
    e = pending_entry(reg, i);
    at = pending_get(e, PEND_ASKED_AT);
    JS_FreeValue(pend_ctx(), e);
    return at;
}

uint64_t pending_ready_next_seq(JSValueConst reg)
{
    int i = pending_next_deliverable(reg);
    JSValue e;
    uint64_t s;

    if (i < 0) return 0;
    e = pending_entry(reg, i);
    s = (uint64_t)pending_get_int(e, PEND_WORK_SEQ);
    /* THE PUSH ASSERTS THIS AND IT IS ASSERTED AGAIN HERE, which is not a second copy of one check: the push's
       fires at the CONSTRUCTOR and this one fires on a record that was built elsewhere, forked, copied or
       written onto from outside pending.c — the three paths pending.h names as the ones a constructor's own
       assert cannot see. A 0 reaching this comparison would make the entry the oldest work item in its flow
       unconditionally. THIS one is two-sided and the deleted neighbour was not: a register really cannot hold a
       stamped-at-0 entry, and it really CAN hold two deliverable ones. */
    DCHECK(s != 0,
           "a deliverable reply register entry carries no arrival stamp — every push stamps one and the fork "
           "copies it, so a zero here is a record built or rewritten outside pending.c, and this comparison "
           "would hand it precedence over every program row and queued callback its flow holds");
    JS_FreeValue(pend_ctx(), e);
    return s;
}

/* HOW MANY DELIVERIES THIS REGISTER STILL OWES ITS OWN FLOW — see pending.h for what it is for. Deliberately
   NOT short-circuited: `pending_ready` answers a guard and this answers a DEBT, and a debt that stopped at the
   first member would be the level whose collapse this counter exists to end. */
int pending_deliverable_count(JSValueConst reg)
{
    int n = pend_len(reg), i, c = 0;

    for (i = 0; i < n; i++) {
        JSValue e = pending_entry(reg, i);
        if (pend_deliverable(e)) c++;
        JS_FreeValue(pend_ctx(), e);
    }
    return c;
}

int pending_outstanding(JSValueConst reg)
{
    int n = pend_len(reg), i;
    for (i = 0; i < n; i++) {
        JSValue e = pending_entry(reg, i);
        int hit = pend_owed(e);
        JS_FreeValue(pend_ctx(), e);
        if (hit) return 1;
    }
    return 0;
}

/* …AND THE SAME WALK OVER THE OTHER PREDICATE, WHICH IS THE ARITY `pending_entry_host_owed` WAS MISSING. The paragraph
   at `pending_entry_host_owed` says the two questions diverge "here and nowhere else" and pending.h says the host half
   "IS ASKED OF AN ENTRY AND NOT OF A REGISTER, which is a statement about who needs it" — and that was an
   enumeration of readers (the join, the reply debt, the fork) rather than a property, so it went wrong the way
   an enumeration does: TWO readers of the host question stand at a REGISTER, and both of them re-derived it
   from `pending_outstanding` and got the FLOW question instead. A refused entry is owed to the flow and owed by
   nobody, so both of them claimed a debt the host cannot be shown and neither could say which entry it meant.
   Written here so the question has one spelling at each arity, which is `pend_owed`'s own reason said once more
   about the predicate above it: what differs between callers is which KINDS they ask about, never what "owed"
   means, and a second spelling of it is the drift that comment exists to prevent. */
int pending_host_outstanding(JSValueConst reg)
{
    int n = pend_len(reg), i;
    for (i = 0; i < n; i++) {
        JSValue e = pending_entry(reg, i);
        int hit = pending_entry_host_owed(e);
        JS_FreeValue(pend_ctx(), e);
        if (hit) return 1;
    }
    return 0;
}

/* …AND THE THIRD MEMBER OF THE PARTITION, WHICH IS WHAT MAKES THE PAIR ABOVE A PAIR RATHER THAN A
   DIFFERENCE. `pending_entry_host_owed` is `pend_owed && !declined`, so per entry "owed" splits exactly two ways and
   this is the other half: an entry the trusted zone has REFUSED and this flow is still parked at. It is
   written as its own walk rather than left to be composed out of the two above for the reason pending.h
   already gives about the host question — what differs between callers is which KINDS they ask about, never
   what "owed" means, and a second spelling is the drift that rule exists to prevent. A caller that asked
   `pending_outstanding(reg) && !pending_host_outstanding(reg)` would be spelling this question in terms of
   two others, which is exactly how both register-arity readers of the host question got the flow question.
   THE PARTITION IS ASSERTED HERE AND NOWHERE ELSE, over the register this walk has just read, because this is
   the one place all three answers are in one hand. It is not vacuous: the three are three independent walks
   and an edit to any one of them can break the identity, which is the only thing standing between a future
   reader and a fourth spelling of "owed". */
int pending_declined_outstanding(JSValueConst reg)
{
    int n = pend_len(reg), i, hit_any = 0;

    for (i = 0; i < n; i++) {
        JSValue e = pending_entry(reg, i);
        int hit = pend_owed(e) && pending_entry_declined(e);
        JS_FreeValue(pend_ctx(), e);
        if (hit) { hit_any = 1; break; }
    }
    DCHECK(pending_outstanding(reg) == (pending_host_outstanding(reg) || hit_any),
           "a register's three outstanding questions stopped partitioning it — `owed` is exactly "
           "`owed-and-askable` OR `owed-and-refused` per entry, so the three walks over it must agree, and "
           "they no longer do. One of them has been edited away from `pend_owed`, which means some caller is "
           "now getting a fourth answer to a question this file states has only three");
    return hit_any;
}

int pending_entry_decline_fork_owed(JSValueConst e)
{
    return pend_decline_untaken(e) && pending_get_int(e, PEND_DUE) == 0;
}

int pending_arrival_outstanding(JSValueConst reg)
{
    int n = pend_len(reg), i, hit = 0;

    for (i = 0; i < n && !hit; i++) {
        JSValue e = pending_entry(reg, i);

        hit = pending_entry_host_owed(e) || pend_decline_untaken(e);
        DCHECK(!hit || pend_owed(e),
               "an arrival is outstanding on an entry its flow does not wait on — an entry the host can still "
               "answer and a refusal whose arms are not forked both carry no value, so a refused record took a "
               "reply before flow_decline_fork marked its copy");
        /* an answer still ahead on this flow's path arrives later, as an unanswered one does */
        hit = hit || pend_deliverable(e) || (pending_get_int(e, PEND_DUE) > 0 && pending_get_int(e, PEND_HAVE_VALUE));
        JS_FreeValue(pend_ctx(), e);
    }
    return hit;
}

/* ---- writes -----------------------------------------------------------------------------------------------
   EVERY ONE OF THEM IS BRACKETED, and that is the invariant this file exists to hold — see pending.h. */

static void pend_put(JSValueConst obj, int field, JSValue v)
{
    int r = JS_DefinePropertyValue(pend_ctx(), obj, g_field[field], v, JS_PROP_C_W_E);
    DCHECK(r >= 0, "a pending record's field could not be defined — the record is a plain null-prototype "
                   "object this file allocated one line earlier");
    (void)r;
}

/* THE OWN-PROPERTY COUNT, DECLARED HERE AND DEFINED BESIDE THE CLONE THAT WAS ITS FIRST READER. It is the one
   thing this file asserts about a record's SHAPE, and it is asked at both ends of a record's life — where it is
   built and where it is copied — so it is declared before the first of them rather than moved to sit above it.
   Side-effect-free (it enumerates and frees the enumeration), which is what lets a DCHECK's condition call it. */
static int pend_own_count(JSValueConst e);

/* See pending.h. TWO FACTS, TWO OWNERS, ONE COMPOSITION — and the conjunction is the whole content: a
   parser-inserted park is a request a real load makes ONLY while the path that produced the row has stood on
   no contradicted arm, because a `document.write` on a forced arm produces a parser-inserted row of that
   flow's own sequence and of nothing else. Taking either fact alone reports the other one's answer. */
int pending_prov_compose(int kind, int path_forced, int parser_inserted)
{
    DCHECK(path_forced == 0 || path_forced == 1,
           "a park stated a forced-path mark that is neither set nor clear — it comes from flow_path_forced, "
           "which asserts the same thing at the other end, so a third value is a caller that computed this "
           "somewhere else");
    /* IT IS A FACT THIS CODEBASE COMPUTES AND NEVER PAGE INPUT, so it is asserted rather than tolerated:
       HTML §4.12.1.1's `parser document` is stated by whichever of this engine's own components inserted the
       element (core/html/html_script.c's tree-construction door, core/dom/element.c's insertion steps, the
       loader's markup inventory), and no byte a page or a server wrote reaches it. */
    DCHECK(parser_inserted == 0 || parser_inserted == 1,
           "a park stated a parser-inserted mark that is neither set nor clear — HTML §4.12.1.1 "
           "\"Processing model\" makes it a BOOLEAN read off the element's `parser document`, and every "
           "caller states it from a `bool` of its own, so a third value is a caller that computed this "
           "somewhere else");
    DCHECK(kind >= FLOW_PENDING_RESOLVE && kind <= FLOW_PENDING_PARSER_SCRIPT,
           "a park stated a kind this register does not define — the provenance's asserts name it, so an "
           "unknown kind is a caller this register has no entry for");
    /* A PARSER INSERTS `script` ELEMENTS AND NOTHING ELSE THIS REGISTER PARKS ON. §4.12.1.1 gives the flag to
       the `script` element alone, so the two kinds whose reply is an element's program are the only ones that
       can carry it set — a `fetch()`, a synchronous cross-agent read, a dynamic `import()` and a browser
       algorithm's subresource are made by RUNNING CODE by construction. Asserted here rather than left to the
       call sites, because it is the one thing that could make a caller's `parser_inserted` a lie the grade
       would then report as `observed`. */
    DCHECKF(!parser_inserted || kind == FLOW_PENDING_DOCSCRIPT || kind == FLOW_PENDING_SCRIPT ||
            kind == FLOW_PENDING_PARSER_SCRIPT,
            "a park of kind %d states that a parser inserted the element it is for — HTML §4.12.1.1 gives "
            "the "
            "`parser document` to `script` elements only, and this register's other kinds are parks no "
            "element causes, so this request would be graded `observed` on a flag nothing could have set",
            kind);
    if (path_forced) return PROV_FORCED;
    return parser_inserted ? PROV_OBSERVED : PROV_DERIVED;
}

/* See pending.h. A SWITCH AND NOT A DISJUNCTION, so the list cannot be extended in one place and read in
   another: every kind this register defines has an arm here, and a kind added without one reaches the abort
   rather than the `false` a trailing `else` would have handed it silently. That direction matters, because
   the consumer is a RECORDING step — a new program kind answered `false` here would load an address the @H
   surface never names, which is precisely the silence this predicate was written to end. */
int pending_kind_is_program(int kind)
{
    switch (kind) {
    /* The reply IS more program, at all three: engine.c queues an injected `<script src>`'s body as this
       flow's next script, fills a document script's own row with it, and settles a dynamic `import()`'s
       promise with the SOURCE TEXT the compiler is handed. */
    case FLOW_PENDING_SCRIPT:
    case FLOW_PENDING_DOCSCRIPT:
    case FLOW_PENDING_PARSER_SCRIPT:
    case FLOW_PENDING_MODULE:
        return 1;
    /* And the three that are not. A `fetch()` hands the page a Response; a synchronous cross-document read
       names a REQUEST ID and no address at all; a browser algorithm's subresource fetch hands its reply to
       that algorithm's completion steps, and HTML §4.2.4.3 "Fetching and processing a resource from a link
       element" and HTML §4.8.4.3.5 "Updating the image data" each RECORD their own address at the component
       that composed it, which is why routing them here would be a second door rather than a first. */
    case FLOW_PENDING_RESOLVE:
    case FLOW_PENDING_HOSTREQ:
    case FLOW_PENDING_RESOURCE:
    case FLOW_PENDING_BODY:
        return 0;
    }
    DCHECKF(0, "a park stated a kind this register does not define — the kinds are this file's own "
               "#defines and every one of them has an arm above, so a fourth answer is a kind somebody "
               "added without saying whether its reply becomes a PROGRAM. kind=%d", kind);
    return 0;
}

/* See pending.h. A program park and a data park are equally able to compose an address out of a determined
   witness; what differs is what the reply becomes, which is Fetch §2.2.5's destination and the trusted zone's
   question rather than this one. */
int pending_pinned_compose(int kind, int path_pinned)
{
    DCHECKF(path_pinned == 0 || path_pinned == 1,
            "a park of kind %d stated a determined-witness mark that is neither set nor clear — it comes from "
            "flow_path_pinned, so a third value is a caller that computed it somewhere else", kind);
    return path_pinned;
}

/* See pending.h. The drive mark and the forced mark are separate facts about one path: a drive may stand on
   no forced arm, and a page-called path may stand on one. */
int pending_driven_compose(int kind, int path_driven)
{
    DCHECKF(path_driven == 0 || path_driven == 1,
            "a park of kind %d stated a drive mark that is neither set nor clear — it comes from "
            "flow_path_driven, so a third value is a caller that computed it somewhere else", kind);
    return path_driven;
}

/* Element `i` of an Array this file owns (a register, a header triple, an answer tuple, a copy), written by
   [[DefineOwnProperty]] (ECMA-262 §7.3.6 CreateDataPropertyOrThrow): each is an Array of the page's realm, and a
   [[Set]] at or past its end consults %Array.prototype%, where a page may put a setter. Takes `v`. */
static void pend_list_put(JSValueConst list, uint32_t i, JSValue v)
{
    CHECK(JS_DefinePropertyValueUint32(pend_ctx(), list, i, v, JS_PROP_C_W_E) >= 0, "pending: OOM writing a list");
}

JSValue pending_push(JSValue *reg, int kind, int path_forced, int path_pinned, int path_driven,
                     int parser_inserted, uint64_t work_seq, uint32_t entry)
{
    JSValue e;

    DCHECK(reg != NULL, "a pending entry was pushed onto no register");
    /* THE STAMP IS THE CALLER'S AND 0 IS NOT ONE — solver/flow.c's work clock starts at 1 so that 0 names no
       work item, and PEND_WORK_SEQ inherits that contract whole. An entry pushed without it would order
       AHEAD OF EVERY ROW AND EVERY QUEUED CALLBACK of its flow for ever, which is the exclusion the stamp
       exists to end, so the absence crashes at the constructor rather than being answered by a default. */
    DCHECK(!JS_IsObject(*reg) || !pend_resting(*reg), "an entry was pushed onto an unwritten stub's register");
    DCHECK(work_seq != 0,
           "a reply register entry was pushed with no arrival stamp — 0 is the name no work item answers to, "
           "so this entry would sit above every program row and every queued callback of its flow at every "
           "step for the rest of the flow's life, which is the starvation the stamp was added to end");
    DCHECK(entry != 0, "a reply register entry was pushed with no path ordinal — its answer's arrival would have "
                       "no name for the deadline race to ask about (flow_entry_next mints one from 1)");
    pend_atoms();
    e = JS_NewObjectProto(pend_ctx(), JS_NULL);
    CHECK(!JS_IsException(e), "engine: OOM allocating a pending record — a dropped request parks its flow "
                              "forever on a reply nothing will ever be asked for");
    cow_engine_write_begin();
    if (!JS_IsObject(*reg)) {
        JS_FreeValue(pend_ctx(), *reg);
        /* With its own counts of what blocks its flow present from the array's first instant: a register that
           acquired them lazily would answer the per-opcode hook from a missing property. */
        *reg = pend_register_new();
    }
    /* EVERY FIELD, ALWAYS, AND FROM THE ONE LIST — the fork counts them, so a record short of one is a record
       the fork cannot check. This was a hand-written sequence of `pend_put` calls in this file, which is a
       second list beside PENDING_FIELDS, and it went out of step exactly as a second list does: `scriptEl` was
       added to the table, to the copy and to the census and never here, so every record ever pushed carried
       one field fewer than PEND_FIELD_COUNT for many commits. The check written for that is pend_entry_copy's
       own-property count, and it could not see it — a record is only COPIED at a fork, and the fork that
       reaches an answered synchronous request needs a peer's SECOND answer to be deliverable, which nothing
       could do until the answers began naming their timelines. A latent hole plus an unreachable check reads
       exactly like a healthy subsystem, which is why the default now lives in the table with the field and this
       loop cannot be short of one. */
#define PEND_DEFAULT(id, name, copy, dflt) pend_put(e, PEND_##id, dflt);
    PENDING_FIELDS(PEND_DEFAULT)
#undef PEND_DEFAULT
    /* AND THE RECORD ASSERTS ITS OWN COMPLETENESS WHERE IT IS BORN. pend_entry_copy already makes this claim
       at the clone, and its message names all three sites — "every field is an obligation at the push, at this
       copy and at the free, and this is the copy's half". This is the PUSH's half, and the two are not
       redundant: the clone's fires in whichever subsystem happens to fork first, arbitrarily far from the
       record's construction, while this one names the constructor. A record can still fail it — a path that
       builds an entry by hand, or a field written onto one from outside this file — and the expansion above is
       what makes the ordinary way of failing it impossible. */
    DCHECK(pend_own_count(e) == PEND_FIELD_COUNT,
           "a pending record was born carrying a number of fields PENDING_FIELDS does not name — every field is "
           "an obligation at the push, at the clone and at the census, and a record short of one hands the arm "
           "that reads it `undefined`, which is a real value belonging to the request");
    pend_list_put(*reg, (uint32_t)pend_len(*reg), JS_DupValue(pend_ctx(), e));
    /* …AND THE REGISTER LEARNS THAT ITS FLOW IS NOW BLOCKED, at the ONE site an entry of that kind is born.
       A record is pushed unanswered by construction (PENDING_FIELDS' default column gives `haveValue` JS_FALSE),
       so the push is unconditionally a debt and needs to read nothing back off the record it just built. */
    if (kind == FLOW_PENDING_HOSTREQ) pend_rv_owed_set(*reg, PEND_RV_SYNC, pend_rv_owed(*reg, PEND_RV_SYNC) + 1);
    cow_engine_write_end();
    /* AND THE FRONTIER'S SET LEARNS OF IT AT THE PUSH, WHICH IS BEFORE IT CAN BE SHARED. Tracking is what
       carries the count of registers naming this record, so it has to begin at the ONE moment exactly one
       does — a fork adds the rest. The synchronous request kind is refused: it is keyed by a request id and
       not by a pair (pending.h), so a pair-keyed set has no place to put one and would answer one seam's
       question through the other. A body piece's park has no pair at all (solver/reply_body.h): its source
       answers it, so it is never a member either. */
    pending_index_name(e, true);
    if (kind != FLOW_PENDING_HOSTREQ && kind != FLOW_PENDING_BODY) pending_index_track(e);
    return e;
}

/* WHAT THE FRONTIER'S SET MUST BE TOLD ABOUT A FIELD WRITE, IN ONE PLACE — three fields decide membership and
   the rest decide nothing, so this is a switch and not a call at each of the twenty writes upstairs.
   A RECORD IS BORN WITHOUT ITS IDENTITY. pending_push creates every field at its "nothing yet" and the park
   then states the address and the method one write at a time, so a tracked record has NO PAIR until the second
   of the two arrives; that is the record being built and not a state to default past. It is keyed on the write
   that completes it, and it leaves for good on the write that answers it. */
static void pend_index_sync(JSValueConst e, int field)
{
    JSValue uv, mv;

    /* The header list and the body are in the key by their digests, read at the keying write below, so the
       park writes both before the address and the method. */
    DCHECK((field != PEND_HEADERS && field != PEND_BODY && field != PEND_OCCURRENCE) || !pending_index_keyed(e),
           "a request's header list, body or occurrence was written after the outstanding set was keyed on it — "
           "the key holds them, so the host would be shown one request and handed another's content");
    if (field != PEND_URL && field != PEND_METHOD && field != PEND_MODE && field != PEND_REFERRER_POLICY &&
        field != PEND_REFERRER && field != PEND_HAVE_VALUE && field != PEND_DECLINED) return;
    if (!pending_index_tracked(e)) return;   /* answered, refused, synchronous, or dropped by every register */
    /* A REFUSAL TAKES THE RECORD OUT OF THE SET THE HOST IS LOOKED UP IN, and this arm is asked BEFORE the
       `haveValue` one below because the two pay different counters and only one of them is right for a request
       no reply is coming for.
       WHAT ITS ABSENCE COST, SAID HERE BECAUSE THIS SWITCH IS WHERE IT WAS ABSENT. `declined` was not among the
       fields this function reacts to, so a record the trusted zone had REFUSED stayed a keyed member of its
       pair — and the pair is what `engine_provide` delivers against. The next reply for that address therefore
       filled a record already carrying a refusal, and the flow woke holding both: told the server answered AND
       that nobody asked it, which are opposite directions. It surfaced two seams away, at flow_decline_fork's
       "a request carries BOTH a reply and a refusal", which can say the two raced and cannot say which write
       should never have happened. This is the write that should never have happened, refused at its origin.
       IT LEAVES THE PAIR INDEX AND IT STAYS OUTSTANDING, AND THOSE ARE TWO SETS. This one answers "can the
       host still be asked"; `pend_owed` above answers "is this flow still waiting", and the refused flow IS
       still waiting — parked at the line that asked, owed the failure arm §@S requires. Collapsing them would
       read the flow as FINISHED and tear its whole timeline down, which is why `pending_entry_host_owed` exists and why
       the assert below stands on the field this arm does not touch. */
    if (field == PEND_DECLINED) {
        DCHECK(!pending_get_int(e, PEND_REPLY_ID),
               "a park its path's reply record answers (engine.c's reply_trail_recorded) was refused — the replay "
               "re-makes the recorded request, which the zone answered");
        DCHECK(pending_entry_declined(e),
               "the frontier's outstanding set was told about a `declined` write that is not a REFUSAL — the "
               "field's one writer is engine_decline and it writes the zone's own words, so a write leaving "
               "the record un-refused is a path trying to UN-decline one, and this arm would take the record "
               "out of the set the host is looked up in while every register goes on listing it as refused");
        DCHECK(pending_index_keyed(e),
               "a request carrying no (METHOD, ADDRESS) pair was refused — the host is shown a request only "
               "once its identity is complete, so a refusal of one that was never askable answers a question "
               "this frontier never put, and engine_decline reaches records only through the pair they are "
               "keyed under");
        DCHECK(pend_owed(e),
               "a record was refused while it already carries a reply — `haveValue` says the server answered "
               "and `declined` says nobody asked it, so the flow parked on it would run its failure path over "
               "a body it already holds. engine_decline asserts the same pair at the write it makes; this is "
               "the index's half, at the instant the record would leave the set the reply seam is keyed on");
        {
            JSValue why = pending_get(e, PEND_DECLINED);
            const char *reason = JS_ToCString(pending_ctx(), why);
            int rule;

            CHECK(reason != NULL, "pending: OOM reading a refusal's reason");
            rule = pending_index_decline_rule(reason);
            /* The zone's words are this codebase's, so an unknown rule is a
               contract failure at this edge, never a row of its own. Fatal in every build: the rule indexes the
               census. */
            CHECKF(rule >= 0,
                    "a request was refused for `%s`, which names no rule of pending_index.h's PEND_DECLINE_RULES: "
                    "a refusing party added a signal or a decline family, and the census owes it a row", reason);
            JS_FreeCString(pending_ctx(), reason);
            JS_FreeValue(pending_ctx(), why);
            pending_index_declined(e, rule);
        }
        return;
    }
    if (pending_get_int(e, PEND_HAVE_VALUE)) { pending_index_answered(e); return; }
    /* A park its path's reply record answers (engine.c's reply_trail_recorded) is no request: it is never keyed,
       so the zone is not shown it and the reply door does not count it asked. */
    if (pending_get_int(e, PEND_REPLY_ID)) return;
    /* A REQUEST'S IDENTITY IS WRITTEN ONCE, AT THE PARK, and the set is keyed on it — so a second write of
       either half would leave this index answering for an address that is no longer on the record, and the
       flow parked on the new one would wait for the rest of the session. Asserted here rather than trusted,
       because the write that would break it is an ordinary-looking `pending_set` in some other file. */
    DCHECK(!pending_index_keyed(e),
           "a request's identity (method, mode, referrer policy, referrer or address) was rewritten after the "
           "frontier's outstanding set was keyed on it, so the set would go on offering the old identity to "
           "the host and the reply for the new one would match nothing");
    uv = pending_get(e, PEND_URL);
    mv = pending_get(e, PEND_METHOD);
    if (JS_IsString(uv) && JS_IsString(mv)) {
        /* The mode is the third half of the identity (Fetch §2.2.5's request mode): `pending_park_request`, the
           one writer of the address and the method, writes it before either, so a record whose pair is complete
           and whose mode is not is a writer that bypassed that door. */
        JSValue dv = pending_get(e, PEND_MODE);
        JSValue pv = pending_get(e, PEND_REFERRER_POLICY), rv = pending_get(e, PEND_REFERRER);
        PendRequestKey k;
        char hw[PEND_DIGEST_WORD], bw[PEND_DIGEST_WORD], ow[PEND_OCCURRENCE_WORD];
        int occurrence = (int)pending_get_int(e, PEND_OCCURRENCE);
        DCHECK(JS_IsString(dv) && JS_IsString(pv) && JS_IsString(rv),
               "a request's METHOD and ADDRESS were written with no MODE, REFERRER POLICY or REFERRER on the "
               "record — the outstanding set is keyed on all five because two requests differing in any of "
               "them are two requests, and pending_park_request writes the other three before the pair");
        DCHECKF(occurrence >= 0,
                "a request's METHOD and ADDRESS were written with the occurrence %d — pending_park_request "
                "states it before the pair, and two outstanding requests of one path are two members only "
                "under two occurrences", occurrence);
        k.url = JS_ToCString(pend_ctx(), uv);
        k.method = JS_ToCString(pend_ctx(), mv);
        k.mode = JS_IsString(dv) ? JS_ToCString(pend_ctx(), dv) : NULL;
        k.referrer_policy = JS_IsString(pv) ? JS_ToCString(pend_ctx(), pv) : NULL;
        k.referrer = JS_IsString(rv) ? JS_ToCString(pend_ctx(), rv) : NULL;
        CHECK(k.url && k.method && k.mode && k.referrer_policy && k.referrer,
              "engine: OOM naming an outstanding request");
        pending_request_digests(e, hw, bw);
        pending_index_occurrence_word(occurrence, ow);
        k.headers = hw;
        k.body = bw;
        k.occurrence = ow;
        pending_index_key(e, &k);
        JS_FreeCString(pend_ctx(), k.referrer);
        JS_FreeCString(pend_ctx(), k.referrer_policy);
        JS_FreeValue(pend_ctx(), rv);
        JS_FreeValue(pend_ctx(), pv);
        JS_FreeCString(pend_ctx(), k.mode);
        JS_FreeCString(pend_ctx(), k.method);
        JS_FreeCString(pend_ctx(), k.url);
        JS_FreeValue(pend_ctx(), dv);
    }
    JS_FreeValue(pend_ctx(), mv);
    JS_FreeValue(pend_ctx(), uv);
}

/* THE WRITE ITSELF, WITH NO QUESTION ASKED ABOUT WHICH FIELD IT IS — the two doors below both end here, so a
   field is defined and the frontier's set is told about it in ONE place whichever door was used. */
static void pend_set_field(JSValueConst e, int field, JSValue v)
{
    DCHECK(field >= 0 && field < PEND_FIELD_COUNT, "a pending field was written by an id the record does not have");
    pend_atoms();
    cow_engine_write_begin();
    pend_put(e, field, v);
    cow_engine_write_end();
    /* OUTSIDE THE BRACKET, because the set is not the flow's state and no delta may capture it (pending_index.h
       states the same rule this file's own header states for the register, one step stronger). */
    pend_index_sync(e, field);
}

void pending_set(JSValueConst e, int field, JSValue v)
{
    /* THE ONE WRITE THIS DOOR REFUSES, AND THE REFUSAL IS WHAT KEEPS THE COUNT HONEST. Settling a SYNCHRONOUS
       request changes what `pending_blocked` answers, and that answer is held by the REGISTER — which this
       door does not have and cannot find, because a record carries no way back to the registers naming it.
       So the transition has its own door (pending_answer_rendezvous) that is HANDED the register, and this one
       crashes rather than doing half of it: a synchronous answer written here would settle the entry while
       the count went on saying the flow is blocked, and the pick would skip that flow for the rest of the
       session with nothing anywhere to say so. */
    DCHECK(field != PEND_HAVE_VALUE || pending_get_int(e, PEND_KIND) != FLOW_PENDING_HOSTREQ,
           "a SYNCHRONOUS host request was answered through the generic field door — the register holds the "
           "count that decides whether its flow is blocked and this door has only the record, so the entry "
           "would be settled while the flow went on reading as blocked and was skipped at every pick. Write it "
           "through pending_answer_rendezvous, which is handed the register");
    pend_set_field(e, field, v);
}

void pending_set_int(JSValueConst e, int field, int64_t v)
{
    DCHECKF(v >= -(INT64_C(1) << 53) && v <= (INT64_C(1) << 53),
            "pending field %d was handed %lld, which a Number does not hold exactly, so pending_get_int would read "
            "back another integer; split it into fields that fit", field, (long long)v);
    pending_set(e, field, JS_NewInt64(pend_ctx(), v));
}

void pending_answer_rendezvous(JSValueConst reg, JSValueConst e)
{
    int owed;

    DCHECK(pending_get_int(e, PEND_KIND) == FLOW_PENDING_HOSTREQ,
           "a record that is not a synchronous host request was answered through the synchronous door — this "
           "door takes one off the register's count of unanswered synchronous requests, so a record of any "
           "other kind would spend a debt nothing put there and leave a genuinely blocked flow reading as "
           "runnable, which is the busy spin engine_host_request asserts against at the ask");
    DCHECK(!pending_get_int(e, PEND_HAVE_VALUE),
           "a synchronous request that already carries an answer was answered again — the first answer took "
           "this register's count down, so a second takes it down for an entry that is no longer on it");
#if APICLIENT_DEV
    DCHECK(pend_slot_of(reg, e) >= 0,
           "a synchronous answer was written through a register that does not hold the record — the register "
           "is the half of this transition the record cannot state, so it is CARRIED here and checked here. A "
           "wrong one settles the entry while the flow actually parked on it keeps its count, and that flow is "
           "then skipped at every pick for the rest of the session");
#endif
    /* An async rendezvous is on the second count (pending_mark_async moved it there). */
    if (pending_get_int(e, PEND_ASYNC)) {
        owed = pend_rv_owed(reg, PEND_RV_ASYNC);
        DCHECK(owed > 0, "a register was told one of its async rendezvous has been answered while it counts none "
                         "outstanding — pending_mark_async raised the count this lowers");
        pend_set_field(e, PEND_HAVE_VALUE, JS_TRUE);
        pend_rv_owed_set(reg, PEND_RV_ASYNC, owed - 1);
        return;
    }
    owed = pend_rv_owed(reg, PEND_RV_SYNC);
    DCHECK(owed > 0,
           "a register was told one of its synchronous requests has been answered while it counts none "
           "outstanding — the count is raised at the push of every entry of that kind and lowered only here "
           "and at the removal of an unanswered one, so this is one transition that reached the register twice");
    pend_set_field(e, PEND_HAVE_VALUE, JS_TRUE);
    pend_rv_owed_set(reg, PEND_RV_SYNC, owed - 1);
}

void pending_answer_rendezvous_named(JSValueConst reg, JSValueConst e)
{
    int owed = pend_rv_owed(reg, PEND_RV_ASYNC);

    DCHECK(pending_get_int(e, PEND_KIND) == FLOW_PENDING_HOSTREQ && pending_get_int(e, PEND_ASYNC) &&
               pending_get_int(e, PEND_HAVE_VALUE),
           "a second register was settled on a record that is not an answered asynchronous rendezvous — only a "
           "network send in parallel is shared by a fork, and its first register's answer writes `haveValue`");
#if APICLIENT_DEV
    DCHECK(pend_slot_of(reg, e) >= 0, "a shared send's answer was settled on a register that does not hold it");
#endif
    DCHECK(owed > 0, "a register naming a shared send counts no async rendezvous owed — the fork copied the count "
                     "with the entry");
    pend_rv_owed_set(reg, PEND_RV_ASYNC, owed - 1);
}

void pending_mark_async(JSValueConst reg, JSValueConst e)
{
    int owed = pend_rv_owed(reg, PEND_RV_SYNC);

    DCHECK(pending_get_int(e, PEND_KIND) == FLOW_PENDING_HOSTREQ && !pending_get_int(e, PEND_HAVE_VALUE) &&
           !pending_get_int(e, PEND_ASYNC),
           "a record that is not an unanswered blocking host rendezvous was made async — the push counts every "
           "rendezvous as blocking, and this gives back exactly that one count");
#if APICLIENT_DEV
    DCHECK(pend_slot_of(reg, e) >= 0, "a rendezvous was made async through a register that does not hold it");
#endif
    DCHECK(owed > 0, "a rendezvous was made async on a register that counts no blocking rendezvous — its push "
                     "raised the count this gives back");
    pend_set_field(e, PEND_ASYNC, JS_TRUE);
    pend_rv_owed_set(reg, PEND_RV_SYNC, owed - 1);
    pend_rv_owed_set(reg, PEND_RV_ASYNC, pend_rv_owed(reg, PEND_RV_ASYNC) + 1);
}

void pending_set_bytes(JSValueConst e, int field, const void *p, size_t n)
{
    JSValue b = JS_NewArrayBufferCopy(pend_ctx(), (const uint8_t *)p, n);
    CHECK(!JS_IsException(b), "engine: OOM recording a pending request's body");
    pending_set(e, field, b);
}

/* Writes `digest` as lowercase hex into `word`. */
static void pend_digest_word(const uint8_t digest[32], char word[PEND_DIGEST_WORD])
{
    static const char hex[] = "0123456789abcdef";

    for (int i = 0; i < 32; i++) {
        word[2 * i] = hex[digest[i] >> 4];
        word[2 * i + 1] = hex[digest[i] & 15];
    }
    word[64] = 0;
}

void pending_request_digests(JSValueConst e, char headers[PEND_DIGEST_WORD], char body[PEND_DIGEST_WORD])
{
    JSContext *ctx = pend_ctx();
    JSValue hl = pending_get(e, PEND_HEADERS), bv = pending_get(e, PEND_BODY);
    int n = pend_len(hl);
    uint8_t digest[32];
    SecureHash h;

    strcpy(headers, "-");
    strcpy(body, "-");
    if (n > 0) {
        /* Fetch §2.2.2 "Headers": a name is a token and a value holds no newline, so `name:value\nclass\n` per
           header, in list order, spells one list only. The class is in the key, so lists that differ only in
           what a value's bytes are are two requests, each judged as itself. */
        secure_hash_init(&h, SECURE_HASH_SHA256);
        for (int i = 0; i < n; i++) {
            JSValue pair = JS_GetPropertyUint32(ctx, hl, (uint32_t)i);
            JSValue nv = JS_GetPropertyUint32(ctx, pair, 0), vv = JS_GetPropertyUint32(ctx, pair, 1);
            JSValue cv = JS_GetPropertyUint32(ctx, pair, 2);
            size_t nl = 0, vl = 0, cl = 0;
            const char *nm = JS_ToCStringLen(ctx, &nl, nv), *val = JS_ToCStringLen(ctx, &vl, vv);
            const char *cls = JS_ToCStringLen(ctx, &cl, cv);

            CHECK(nm != NULL && val != NULL && cls != NULL, "engine: OOM reading a parked request's header");
            DCHECK(JS_IsString(cv) && cl > 0, "a parked request's header states no class for its value — "
                                              "pending_list_add_header writes one per entry");
            DCHECK(!memchr(nm, ':', nl) && !memchr(nm, '\n', nl) && !memchr(val, '\n', vl),
                   "a parked request's header name holds a colon or a newline, or its value a newline — Fetch "
                   "§2.2.2 Headers admits neither, and the key's spelling of the list relies on it");
            secure_hash_update(&h, (const uint8_t *)nm, nl);
            secure_hash_update(&h, (const uint8_t *)":", 1);
            secure_hash_update(&h, (const uint8_t *)val, vl);
            secure_hash_update(&h, (const uint8_t *)"\n", 1);
            secure_hash_update(&h, (const uint8_t *)cls, cl);
            secure_hash_update(&h, (const uint8_t *)"\n", 1);
            JS_FreeCString(ctx, nm);
            JS_FreeCString(ctx, val);
            JS_FreeCString(ctx, cls);
            JS_FreeValue(ctx, nv);
            JS_FreeValue(ctx, vv);
            JS_FreeValue(ctx, cv);
            JS_FreeValue(ctx, pair);
        }
        secure_hash_finish(&h, digest, sizeof digest);
        pend_digest_word(digest, headers);
    }
    if (!JS_IsNull(bv)) {
        size_t bn = 0;
        const uint8_t *bp = JS_GetArrayBuffer(ctx, &bn, bv);

        DCHECK(JS_IsObject(bv), "a parked request's body is neither null nor bytes — pending_set_bytes writes "
                                "an ArrayBuffer");
        /* An empty body is a body: its buffer may hold no storage, and the digest reads none. */
        secure_hash_init(&h, SECURE_HASH_SHA256);
        if (bp != NULL && bn > 0) secure_hash_update(&h, bp, bn);
        secure_hash_finish(&h, digest, sizeof digest);
        pend_digest_word(digest, body);
    }
    JS_FreeValue(ctx, bv);
    JS_FreeValue(ctx, hl);
}

int pending_list_len(JSValueConst list)
{
    return pend_len(list);
}

JSValue pending_list_new(void)
{
    JSValue a = JS_NewArray(pend_ctx());
    CHECK(!JS_IsException(a), "engine: OOM allocating a pending request's header list");
    return a;
}

void pending_list_add_header(JSValueConst list, const char *name, const char *value, const char *cls)
{
    JSValue pair = JS_NewArray(pend_ctx());
    CHECK(!JS_IsException(pair), "engine: OOM allocating a pending request's header");
    cow_engine_write_begin();
    pend_list_put(pair, 0, JS_NewString(pend_ctx(), name));
    pend_list_put(pair, 1, JS_NewString(pend_ctx(), value));
    pend_list_put(pair, 2, JS_NewString(pend_ctx(), cls));
    pend_list_put(list, (uint32_t)pend_len(list), pair);
    cow_engine_write_end();
}

/* ---- the answers beyond the first ---------------------------------------------------------------------------
   See PEND_EXTRA in pending.h. They are TUPLES in the same shape the header list uses, deliberately:
   pend_list_fork below copies a tuple list by its ARITY, so the field a fork must give each arm its own
   container of needs no second copier — and a second copier is exactly where a container that must diverge
   quietly stays shared. */

void pending_extra_add(JSValueConst e, int completion, JSValue value, const char *world, const char *marks,
                       int64_t at)
{
    JSValue list, pair;

    /* THE TIMELINE IS NOT OPTIONAL ON A SECOND ANSWER. A second answer EXISTS only because the peer has more
       than one timeline, so an unnamed one is the answer of a document whose state is its flows with the flow
       left out — and the arm forked over it could then never say which of the peer's timelines it is in. */
    DCHECK(world != NULL && *world,
           "a peer's further answer was recorded without the timeline that computed it — a second answer is a "
           "second timeline by definition, so one that names none cannot be told from the first answer arriving "
           "twice, and the arm forked over it would belong to no timeline of the answering document");
    DCHECK(marks != NULL && *marks, "a peer's further answer was recorded without its timeline's marks — the arm "
                                    "forked over it would take the answer and none of the path it rests on");
    DCHECKF(at >= 0, "a peer's further answer was recorded at point %lld — engine_host_answer refuses a negative "
                     "clock", (long long)at);
    pend_atoms();
    list = pend_own(e, g_field[PEND_EXTRA]);
    cow_engine_write_begin();
    if (!JS_IsObject(list)) {
        JS_FreeValue(pend_ctx(), list);
        list = JS_NewArray(pend_ctx());
        CHECK(!JS_IsException(list),
              "engine: OOM recording a peer timeline's answer — a dropped one is a whole timeline of the "
              "answering document that the asking flow will never fork an arm for, and nothing says so");
        pend_put(e, PEND_EXTRA, JS_DupValue(pend_ctx(), list));
    }
    pair = JS_NewArray(pend_ctx());
    CHECK(!JS_IsException(pair), "engine: OOM recording a peer timeline's answer");
    /* THE TYPE AND THE VALUE ARE ONE WRITE, the same rule PEND_COMPLETION keeps beside PEND_VALUE: a peer
       answers by RUNNING A PROGRAM and a program that threw completed just as truly as one that returned. */
    pend_list_put(pair, 0, JS_NewInt32(pend_ctx(), completion));
    pend_list_put(pair, 1, value);
    /* …AND SO IS THE TIMELINE, for the same reason and in the same bracket. */
    pend_list_put(pair, 2, JS_NewString(pend_ctx(), world));
    pend_list_put(pair, 3, JS_NewString(pend_ctx(), marks));
    pend_list_put(pair, 4, JS_NewInt64(pend_ctx(), at));
    pend_list_put(list, (uint32_t)pend_len(list), pair);
    cow_engine_write_end();
    JS_FreeValue(pend_ctx(), list);
}

JSValue pending_answer_standby(JSValueConst reg, int i)
{
    JSValue src = pending_entry(reg, i), dst;
    int owed;

    DCHECK(pending_get_int(src, PEND_KIND) == FLOW_PENDING_HOSTREQ && pending_get_int(src, PEND_HAVE_VALUE) &&
           !pending_get_int(src, PEND_ANSWER_FIXED) && !pending_get_int(src, PEND_ANSWER_EXHAUSTED) &&
           !pending_get_int(src, PEND_ASYNC),
           "a standby was made from an entry that is not an answered blocking peer request awaiting further "
           "answers — an async rendezvous is a zone fetch, answered once");
    JS_FreeValue(pend_ctx(), src);
    dst = pending_unshare(reg, i);
    pend_set_field(dst, PEND_VALUE, JS_UNDEFINED);
    pend_set_field(dst, PEND_COMPLETION, JS_UNDEFINED);
    pend_set_field(dst, PEND_ANSWER_WORLD, JS_NULL);
    pend_set_field(dst, PEND_ANSWER_MARKS, JS_NULL);
    pend_set_field(dst, PEND_ANSWER_AT, JS_NULL);
    pend_set_field(dst, PEND_EXTRA, JS_NULL);
    pend_set_field(dst, PEND_ANSWER_STANDBY, JS_TRUE);
    pend_set_field(dst, PEND_STANDBY_LEFT, JS_FALSE);
    /* Unanswered again, so the register counts it: the transition pending_answer_rendezvous takes back down. */
    owed = pend_rv_owed(reg, PEND_RV_SYNC);
    pend_set_field(dst, PEND_HAVE_VALUE, JS_FALSE);
    pend_rv_owed_set(reg, PEND_RV_SYNC, owed + 1);
    return dst;
}

/* HAS THIS PEER TIMELINE ALREADY ANSWERED — the first answer's own world and then every triple. Read-only and
   allocation-free apart from the string compare, because engine_host_answer asks it on the delivery path of
   every cross-instance answer there is. */
int pending_answer_world_seen(JSValueConst e, const char *world)
{
    JSValue w, list;
    int seen = 0, i, n;

    DCHECK(world != NULL && *world, "a request was asked whether an UNNAMED timeline had answered it — the "
                                    "question is only meaningful about a named one");
    pend_atoms();
    w = pend_own(e, g_field[PEND_ANSWER_WORLD]);
    if (JS_IsString(w)) {
        const char *s = JS_ToCString(pend_ctx(), w);
        CHECK(s != NULL, "engine: OOM reading the timeline that answered a cross-instance request");
        seen = !strcmp(s, world);
        JS_FreeCString(pend_ctx(), s);
    }
    JS_FreeValue(pend_ctx(), w);
    if (seen) return 1;
    list = pend_own(e, g_field[PEND_EXTRA]);
    n = JS_IsObject(list) ? pend_len(list) : 0;
    for (i = 0; i < n && !seen; i++) {
        JSValue tuple = JS_GetPropertyUint32(pend_ctx(), list, (uint32_t)i);
        JSValue tw = JS_GetPropertyUint32(pend_ctx(), tuple, 2);
        const char *s;
        DCHECK(JS_IsString(tw), "a recorded peer answer carries no timeline — the completion, the value and the "
                                "world are one write, so a triple missing the third was written by something "
                                "that does not share this record's shape");
        s = JS_ToCString(pend_ctx(), tw);
        CHECK(s != NULL, "engine: OOM reading the timeline that answered a cross-instance request");
        seen = !strcmp(s, world);
        JS_FreeCString(pend_ctx(), s);
        JS_FreeValue(pend_ctx(), tw);
        JS_FreeValue(pend_ctx(), tuple);
    }
    JS_FreeValue(pend_ctx(), list);
    return seen;
}

int pending_extra_count(JSValueConst e)
{
    JSValue list;
    int n;

    pend_atoms();
    list = pend_own(e, g_field[PEND_EXTRA]);
    n = JS_IsObject(list) ? pend_len(list) : 0;
    JS_FreeValue(pend_ctx(), list);
    return n;
}

int pending_extra_pop(JSValueConst e, JSValue *pvalue, JSValue *pworld, JSValue *pmarks, int64_t *pat)
{
    JSValue list, pair, c, av;
    int n;
    int32_t completion = 0;

    DCHECK(pvalue != NULL, "a peer timeline's answer was taken with nowhere to put its value — the arm forked "
                           "over it would resume the same frame with the FIRST answer, which is the timeline "
                           "its parent is already exploring");
    DCHECK(pworld != NULL, "a peer timeline's answer was taken with nowhere to put the TIMELINE that computed "
                           "it — the arm forked over it would then be an arm of no timeline, and a later "
                           "operation from it could not be addressed to the peer flow whose answer it holds");
    pend_atoms();
    list = pend_own(e, g_field[PEND_EXTRA]);
    DCHECK(JS_IsObject(list), "an answer beyond the first was taken from a request that has none recorded");
    n = pend_len(list);
    DCHECK(n > 0, "an answer beyond the first was taken from an empty list — the list is dropped the moment it "
                  "empties, so a zero-length one is a container this file did not build");
    /* THE LAST, because these are ALTERNATIVES and not a queue: two answers to one question are two peer
       timelines, and neither is before the other. Taking from the end is what keeps the drop O(1). */
    pair = JS_GetPropertyUint32(pend_ctx(), list, (uint32_t)(n - 1));
    c = JS_GetPropertyUint32(pend_ctx(), pair, 0);
    DCHECK(JS_IsNumber(c), "a recorded peer answer carries no completion type — the type and the value are one "
                           "write, so a pair without one would deliver a peer's THROW to the arm as a value");
    JS_ToInt32(pend_ctx(), &completion, c);
    JS_FreeValue(pend_ctx(), c);
    *pvalue = JS_GetPropertyUint32(pend_ctx(), pair, 1);
    *pworld = JS_GetPropertyUint32(pend_ctx(), pair, 2);
    DCHECK(pmarks != NULL, "a peer timeline's answer was taken with nowhere to put that timeline's marks");
    *pmarks = JS_GetPropertyUint32(pend_ctx(), pair, 3);
    DCHECK(JS_IsString(*pmarks), "a recorded peer answer carries no marks — pending_extra_add writes them with "
                                 "the world");
    DCHECK(JS_IsString(*pworld),
           "a recorded peer answer carries no timeline — the completion, the value and the world are one write "
           "(pending_extra_add), so a triple missing the third is a record written outside this file");
    DCHECK(pat != NULL, "a peer timeline's answer was taken with nowhere to put that timeline's point");
    av = JS_GetPropertyUint32(pend_ctx(), pair, 4);
    DCHECK(JS_IsNumber(av), "a recorded peer answer carries no point — pending_extra_add writes it with the world");
    CHECK(JS_ToInt64(pend_ctx(), pat, av) == 0, "engine: a recorded peer answer's point could not be read");
    JS_FreeValue(pend_ctx(), av);
    JS_FreeValue(pend_ctx(), pair);
    cow_engine_write_begin();
    JS_SetProperty(pend_ctx(), list, g_len_atom, JS_NewInt32(pend_ctx(), n - 1));
    /* AND AN EMPTY LIST IS NOT A LIST — the same statement pending_remove makes about an empty register, for
       the same reason: `extra` is read on every step of every flow that ever parked on anything, so its answer
       for the overwhelmingly common case has to be a tag test rather than a shape lookup for `length`. */
    if (n == 1) pend_put(e, PEND_EXTRA, JS_NULL);
    cow_engine_write_end();
    JS_FreeValue(pend_ctx(), list);
    return (int)completion;
}

void pending_remove(JSValue *reg, int i)
{
    int n = pend_len(*reg);
    JSValue gone;
    DCHECK(i >= 0 && i < n, "a pending entry was removed by an index its register does not hold");
    pend_atoms();
    /* ONE FEWER REGISTER NAMES THIS RECORD, said BEFORE the slot is overwritten — after the swap-remove below
       the entry at `i` is a different record and this register's naming of the removed one is unrecoverable. */
    gone = pending_entry(*reg, i);
    /* …AND SO IS THE COUNT OF WHAT BLOCKS THIS FLOW, read off the record BEFORE the swap for the same reason
       the naming is given back before it: after the swap the slot holds a different record and what left is
       unrecoverable. An UNANSWERED one only — an answered synchronous rendezvous was already taken off the
       count by pending_answer_rendezvous, and engine_host_take removes exactly those. The other path here is
       engine_host_terminate, which withdraws a rendezvous the host will never answer: that IS an unanswered
       one leaving, and it is the reason this cannot be folded into the answer door. */
    if (pending_get_int(gone, PEND_KIND) == FLOW_PENDING_HOSTREQ && pend_owed(gone)) {
        int cls = pending_get_int(gone, PEND_ASYNC) ? PEND_RV_ASYNC : PEND_RV_SYNC;
        pend_rv_owed_set(*reg, cls, pend_rv_owed(*reg, cls) - 1);
    }
    pend_unname(gone, !pend_resting(*reg));
    JS_FreeValue(pend_ctx(), gone);
    cow_engine_write_begin();
    if (i != n - 1)
        pend_list_put(*reg, (uint32_t)i,
                             JS_GetPropertyUint32(pend_ctx(), *reg, (uint32_t)(n - 1)));
    JS_SetProperty(pend_ctx(), *reg, g_len_atom, JS_NewInt32(pend_ctx(), n - 1));
    cow_engine_write_end();
    /* A REGISTER WITH NOTHING IN IT IS NOT A REGISTER, and that is a HOT-PATH statement rather than tidiness.
       flow_blocked is asked at every suspend point the interpreter offers, and its answer for a flow that owes
       nothing has to be a TAG TEST — the C list answered it with `npend == 0`. Left as an empty Array it would
       be a property lookup instead, and four dom/ranges tests crossed the gate's 60s CPU budget on exactly that
       difference. (The lookup it names used to be `length`; `pending_blocked` reads the register's own count of
       the synchronous requests it is owed now, which is the same one property read on the same object, so the
       measurement stands and only the slot's name has changed.) */
    if (n == 1) pending_free(pend_ctx(), reg);
}

static void pend_register_free(JSContext *ctx, JSValue *reg, bool to_bytes)
{
    const bool reads = !JS_IsObject(*reg) || !pend_resting(*reg);
    /* The namings go back before the register does, which is the half the index cannot derive: a flow sold to
       the cold tier or retired is released while still owed replies, and the index keeps an unkeyed record
       only while a register names it. A keyed request stays with the zone until its answer
       (pending_index_unname). A record several arms share survives here on their namings, which is why this is
       a count and not a delete. */
    int n = pend_len(*reg), i;
#if APICLIENT_DEV
    /* THE COUNT AUDITED AGAINST THE ENTRIES, AT A SITE THAT ALREADY WALKS THEM. This and the fork below are
       the two places the whole register is read anyway, so the second representation `pending_blocked` reads
       is checked against the thing it represents for free — every release of a register, and every fork. A
       drift caught here names the register whose count went wrong; a drift never caught is a flow silently in
       or out of the pick, which is §scheduler's razor. */
    DCHECK(pend_rv_owed(*reg, PEND_RV_ASYNC) == pend_rv_owed_walk(*reg, PEND_RV_ASYNC),
           "a register's count of the async rendezvous it is owed disagrees with its own entries at the release");
    DCHECK(pend_rv_owed(*reg, PEND_RV_SYNC) == pend_rv_owed_walk(*reg, PEND_RV_SYNC),
           "a register's count of the synchronous requests it is owed disagrees with its own entries at the "
           "release — the count is what the per-opcode preempt hook decides blockedness on, so a flow has been "
           "spinning on an answer that had arrived, or skipped at every pick for an answer it already had");
    DCHECK(!JS_IsObject(*reg) || (pend_rv_owed(*reg, PEND_RV_SYNC) + pend_rv_owed(*reg, PEND_RV_ASYNC) > 0) ==
                                     (pend_rv_at(*reg) >= 0),
           "a register's membership of the owed set disagrees with its counts at the release");
#endif
    /* Out of the owed set before the array goes, since the set borrows it: a register sold to the cold tier is
       released while still owed. */
    if (JS_IsObject(*reg) && pend_rv_at(*reg) >= 0) pend_rv_leave(*reg, pend_rv_at(*reg));
    for (i = 0; i < n; i++) {
        JSValue e = pending_entry(*reg, i);

        /* A written member's bytes take the register's place as a reader once they are settled, so nothing is
           stripped between. */
        if (to_bytes) (void)pending_index_unname(e, reads);
        else pend_unname(e, reads);
        JS_FreeValue(ctx, e);
    }
    JS_FreeValue(ctx, *reg);
    *reg = JS_UNDEFINED;
}

void pending_free(JSContext *ctx, JSValue *reg) { pend_register_free(ctx, reg, false); }
void pending_free_to_bytes(JSContext *ctx, JSValue *reg) { pend_register_free(ctx, reg, true); }

void pending_bytes_name(const JSFlowGraph *g)
{
    const void *const *objs;
    const uint32_t n = JS_FlowGraphNamedObjects(g, &objs);

    for (uint32_t i = 0; i < n; i++) {
        JSValueConst rec = JS_MKPTR(JS_TAG_OBJECT, (void *)objs[i]);

        if (pending_index_named(rec)) pending_index_name(rec, true);
    }
}

void pending_bytes_unname(const JSFlowGraph *g)
{
    const void *const *objs;
    const uint32_t n = JS_FlowGraphNamedObjects(g, &objs);

    for (uint32_t i = 0; i < n; i++) {
        JSValueConst rec = JS_MKPTR(JS_TAG_OBJECT, (void *)objs[i]);

        if (pending_index_named(rec)) pend_unname(rec, true);
    }
}

#if APICLIENT_DEV
void pending_audit_register(JSValueConst reg)
{
    for (int i = 0, n = JS_IsObject(reg) ? pend_len(reg) : 0; i < n; i++) {
        JSValue e = pending_entry(reg, i);

        pending_index_audit_count(e, !pend_resting(reg));
        JS_FreeValue(pend_ctx(), e);
    }
}

void pending_audit_bytes(const JSFlowGraph *g)
{
    const void *const *objs;
    const uint32_t n = JS_FlowGraphNamedObjects(g, &objs);

    for (uint32_t i = 0; i < n; i++) {
        JSValueConst rec = JS_MKPTR(JS_TAG_OBJECT, (void *)objs[i]);

        if (pending_index_named(rec)) pending_index_audit_count(rec, true);
    }
}
#endif

/* ---- the fork's copy --------------------------------------------------------------------------------------- */

/* HOW MANY OWN PROPERTIES A RECORD CARRIES — the clone's own check. A record with more fields than the copy
   table names is a field the sibling would not inherit; one with fewer is a record some path built by hand
   instead of through pending_push. It allocates and frees, which a DCHECK condition may do because the
   condition is compiled out ENTIRELY in release — this never runs there. */
static int pend_own_count(JSValueConst e)
{
    JSPropertyEnum *tab = NULL;
    uint32_t n = 0;
    if (JS_GetOwnPropertyNames(pend_ctx(), &tab, &n, e, JS_GPN_STRING_MASK | JS_GPN_ENUM_ONLY) < 0) return -1;
    JS_FreePropertyEnum(pend_ctx(), tab, n);
    return (int)n;
}

/* A [name, value] LIST, copied so each arm owns its own. The leaves are SHARED: a JS string is immutable, so a
   reference is the whole copy — which is the difference between this fork and the strdup'd one it replaces. */
static JSValue pend_list_fork(JSValueConst src)
{
    JSValue out;
    int n, i;
    if (!JS_IsObject(src)) return JS_DupValue(pend_ctx(), src);
    n = pend_len(src);
    out = JS_NewArray(pend_ctx());
    CHECK(!JS_IsException(out), "engine: OOM inheriting a pending request's header list at a fork");
    cow_engine_write_begin();
    /* BY THE TUPLE'S OWN ARITY, and this used to copy exactly two elements. Two lists go through here and they
       are not the same width — a header is [name, value] and a peer's further answer is [completion, value,
       world] — so a hardcoded pair SILENTLY TRUNCATED the wider one at a fork: the arm inherited an answer with
       no timeline on it, which is the one thing that makes a second answer indistinguishable from a duplicate.
       Reading the length is what makes the shape the LIST's business rather than this copier's, which is the
       same reason pending.h says a field added there is inherited by default. */
    for (i = 0; i < n; i++) {
        JSValue tuple = JS_GetPropertyUint32(pend_ctx(), src, (uint32_t)i);
        JSValue cp = JS_NewArray(pend_ctx());
        int w = pend_len(tuple), j;
        CHECK(!JS_IsException(cp), "engine: OOM inheriting a pending request's tuple at a fork");
        DCHECK(w > 0, "a pending record's list holds an EMPTY tuple — every list this file builds writes its "
                      "elements in the bracket that appends the tuple, so a zero-width one is a container "
                      "something outside this file has written to");
        for (j = 0; j < w; j++)
            pend_list_put(cp, (uint32_t)j, JS_GetPropertyUint32(pend_ctx(), tuple, (uint32_t)j));
        pend_list_put(out, (uint32_t)i, cp);
        JS_FreeValue(pend_ctx(), tuple);
    }
    cow_engine_write_end();
    return out;
}

/* ONE RECORD, COPIED. Used where an arm must hold a field the other arm may not see — which is exactly one
   field and exactly one kind, the unanswered synchronous request's rendezvous id. */
static JSValue pend_entry_copy(JSValueConst src)
{
    JSValue dst;
    int f;

    /* The field names, HERE and not left to a caller's DCHECK to have interned them — a condition compiled out
       in release is not an initialisation. */
    pend_atoms();
    dst = JS_NewObjectProto(pend_ctx(), JS_NULL);

    CHECK(!JS_IsException(dst), "engine: OOM copying a pending record");
    DCHECK(pend_own_count(src) == PEND_FIELD_COUNT,
           "a pending record carries a field PENDING_FIELDS does not name — the copy would leave it behind, "
           "and the arm that reads it would see `undefined`, which is a real value belonging to the request; "
           "every field is an obligation at the push, at this copy and at the free, and this is the copy's half");
    cow_engine_write_begin();
    for (f = 0; f < PEND_FIELD_COUNT; f++) {
        JSValue v = pend_own(src, g_field[f]);
        if (PEND_COPY_MODE[f] == PEND_STRUCT) {
            JSValue c = pend_list_fork(v);
            JS_FreeValue(pend_ctx(), v);
            v = c;
        }
        pend_put(dst, f, v);
    }
    cow_engine_write_end();
    return dst;
}

/* THE SIBLING'S REGISTER SHARES THE PARENT'S RECORDS, and copies only the ARRAY that names them.
 *
 * A record is IMMUTABLE from the moment it is pushed, with one exception: the ANSWER (`value`/`haveValue`),
 * which every arm waiting on that request genuinely observes — engine_provide already filled EVERY copy that
 * named the URL, and the resolve capability was already shared between the arms (its already_resolved latch
 * and the promise's settlement are per-flow state the COW delta captures, which is what lets both arms settle
 * one capability). So two arms holding one record see exactly what two arms holding two identical copies saw,
 * and the fork stops paying for the duplicate: on the minimal fixture the boot flow's eight parked fetches
 * were being re-materialised into 112484 records across 14062 forks.
 * The register itself is still per-flow and must be: each arm removes an entry when IT delivers, and the host
 * walks every flow's register from outside any flow's delta. */
JSValue pending_fork(JSValueConst reg)
{
    JSValue out;
    int n, i;

    if (!JS_IsObject(reg)) return JS_UNDEFINED;   /* the flow never parked on anything: nothing to inherit */
    pend_atoms();
    n = pend_len(reg);
#if APICLIENT_DEV
    /* THE PARENT'S COUNT AUDITED AGAINST ITS ENTRIES — the fork's half of the pair pending_free holds, and the
       reason the audit is at these two sites and at no third: both already walk the whole register, so the
       check adds nothing to any path, and between them they cover every register that is ever released and
       every one that is ever inherited. */
    DCHECK(pend_rv_owed(reg, PEND_RV_ASYNC) == pend_rv_owed_walk(reg, PEND_RV_ASYNC),
           "a register's count of the async rendezvous it is owed disagrees with its own entries at a fork");
    DCHECK(pend_rv_owed(reg, PEND_RV_SYNC) == pend_rv_owed_walk(reg, PEND_RV_SYNC),
           "a register's count of the synchronous requests it is owed disagrees with its own entries at a fork "
           "— the sibling inherits that count, so a wrong one is about to be copied into a second flow and "
           "both will be blocked or runnable on a number neither of their registers supports");
    DCHECK((pend_rv_owed(reg, PEND_RV_SYNC) + pend_rv_owed(reg, PEND_RV_ASYNC) > 0) == (pend_rv_at(reg) >= 0),
           "a register's membership of the owed set disagrees with its counts at a fork");
#endif
    DCHECK(!pend_resting(reg), "an arm was forked off an unwritten stub's register");
    out = pend_register_new();
    cow_engine_write_begin();
    /* THE COUNT IS INHERITED WHOLE, and O(1) rather than recounted, because the sibling's register names the
       SAME records in the same states at this instant — the arm has not run. What follows in
       engine_sibling_assemble does not move it either: it unshares each unanswered cross-agent operation and
       mints a fresh rendezvous id, and a field-identical copy of an unanswered request is still an unanswered
       request; an unanswered network send stays shared. The audit above is what makes copying a number safe rather than a hope. */
    pend_rv_owed_set(out, PEND_RV_SYNC, pend_rv_owed(reg, PEND_RV_SYNC));
    pend_rv_owed_set(out, PEND_RV_ASYNC, pend_rv_owed(reg, PEND_RV_ASYNC));
    for (i = 0; i < n; i++) {
        JSValue e = pending_entry(reg, i);
        /* A SECOND REGISTER NAMES THIS RECORD FROM HERE ON, and the frontier's set counts registers rather than
           records for exactly this: ONE record is one member of the outstanding set however many arms hold it
           (pending_index.h), so the fork adds no request to the host's list and takes none away — it adds a
           naming, and the record leaves the set only when the last of them is given back. */
        pending_index_name(e, true);
        pend_list_put(out, (uint32_t)i, e);
    }
    {
        /* The arm's arrival bound is a premise of the path the sibling stands on too. */
        JSValue b = JS_GetProperty(pend_ctx(), reg, g_arrival_by_atom);

        if (JS_IsArray(b))
            CHECK(JS_DefinePropertyValue(pend_ctx(), out, g_arrival_by_atom, b, JS_PROP_C_W_E) >= 0,
                  "engine: a forked register's arrival bound could not be defined");
        else
            JS_FreeValue(pend_ctx(), b);
        b = JS_GetProperty(pend_ctx(), reg, g_arrival_order_atom);
        if (JS_IsArray(b))
            CHECK(JS_DefinePropertyValue(pend_ctx(), out, g_arrival_order_atom, b, JS_PROP_C_W_E) >= 0,
                  "engine: a forked register's arrival order could not be defined");
        else
            JS_FreeValue(pend_ctx(), b);
    }
    cow_engine_write_end();
    return out;
}

JSValue pending_stand_ins(JSValueConst reg)
{
    static const int strip[] = { PEND_RESOLVE, PEND_SCRIPT_EL, PEND_ADDRESS_VALUE, PEND_ADDRESS_URL };
    JSValue out = JS_UNDEFINED;
    int n, i, k = 0;

    if (!JS_IsObject(reg)) return JS_UNDEFINED;
    pend_atoms();
    n = pend_len(reg);
    for (i = 0; i < n; i++) {
        JSValue e = pending_entry(reg, i), c;

        if (!pending_index_keyed(e)) { JS_FreeValue(pend_ctx(), e); continue; }
        DCHECK(pending_get_int(e, PEND_SLOT) > 0 && !pending_get_int(e, PEND_HAVE_VALUE),
               "a keyed park carries no slot on its flow's path, or already holds its reply");
        c = pend_entry_copy(e);
        if (!JS_IsObject(out)) out = pend_register_new();
        cow_engine_write_begin();
        for (size_t s = 0; s < sizeof strip / sizeof strip[0]; s++) pend_put(c, strip[s], JS_UNDEFINED);
        pend_list_put(out, (uint32_t)k++, JS_DupValue(pend_ctx(), c));
        cow_engine_write_end();
        pending_index_name(c, true);
        pending_index_track(c);
        pend_index_sync(c, PEND_URL);
        DCHECK(pending_index_keyed(c), "a stand-in copied from a keyed park did not key under its pair");
        JS_FreeValue(pend_ctx(), c);
        JS_FreeValue(pend_ctx(), e);
    }
    return out;
}

JSValue pending_stand_ins_take(JSValue *preg, uint64_t rowed)
{
    JSValue reg = *preg;
    int n, i, k = 0;

    *preg = JS_UNDEFINED;
    if (!JS_IsObject(reg)) return JS_UNDEFINED;
    pend_atoms();
    n = pend_len(reg);
    for (i = 0; i < n; i++) {
        JSValue e = pending_entry(reg, i);

        /* An answer whose record the trail has not rowed stays, named, for the rebuild to row. */
        if ((uint64_t)pending_get_int(e, PEND_REPLY_ID) > rowed) {
            DCHECKF(!pending_index_keyed(e) && !pend_owed(e),
                    "the park of slot %lld names reply record %llu above its trail's mark %llu and is keyed %d or "
                    "unanswered — a record's id is stamped with its answer, which takes the park out of the keyed "
                    "set", (long long)pending_get_int(e, PEND_SLOT),
                    (unsigned long long)pending_get_int(e, PEND_REPLY_ID), (unsigned long long)rowed,
                    pending_index_keyed(e));
            if (pending_index_rest(e)) pend_strip(e);
            cow_engine_write_begin();
            JS_SetPropertyUint32(pend_ctx(), reg, (uint32_t)k++, e);
            cow_engine_write_end();
            continue;
        }
        if (!pending_index_keyed(e)) {
            /* Given back as pending_remove gives an entry back: its blocking count, then its naming. */
            if (pending_get_int(e, PEND_KIND) == FLOW_PENDING_HOSTREQ && pend_owed(e)) {
                int cls = pending_get_int(e, PEND_ASYNC) ? PEND_RV_ASYNC : PEND_RV_SYNC;
                pend_rv_owed_set(reg, cls, pend_rv_owed(reg, cls) - 1);
            }
            pend_unname(e, true);
            JS_FreeValue(pend_ctx(), e);
            continue;
        }
        DCHECK(pending_get_int(e, PEND_SLOT) > 0 && !pending_get_int(e, PEND_HAVE_VALUE) &&
                   pending_get_int(e, PEND_KIND) != FLOW_PENDING_HOSTREQ,
               "a keyed park carries no slot on its flow's path, already holds its reply, or is a host request");
        /* A record another holder reads keeps what it holds for that one's flow. */
        if (pending_index_rest(e)) pend_strip(e);
        cow_engine_write_begin();
        CHECK(JS_DefinePropertyValueUint32(pend_ctx(), reg, (uint32_t)k++, e, JS_PROP_C_W_E) >= 0,
              "pending: OOM compacting a sold register");
        cow_engine_write_end();
    }
    DCHECK(pend_rv_owed(reg, PEND_RV_SYNC) + pend_rv_owed(reg, PEND_RV_ASYNC) == 0 && pend_rv_at(reg) < 0,
           "a sold register still counts a rendezvous it is owed after every host request left it");
    if (k == 0) {
        JS_FreeValue(pend_ctx(), reg);
        return JS_UNDEFINED;
    }
    cow_engine_write_begin();
    JS_SetProperty(pend_ctx(), reg, g_len_atom, JS_NewInt32(pend_ctx(), k));
    JS_SetProperty(pend_ctx(), reg, g_resting_atom, JS_TRUE);
    cow_engine_write_end();
    return reg;
}

/* A restore installs a register without placing it in the owed set, so the register it installs owes no
   rendezvous: its writer hands every host request back first (engine.c's sale_unwritable, cold.c's
   park_register gap). */
static void pend_restore_owes_none(JSValueConst reg)
{
    DCHECKF(!JS_IsObject(reg) || pend_rv_owed(reg, PEND_RV_SYNC) + pend_rv_owed(reg, PEND_RV_ASYNC) == 0,
            "a restored register is owed %d blocking and %d async rendezvous — the restore does not join it to the "
            "owed set, so the host would never be asked; its writer must hand every host request back",
            JS_IsObject(reg) ? pend_rv_owed(reg, PEND_RV_SYNC) : 0,
            JS_IsObject(reg) ? pend_rv_owed(reg, PEND_RV_ASYNC) : 0);
}

int pending_track_states(JSValueConst reg, uint8_t **out)
{
    int n = JS_IsObject(reg) ? pend_len(reg) : 0;
    uint8_t *t = malloc(n ? (size_t)n : 1);

    CHECK(t != NULL, "engine: OOM recording a written register's standing in the outstanding set");
    for (int i = 0; i < n; i++) {
        JSValue e = pending_entry(reg, i);
        t[i] = pending_index_keyed(e) ? 2 : pending_index_tracked(e) ? 1 : 0;
        JS_FreeValue(pend_ctx(), e);
    }
    *out = t;
    return n;
}

void pending_restore(JSValueConst reg, JSValueConst stand_ins, const uint8_t *track, int n)
{
    static const int answer[] = { PEND_VALUE, PEND_REPLY_ID, PEND_WORK_SEQ, PEND_DECLINED, PEND_HAVE_VALUE };
    int k = 0, ns = JS_IsObject(stand_ins) ? pend_len(stand_ins) : 0;

    DCHECK(n == (JS_IsObject(reg) ? pend_len(reg) : 0),
           "a restored register holds another number of records than its sale recorded");
    pend_restore_owes_none(reg);
    for (int i = 0; i < n; i++) {
        JSValue e = pending_entry(reg, i), c = JS_UNDEFINED;
        int answered = pending_get_int(e, PEND_HAVE_VALUE) || pending_entry_declined(e);

        if (track[i] == 2) {
            DCHECK(k < ns, "a keyed record of a sold register has no stand-in — pending_stand_ins copies one per "
                           "keyed record, in register order");
            c = pending_entry(stand_ins, k++);
        }
        pending_index_name(e, true);
        if (track[i] == 0 || answered) { JS_FreeValue(pend_ctx(), c); JS_FreeValue(pend_ctx(), e); continue; }
        if (pending_index_tracked(e)) {
            /* outstanding through a sibling's register, or as a request the zone still holds */
        } else if (!JS_IsUndefined(c) && (pending_get_int(c, PEND_HAVE_VALUE) || pending_entry_declined(c))) {
            /* the stand-in was answered while the member was cold: the answer and its sequence move over */
            for (size_t f = 0; f < sizeof answer / sizeof answer[0]; f++)
                pending_set(e, answer[f], pending_get(c, answer[f]));
        } else {
            pending_index_track(e);
            if (track[i] == 2) pend_index_sync(e, PEND_URL);
            DCHECK(track[i] != 2 || pending_index_keyed(e), "a restored record did not key under its pair");
        }
        JS_FreeValue(pend_ctx(), c);
        JS_FreeValue(pend_ctx(), e);
    }
    DCHECK(k == ns, "a sold register's stand-ins outnumber its keyed records");
}

void pending_restore_crossed(JSValueConst reg, const uint8_t *track, int n)
{
    DCHECK(n == (JS_IsObject(reg) ? pend_len(reg) : 0),
           "a rebuilt register holds another number of records than its record's standing names");
    pend_restore_owes_none(reg);
    for (int i = 0; i < n; i++) {
        JSValue e = pending_entry(reg, i);

        pending_index_name(e, true);
        if (track[i] != 0 && !pending_get_int(e, PEND_HAVE_VALUE) && !pending_entry_declined(e)) {
            if (!pending_index_tracked(e)) {
                pending_index_track(e);
                if (track[i] >= 2) pend_index_sync(e, PEND_URL);
                DCHECK(track[i] < 2 || pending_index_keyed(e), "a rebuilt record did not key under its pair");
            }
            if (track[i] == 3) pending_index_await(e);
        }
        JS_FreeValue(pend_ctx(), e);
    }
}

JSValue pending_unshare(JSValueConst reg, int i)
{
    JSValue src = pending_entry(reg, i);
    JSValue dst;
    /* THE ONE RECORD A FORK DOES NOT SHARE IS THE SYNCHRONOUS REQUEST'S, and this file may now say so rather
       than leave it to three call sites to keep true. The frontier's outstanding set is keyed on (method, url)
       and HOSTREQ is keyed on a request id, so a HOSTREQ record is never in that set — which is what makes this
       copy free of it. A record of any OTHER kind reaching here would be a second, untracked twin of a request
       the set still names through the original: the host would answer the original, and the arm holding the
       copy would wait for the rest of the session with nothing anywhere to say so. */
    /* …AND THE SECOND IS A RECORD THE ZONE HAS REFUSED, which is the SAME rule and not an exception to it. What
       makes an unshare unsound is a reply that can still arrive for the ORIGINAL: the copy is outside the
       frontier's outstanding set, so the host answers the original and the arm holding the copy waits for the
       rest of the session with nothing to say so. A HOSTREQ is admitted because it was never in that set; a
       DECLINED record is admitted because it is NO LONGER IN IT — the refusal itself took it out, at
       pend_index_sync's decline arm above — so "no reply is coming for it" is a property of the index that
       holds by construction rather than a promise about what the zone intends to do next. The wait it leaves
       the arm in is the PARK §@S requires, with the refusal's own reason on the record as the something that
       says so; the failure arm forked beside it takes its own private copy, which was never in the set
       either. An ANSWERED record is admitted for the same reason: the fill that answered it took it out. */
    DCHECK(pending_get_int(src, PEND_KIND) == FLOW_PENDING_HOSTREQ || pending_entry_declined(src) ||
               pending_get_int(src, PEND_HAVE_VALUE),
           "a pending record that is neither a synchronous host request nor a DECLINED nor an answered one was "
           "unshared — a fetch record copied here would leave the copy outside the frontier's outstanding set "
           "while the original still answers for the address, so the host would answer the original and the "
           "arm holding the copy would wait for the rest of the session with nothing anywhere to say so");
    dst = pend_entry_copy(src);
    /* AND THE REGISTER'S COUNT OF WHAT BLOCKS ITS FLOW IS UNTOUCHED, WHICH IS A STATEMENT AND NOT AN OMISSION.
       pend_entry_copy goes through PENDING_FIELDS, so the copy carries the source's `kind` and `haveValue`
       exactly: the slot held an unanswered synchronous request before this line and holds one after it. What
       changes is WHICH record the slot names, and the count is over slots. */
    /* THIS REGISTER STOPS NAMING THE ORIGINAL, so the naming goes back exactly as it does at a remove — the
       count is over registers and this slot has just changed which record it holds. */
    pend_unname(src, !pend_resting(reg));
    pending_index_name(dst, !pend_resting(reg));
    JS_FreeValue(pend_ctx(), src);
    cow_engine_write_begin();
    pend_list_put(reg, (uint32_t)i, JS_DupValue(pend_ctx(), dst));
    cow_engine_write_end();
    return dst;
}

/* ---- the census row ----------------------------------------------------------------------------------------
   What this register costs a pager, in quickjs's bytes rather than the host allocator's: a string's code-unit
   storage, read off the value, since a census converting it would allocate a block as long as the string. A
   string is counted by the length the register names, because the same string is very often
   one the page already holds and one every sibling of this flow shares.
   It is deliberately the per-flow figure, records included, and that now OVERSTATES what the frontier holds:
   since pending_fork shares records, N arms naming one record are counted N times here. That is what a pager
   which cannot yet name the sharing would actually write, so it is the right number for this row until the
   cold tier grows a shared-record row the way cow.c's frozen chain already has one. The real live figure is
   the allocator's (`cLiveKiB` on the @HEAP line) and it is where the sharing shows up. */

static long pend_str_bytes(JSValueConst v)
{
    return (long)JS_StringStorageBytes(v);
}

long pending_bytes(JSValueConst reg)
{
    long total = 0;
    int n = pend_len(reg), i;
    for (i = 0; i < n; i++) {
        JSValue e = pending_entry(reg, i);
        int f;
        total += (long)PEND_FIELD_COUNT * (long)sizeof(JSValue);   /* the record's own slots */
        for (f = 0; f < PEND_FIELD_COUNT; f++) {
            JSValue v = pending_get(e, f);
            total += pend_str_bytes(v);
            if (f == PEND_BODY) {
                size_t bl = 0;
                /* NO BODY IS A POSITIVE STATEMENT AND IS READ AS ONE — never as a hole a NULL return fills.
                 * A record is BORN with `PEND_BODY` = JS_NULL (pending_push above, from PENDING_FIELDS' own
                 * default column) and only a request that
                 * actually carries bytes ever replaces it (engine.c's pending_set_bytes), so on a frontier of
                 * fetch replies almost every record's body field is JS_NULL by design.
                 * `JS_GetArrayBuffer` THROWS on anything that is not an ArrayBuffer — "ArrayBuffer object
                 * expected", from the class check every ArrayBuffer accessor shares — and answers NULL. Asking
                 * it unconditionally therefore raised a TypeError per bodiless record, and `if (ptr)` read the
                 * NULL as "add nothing" and walked on: the count was right and the COMPLETION was left standing
                 * in the runtime. That is §Architecture's default-conceals-a-hole exactly, and the concealment
                 * is the `if`, not the throw.
                 * WHERE IT LANDED IS WHY IT MATTERED. `rt->current_exception` is per-RUNTIME while a completion
                 * is per-EVALUATION (ECMA-262 §6.2.4 "The Completion Record Specification Type"; §5.2.4.3
                 * "Shorthands for Unwrapping Completion Records" — "?" propagates an abrupt completion TO THE
                 * CALLER), and this walk is a CENSUS: it runs in the host's own time between two scheduler
                 * slices (cold_census, the @COLD line), where no flow is running and nothing owns a throw. The
                 * next flow the scheduler resumed found it and read it as its own.
                 * A CENSUS MEASURES; IT MAY NOT THROW. `pend_str_bytes` three lines above already states that
                 * shape — it asks `JS_IsString` and answers 0 — and this is the same sentence for the same
                 * reason. The third case, a body field that is neither absent nor a buffer, is a PRODUCER bug
                 * and says so rather than being measured as zero. */
                DCHECK(JS_IsNull(v) || JS_IsArrayBuffer(v),
                       "a pending record's body field is neither absent nor a byte sequence — it is born "
                       "JS_NULL and only pending_set_bytes ever writes one, so a third shape here is a "
                       "producer writing something that is not a request body into the slot a park serializes");
                if (JS_IsArrayBuffer(v) && JS_GetArrayBuffer(pend_ctx(), &bl, v)) total += (long)bl;
            /* THE TWO PAIR LISTS, counted by one arm of this walk because they are one shape — the request's
               headers, and the answers beyond the first that a peer's other timelines gave. A field a census
               does not walk is a field a pager is surprised by. */
            } else if ((f == PEND_HEADERS || f == PEND_EXTRA) && JS_IsObject(v)) {
                int hn = pend_len(v), h;
                for (h = 0; h < hn; h++) {
                    JSValue pair = JS_GetPropertyUint32(pend_ctx(), v, (uint32_t)h);
                    JSValue a = JS_GetPropertyUint32(pend_ctx(), pair, 0);
                    JSValue b = JS_GetPropertyUint32(pend_ctx(), pair, 1);
                    total += pend_str_bytes(a) + pend_str_bytes(b) + 2 * (long)sizeof(JSValue);
                    JS_FreeValue(pend_ctx(), a); JS_FreeValue(pend_ctx(), b); JS_FreeValue(pend_ctx(), pair);
                }
            }
            JS_FreeValue(pend_ctx(), v);
        }
        JS_FreeValue(pend_ctx(), e);
    }
    return total;
}
