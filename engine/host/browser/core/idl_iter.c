/* Web IDL's conversions that iterate a page's object (§3.2.21 sequences, §3.2.23 records), as cursors a step
   machine drives, and §3.7.9.1's default iterator objects. The contracts are in idl_iter.h. */
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/idl_iter.h"
#include "core/agent_state.h"

enum { IT_GET_ITERFN = 0, IT_CALL_ITERFN, IT_GET_NEXT, IT_CALL_NEXT, IT_GET_DONE, IT_GET_VALUE, IT_TEST_DONE };

/* ECMA-262 §7.3.10 GetMethod steps 2-4, over the value its step 1 read. */
int idl_get_method(JSContext *ctx, JSValueConst method, const char *what)
{
    if (JS_IsUndefined(method) || JS_IsNull(method)) return 0;   /* step 2 */
    if (!JS_IsFunction(ctx, method)) {                           /* step 3 */
        JS_ThrowTypeError(ctx, "%s is not callable", what);
        return -1;
    }
    return 1;                                                    /* step 4 */
}

void iter_cursor_plant(IterCursor *c)
{
    memset(c, 0, sizeof *c);
    c->iterfn = c->iter = c->next_fn = c->res = c->value = JS_UNDEFINED;
    c->cb[0] = c->cb[1] = JS_UNDEFINED;
}

/* Asked of the slots, since the phase does not say it: a cursor that answered `done` rests at IT_CALL_NEXT
   holding nothing, and one abandoned between elements rests there holding its iterator. */
bool iter_cursor_empty(const IterCursor *c)
{
    return !JS_VALUE_HAS_REF_COUNT(c->iterfn) && !JS_VALUE_HAS_REF_COUNT(c->iter) &&
           !JS_VALUE_HAS_REF_COUNT(c->next_fn) && !JS_VALUE_HAS_REF_COUNT(c->res) &&
           !JS_VALUE_HAS_REF_COUNT(c->value) &&
           !JS_VALUE_HAS_REF_COUNT(c->cb[0]) && !JS_VALUE_HAS_REF_COUNT(c->cb[1]);
}

void iter_cursor_init_from_method(JSContext *ctx, IterCursor *c, JSValue method)
{
    DCHECK(JS_IsFunction(ctx, method),
           "an iterable cursor was planted with an @@iterator that is not callable — ECMAScript's GetMethod "
           "answers undefined for null and undefined and throws a TypeError for anything else, so the caller "
           "has already decided this and there is nothing here to fall back to");
    iter_cursor_init(c);   /* asserts the empty slot */
    c->iterfn = method;
    c->phase = IT_CALL_ITERFN;
}

void iter_cursor_visit(JSContext *ctx, IterCursor *c, JSStepVisit *v)
{
    int k;
    v->val(ctx, &c->iterfn); v->val(ctx, &c->iter); v->val(ctx, &c->next_fn);
    v->val(ctx, &c->res);    v->val(ctx, &c->value);
    for (k = 0; k < 2; k++) v->val(ctx, &c->cb[k]);
}

/* For a cursor its owner gives up mid-walk. A machine whose visit names the cursor leaves the teardown to that
   visit. */
void iter_cursor_release(JSContext *ctx, IterCursor *c)
{
    iter_cursor_visit(ctx, c, JS_StepFreeVisitor());
}

int iter_cursor_run(JSContext *ctx, JSStepHdr *h, IterCursor *c, JSValueConst src,
                           JSValue in, JSValue **out_cb, int *out_argc)
{
    int r;

    /* `done` is written only where the loop continues or ends, so it is 0 at every park and a resume passes here. */
    DCHECK(!c->done,
           "an iterable cursor was re-run after it answered `done` — Web IDL §3.2.21.1 Creating a sequence from "
           "an iterable step 3.2 returns there, so the iterator record is dead and this cursor released what it "
           "held; the caller is looping past the end of its own sequence");
    if (c->phase == IT_GET_ITERFN) {
        r = step_getprop_run(ctx, h, src, JS_WellKnownSymbolAtom(JS_WKS_ITERATOR), in, &c->iterfn,
                             out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return -1;
        in = JS_UNDEFINED;
        /* §3.2.21 step 3: a sequence with no @@iterator is a TypeError, where §3.2.25's union reads the same 0
           as its next arm. On either throw `iterfn` stays in the cursor, whose visit names it. */
        r = idl_get_method(ctx, c->iterfn, "the value's @@iterator");
        if (r < 0) return -1;
        if (r == 0) {
            JS_ThrowTypeError(ctx, "the value is not iterable");
            return -1;
        }
        c->phase = IT_CALL_ITERFN;
    }
    if (c->phase == IT_CALL_ITERFN) {
        r = step_call_run(ctx, &c->cphase, STEP_CB(c->cb), c->iterfn, src, 0, NULL, in, &c->iter, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return -1;
        in = JS_UNDEFINED;
        if (!JS_IsObject(c->iter)) {
            JS_ThrowTypeError(ctx, "the iterator is not an object");
            return -1;
        }
        c->phase = IT_GET_NEXT;
    }
    if (c->phase == IT_GET_NEXT) {
        JSAtom a = JS_NewAtom(ctx, "next");
        r = step_getprop_run(ctx, h, c->iter, a, in, &c->next_fn, out_cb, out_argc);
        JS_FreeAtom(ctx, a);
        if (r > 0) return r;
        if (r < 0) return -1;
        in = JS_UNDEFINED;
        c->phase = IT_CALL_NEXT;
    }
    if (c->phase == IT_CALL_NEXT) {
        JS_FreeValue(ctx, c->res);
        c->res = JS_UNDEFINED;
        r = step_call_run(ctx, &c->cphase, STEP_CB(c->cb), c->next_fn, c->iter, 0, NULL, in, &c->res, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return -1;
        in = JS_UNDEFINED;
        if (!JS_IsObject(c->res)) {
            JS_ThrowTypeError(ctx, "an iterator result is not an object");
            return -1;
        }
        c->phase = IT_GET_DONE;
    }
    if (c->phase == IT_GET_DONE) {
        JSValue d;
        JSAtom a = JS_NewAtom(ctx, "done");
        r = step_getprop_run(ctx, h, c->res, a, in, &d, out_cb, out_argc);
        JS_FreeAtom(ctx, a);
        if (r > 0) return r;
        if (r < 0) return -1;
        in = JS_UNDEFINED;
        /* Held in the element's slot, whose last element the consumer has read, since the test below can fork. */
        JS_FreeValue(ctx, c->value);
        c->value = d;
        c->phase = IT_TEST_DONE;
    }
    if (c->phase == IT_TEST_DONE) {
        int ended = 0;

        /* ECMA-262 §7.4.6 IteratorComplete's ToBoolean, over a `done` that may be unknown. */
        r = step_tobool_run(ctx, h, c->value, "ECMA-262 §7.4.6 IteratorComplete", &ended);
        if (r > 0) return r;
        if (r < 0) return -1;
        if (ended) {
            /* §3.2.21.1 step 3.2 returns here, so nothing reads the iterator record again and the cursor gives
               it up. A finished cursor can then be planted again, which iter_cursor_init asserts. `done` and
               the phase are not values and survive. */
            iter_cursor_release(ctx, c);
            c->done = 1;
            c->phase = IT_CALL_NEXT;
            return 0;
        }
        c->phase = IT_GET_VALUE;
    }
    DCHECK(c->phase == IT_GET_VALUE, "the iterable cursor was re-entered at a phase it never parks in");
    {
        JSAtom a = JS_NewAtom(ctx, "value");
        JS_FreeValue(ctx, c->value);
        c->value = JS_UNDEFINED;
        r = step_getprop_run(ctx, h, c->res, a, in, &c->value, out_cb, out_argc);
        JS_FreeAtom(ctx, a);
        if (r > 0) return r;
        if (r < 0) return -1;
    }
    c->phase = IT_CALL_NEXT;   /* the next call pulls the next element */
    return 0;
}



/* Web IDL §3.2.23 Records, the conversion of a JavaScript value to a record. The section also holds the
   conversion back; every step number below is the first algorithm's, whose loop is step 4. */

enum { RC_KEYS_ASKED = 0, RC_DESC_ASKED, RC_KEY_CONVERT, RC_VALUE_ASKED, RC_NEXT_KEY };

void record_cursor_init(RecordCursor *c)
{
    memset(c, 0, sizeof *c);
    c->keys = c->name = c->value = c->key = JS_UNDEFINED;
}

void record_cursor_visit(JSContext *ctx, RecordCursor *c, JSStepVisit *v)
{
    v->val(ctx, &c->keys); v->val(ctx, &c->name); v->val(ctx, &c->value); v->val(ctx, &c->key);
}

int record_cursor_run(JSContext *ctx, JSStepHdr *h, RecordCursor *c, JSValueConst src, JSValue in,
                      int (*key_ok)(JSContext *ctx, JSStepHdr *h, JSValueConst key, void *user), void *user,
                      JSValue **out_cb, int *out_argc)
{
    int r;

    if (c->phase == RC_KEYS_ASKED) {
        JSValue lv;
        uint32_t n = 0;
        r = step_ownkeys_run(ctx, h, src, in, &c->keys, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return -1;
        in = JS_UNDEFINED;
        lv = JS_GetPropertyStr(ctx, c->keys, "length");   /* the engine's own array */
        JS_ToUint32(ctx, &n, lv);
        JS_FreeValue(ctx, lv);
        c->n = (int)n;
        c->i = 0;
        c->phase = RC_NEXT_KEY;
    }

    for (;;) {
        if (c->phase == RC_NEXT_KEY) {
            if (c->i >= c->n) { JS_FreeValue(ctx, in); c->done = 1; return 0; }
            JS_FreeValue(ctx, c->name);
            c->name = JS_GetPropertyUint32(ctx, c->keys, (uint32_t)c->i);
            c->phase = RC_DESC_ASKED;
        }
        if (c->phase == RC_DESC_ASKED) {
            JSValue desc;
            JSAtom a = JS_ValueToAtom(ctx, c->name);
            int keep;
            if (a == JS_ATOM_NULL) { JS_FreeValue(ctx, in); return -1; }
            r = step_getownprop_run(ctx, h, src, a, in, &desc, out_cb, out_argc);
            JS_FreeAtom(ctx, a);
            if (r > 0) return r;
            if (r < 0) return -1;
            in = JS_UNDEFINED;
            /* Step 4.2: the key is in the record when its descriptor is present and enumerable. The descriptor
               is the engine's own object, so this read runs none of the page's code. */
            keep = JS_IsObject(desc);
            if (keep) {
                JSValue en = JS_GetPropertyStr(ctx, desc, "enumerable");
                keep = JS_ToBool(ctx, en);
                JS_FreeValue(ctx, en);
            }
            JS_FreeValue(ctx, desc);
            if (!keep) { c->i++; c->phase = RC_NEXT_KEY; continue; }
            /* The key the conversion receives is the enumerated name as a value, spelled as the language's
               own enumerations spell it, so a member the engine named for an unknown hands the unknown on;
               step 4.2.1 converts that value, never the name's composed bytes. */
            a = JS_ValueToAtom(ctx, c->name);
            if (a == JS_ATOM_NULL) return -1;
            JS_FreeValue(ctx, c->key);
            c->key = JS_EnumKeyValue(ctx, a);
            JS_FreeAtom(ctx, a);
            if (JS_IsException(c->key)) { c->key = JS_UNDEFINED; return -1; }
            c->phase = RC_KEY_CONVERT;
        }
        if (c->phase == RC_KEY_CONVERT) {
            /* Step 4.2.1's conversion, re-asked on the key `c->key` holds when it answered with a request;
               nothing it asks is answered through `in`, which a fork's re-entry fills with undefined. */
            JS_FreeValue(ctx, in);
            in = JS_UNDEFINED;
            r = key_ok ? key_ok(ctx, h, c->key, user) : 0;
            if (r != 0) return r;
            c->phase = RC_VALUE_ASKED;
        }
        DCHECK(c->phase == RC_VALUE_ASKED, "the record cursor was re-entered at a phase it never parks in");
        {
            JSAtom a = JS_ValueToAtom(ctx, c->name);
            if (a == JS_ATOM_NULL) { JS_FreeValue(ctx, in); return -1; }
            JS_FreeValue(ctx, c->value);
            c->value = JS_UNDEFINED;
            r = step_getprop_run(ctx, h, src, a, in, &c->value, out_cb, out_argc);
            JS_FreeAtom(ctx, a);
            if (r > 0) return r;            /* parked on this key */
            if (r < 0) return -1;
        }
        c->i++;
        c->phase = RC_NEXT_KEY;
        return 0;
    }
}

/* Web IDL §3.7.9.1 Default iterator objects. */

#include "core/idl_args.h"
#include "core/idl_name_chain.h"
#include "core/realm.h"
#include "solver/c_alloc.h"
#include "solver/cow.h"

enum { PAIR_KEYS = 0, PAIR_VALUES, PAIR_ENTRIES };

/* One declared interface. The table is fixed because the platform's interfaces with an `iterable`, `setlike` or
   `maplike` declaration are; a full one is an assert. */
#define IDL_PAIR_ITER_MAX 8
typedef struct {
    const IdlPairIterOps *ops;
    /* core/platform.c's row that gives this interface's state back, named once by the declaration. */
    const char *component;
    /* The text agent_state_class is given. It is stored here because core/agent_state.h keeps the pointer and
       reads it at the release column. */
    char      what[144];
    JSClassID class_id;
    /* §3.7.9 step 2's operations, declared with the interface: a member id is an agent registration, and the
       pool is sealed before the second realm is built. */
    int       id_keys, id_values, id_entries;
    int       id_next, id_foreach;   /* §3.7.9.2's `next`, and forEach */
} IdlPairIface;

static IdlPairIface g_pair[IDL_PAIR_ITER_MAX];
static int g_pair_n;
/* How many of the declared interfaces have been given back. The last one resets the table: an earlier reset
   would leave the later releases' handles out of bounds. */
static int g_pair_released;

/* §3.7.9.1's default iterator object. It holds its target and an index and never a copy, so each step reads the
   pairs as they are. `target` is the one value it owns: IDL_PAIR_ITER_VALS names it for the captures, and the
   finalizer and the mark each handle it. It is written only before JS_SetOpaque; a later write is owed
   cow_record_set. */

typedef struct {
    JSValue target;   /* §3.7.9.1's target (owned) */
    int index;        /* §3.7.9.1's index, or over entries the least stamp not yet visited; per flow */
    int kind;         /* §3.7.9.1's kind: PAIR_KEYS, PAIR_VALUES or PAIR_ENTRIES */
} IdlPairIter;

/* The capture copies the record's `size` bytes, `index` with them, and then counts the values these offsets
   name, so `index` needs no entry here. */
#define IDL_PAIR_ITER_OFF(f) (uint16_t)offsetof(IdlPairIter, f)
static const uint16_t IDL_PAIR_ITER_VALS[] = { IDL_PAIR_ITER_OFF(target) };
static const CowRecord IDL_PAIR_ITER_REC = { sizeof(IdlPairIter), IDL_PAIR_ITER_VALS,
                                             (int)(sizeof IDL_PAIR_ITER_VALS / sizeof *IDL_PAIR_ITER_VALS) };

/* The record is reached through the class the collector dispatched on: at the final collection the releases
   have already reset g_pair and its class ids. A NULL opaque is an object js_idl_pair_make had not finished. */
static void idl_pair_iter_finalizer(JSRuntime *rt, JSValue val)
{
    JSClassID cid;
    IdlPairIter *it = JS_GetAnyOpaque(val, &cid);

    if (it) { JS_FreeValueRT(rt, it->target); c_free_record(it); }
}

/* `target` is a counted reference the collector sees nowhere else, and a page closes the cycle with `h.it =
   h.entries()`; without this mark neither object is ever collected. Reached as the finalizer reaches it. */
static void idl_pair_iter_gc_mark(JSRuntime *rt, JSValueConst val, JS_MarkFunc *mark_func)
{
    JSClassID cid;
    IdlPairIter *it = JS_GetAnyOpaque(val, &cid);

    if (it) JS_MarkValue(rt, it->target, mark_func);
}

/* ---- a setlike's or maplike's entries --------------------------------------------------------------------- */

/* The entries' own properties beside the elements: the stamps, an Array along the elements, and the next one. */
#define IDL_ENTRY_STAMPS "stamps"
#define IDL_ENTRY_NEXT   "next"

static int entries_int(JSContext *ctx, JSValue v)   /* consumes a Number of this file's own */
{
    int32_t n = 0;

    DCHECK(JS_IsNumber(v), "a setlike's or maplike's entries hold a stamp or a length that is no number");
    JS_ToInt32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return n;
}

JSValue idl_entries_new(JSContext *ctx)
{
    JSValue items = JS_NewArray(ctx), stamps = JS_NewArray(ctx);

    CHECK(!JS_IsException(items) && !JS_IsException(stamps), "a setlike's or maplike's entries could not be allocated");
    JS_DefinePropertyValueStr(ctx, items, IDL_ENTRY_STAMPS, stamps, JS_PROP_C_W_E);
    JS_DefinePropertyValueStr(ctx, items, IDL_ENTRY_NEXT, JS_NewInt32(ctx, 0), JS_PROP_C_W_E);
    return items;
}

uint32_t idl_entries_count(JSContext *ctx, JSValueConst items)
{
    return (uint32_t)entries_int(ctx, JS_GetPropertyStr(ctx, items, "length"));
}

/* The stamp of the entry at `i`. */
static int entries_stamp(JSContext *ctx, JSValueConst items, uint32_t i)
{
    JSValue stamps = JS_GetPropertyStr(ctx, items, IDL_ENTRY_STAMPS);
    int at = entries_int(ctx, JS_GetPropertyUint32(ctx, stamps, i));

    JS_FreeValue(ctx, stamps);
    return at;
}

void idl_entries_append(JSContext *ctx, JSValueConst items, JSValue entry)
{
    JSValue stamps = JS_GetPropertyStr(ctx, items, IDL_ENTRY_STAMPS);
    uint32_t n = idl_entries_count(ctx, items);
    int stamp = entries_int(ctx, JS_GetPropertyStr(ctx, items, IDL_ENTRY_NEXT));

    DCHECK(n == idl_entries_count(ctx, stamps), "a setlike's or maplike's entries and stamps differ in number");
    CHECK(stamp < INT32_MAX, "a setlike's or maplike's insertions passed what their stamp counts");
    JS_DefinePropertyValueUint32(ctx, items, n, entry, JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, stamps, n, JS_NewInt32(ctx, stamp), JS_PROP_C_W_E);
    JS_DefinePropertyValueStr(ctx, items, IDL_ENTRY_NEXT, JS_NewInt32(ctx, stamp + 1), JS_PROP_C_W_E);
    JS_FreeValue(ctx, stamps);
}

static void entries_splice(JSContext *ctx, JSValueConst arr, uint32_t at, uint32_t n)
{
    for (uint32_t i = at + 1; i < n; i++)
        JS_DefinePropertyValueUint32(ctx, arr, i - 1, JS_GetPropertyUint32(ctx, arr, i), JS_PROP_C_W_E);
    JS_SetPropertyStr(ctx, arr, "length", JS_NewUint32(ctx, n - 1));
}

void idl_entries_remove(JSContext *ctx, JSValueConst items, uint32_t at)
{
    JSValue stamps = JS_GetPropertyStr(ctx, items, IDL_ENTRY_STAMPS);
    uint32_t n = idl_entries_count(ctx, items);

    DCHECK(at < n, "an entry past the end of a setlike or maplike was removed");
    entries_splice(ctx, items, at, n);
    entries_splice(ctx, stamps, at, n);
    JS_FreeValue(ctx, stamps);
}

void idl_entries_clear(JSContext *ctx, JSValueConst items)
{
    JSValue stamps = JS_GetPropertyStr(ctx, items, IDL_ENTRY_STAMPS);

    JS_SetPropertyStr(ctx, items, "length", JS_NewUint32(ctx, 0));
    JS_SetPropertyStr(ctx, stamps, "length", JS_NewUint32(ctx, 0));
    JS_FreeValue(ctx, stamps);
}

/* Where a walk of `target` that has come to `*place` continues: the index of its next pair, or `n`, the count,
   where it has ended. Over entries `*place` is the least stamp not yet visited, and becomes the found entry's; the
   stamps ascend, so the search halves. */
static int pair_iter_seek(JSContext *ctx, const IdlPairIterOps *ops, JSValueConst target, int n, int *place)
{
    JSValue items;
    int lo = 0, hi = n;

    if (ops->entries == NULL) return *place < n ? *place : n;
    items = ops->entries(ctx, target);
    while (lo < hi) {
        int mid = lo + (hi - lo) / 2;

        if (entries_stamp(ctx, items, (uint32_t)mid) < *place) lo = mid + 1;
        else hi = mid;
    }
    if (lo < n) *place = entries_stamp(ctx, items, (uint32_t)lo);
    JS_FreeValue(ctx, items);
    return lo;
}

/* The record for writing, or NULL for what is no iterator. `index` is per-flow state no property hook sees, so
   the record is captured before it is handed out; without that, two arms of a fork would step one iterator and
   each see part of the pairs. */
static IdlPairIter *idl_pair_iter_of_for_write(JSValueConst v, int iface)
{
    IdlPairIter *it = JS_GetOpaque(v, g_pair[iface].class_id);

    if (it) cow_capture_host_record(v, it, &IDL_PAIR_ITER_REC);
    return it;
}

/* The question `next` and `forEach` ask of a target whose pairs are unknown: §3.7.9.2 nextSteps step 10 and
   §3.7.9 forEach's loop compare an index with the pairs' length, which is then a fact about the unknown. One
   predicate for both, so an answer one records the other replays. Outcome 0 is "no pair there", so the ordinary
   completion ends the iteration. */
#define IDL_PAIR_ITER_PREDICATE "Web IDL §2.5.9 Iterable declarations (value pairs to iterate over longer than"
IDL_NAME_CHAIN_SPELLS(IDL_PAIR_ITER_PREDICATE, IDL_NAME_CHAIN_U32_BYTES);

/* Whether the unknown pairs `unk` extend past `index`, its example (`example_n` pairs, -1 for none) marking the
   arm a run with real values takes. 0 with *pyes set, or JS_STEP_FORK to return from the machine. */
static int pair_iter_ask(JSContext *ctx, JSStepHdr *hdr, IdlNameChainKey *key, JSValueConst unk, int example_n,
                         int index, const char *algorithm, bool *pyes)
{
    char name[IDL_NAME_CHAIN_U32_BYTES + 1];
    int real = example_n < 0 ? JS_OUTCOME_REAL_UNSTATED : index < example_n;

    DCHECK(index >= 0, "a pair iterator asked about a negative index");
    snprintf(name, sizeof name, "%d", index);
    return idl_name_chain_ask(ctx, hdr, key, unk, IDL_PAIR_ITER_PREDICATE, name, real, algorithm, pyes);
}

/* §3.7.9.2's nextSteps: a step machine because over unknown pairs step 10 is a fork. Its state is the ask's
   constraint key, which step_fork_run borrows and so must outlive the body. */
#define PAIR_NEXT_ALGORITHM "Web IDL §3.7.9.2 Iterator prototype object nextSteps"
#define PAIR_NEXT_STAGES(X) \
    X(PAIR_NEXT_READ, PAIR_NEXT_ALGORITHM " steps 1-13 (the pair at this iterator's index, or done; step 10's " \
                      "comparison with len is the one ask)")
enum { IDL_STEP_STAGE_BASE(PAIR_NEXT_STAGES) PAIR_NEXT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const PAIR_NEXT_STEPS[] = { PAIR_NEXT_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct { IdlNameChainKey key; } IdlPairNextState;
_Static_assert(sizeof(IdlPairNextState) == sizeof(IdlNameChainKey),
               "a field added to IdlPairNextState is audited for PAIR_NEXT_DECL's plain_rest");

static void js_idl_pair_next_visit(JSContext *ctx, void *state, JSStepVisit *v)
{
    (void)ctx; (void)state; (void)v;   /* the state owns no value: the key is an inline array */
}

/* ECMA-262 §7.4.17 CreateIteratorResultObject ( value, done ), which Web IDL §3.7.9.2's iterator result returns:
   both members are defined (CreateDataPropertyOrThrow), so no setter the page put on %Object.prototype% runs.
   Takes `value`; JS_EXCEPTION on allocation failure. */
static JSValue pair_iter_result(JSContext *ctx, JSValue value, bool done)
{
    JSValue r = JS_NewObject(ctx);

    if (JS_IsException(r)) { JS_FreeValue(ctx, value); return r; }
    if (JS_DefinePropertyValueStr(ctx, r, "value", value, JS_PROP_C_W_E) < 0 ||
        JS_DefinePropertyValueStr(ctx, r, "done", JS_NewBool(ctx, done), JS_PROP_C_W_E) < 0) {
        JS_FreeValue(ctx, r);
        return JS_EXCEPTION;
    }
    return r;
}

static int js_idl_pair_next(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv,
                            JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    IdlPairNextState *s = state;
    IdlPairIter *it;
    const IdlPairIface *f;
    JSValueConst unk = JS_UNDEFINED;
    JSValue val, key, value;
    int n, at, example_n = -1;
    bool more;

    (void)argc; (void)argv; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);   /* nothing this machine asks delivers a value */
    *presult = JS_UNDEFINED;
    DCHECK(hdr->stage == PAIR_NEXT_READ, "§3.7.9.2's nextSteps resumed at a stage it does not have");
    f = &g_pair[idl_step_magic(hdr)];
    it = idl_pair_iter_of_for_write(hdr->this_val, idl_step_magic(hdr));   /* step 5's brand */
    if (!it) {
        JS_ThrowTypeError(ctx, "not a %s Iterator", f->ops->iface);
        return JS_STEP_ABRUPT;
    }
    n = f->ops->count(ctx, it->target);
    DCHECK(n >= 0, "an iterator outlived the object it holds a reference to");
    if (f->ops->unknown) unk = f->ops->unknown(ctx, it->target, &example_n);
    at = it->index;
    if (!JS_IsUndefined(unk)) {
        int rc = pair_iter_ask(ctx, hdr, &s->key, unk, example_n, it->index, PAIR_NEXT_ALGORITHM, &more);
        if (rc) return rc;   /* parked at the fork */
    } else {
        at = pair_iter_seek(ctx, f->ops, it->target, n, &it->index);
        more = at < n;
    }
    if (!more) {
        *presult = pair_iter_result(ctx, JS_UNDEFINED, true);
        return JS_IsException(*presult) ? JS_STEP_ABRUPT : JS_STEP_DONE;
    }
    if (!JS_IsUndefined(unk)) f->ops->unknown_pair(ctx, it->target, at, &key, &value);
    else                      f->ops->pair(ctx, it->target, at, &key, &value);
    if (it->kind == PAIR_KEYS)        { val = key;   JS_FreeValue(ctx, value); }
    else if (it->kind == PAIR_VALUES) { val = value; JS_FreeValue(ctx, key); }
    else {
        /* "key+value": ! ArrayCreate(2) and two CreateDataPropertyOrThrow, never a [[Set]] through the page's
           %Array.prototype%. */
        val = JS_NewArray(ctx);
        if (JS_IsException(val)) {
            JS_FreeValue(ctx, key); JS_FreeValue(ctx, value);
            return JS_STEP_ABRUPT;
        }
        if (JS_DefinePropertyValueUint32(ctx, val, 0, key, JS_PROP_C_W_E) < 0) {
            JS_FreeValue(ctx, value); JS_FreeValue(ctx, val);
            return JS_STEP_ABRUPT;
        }
        if (JS_DefinePropertyValueUint32(ctx, val, 1, value, JS_PROP_C_W_E) < 0) {
            JS_FreeValue(ctx, val);
            return JS_STEP_ABRUPT;
        }
    }
    it->index++;
    *presult = pair_iter_result(ctx, val, false);
    return JS_IsException(*presult) ? JS_STEP_ABRUPT : JS_STEP_DONE;
}

static const IdlStepDecl PAIR_NEXT_DECL = {
    js_idl_pair_next, sizeof(IdlPairNextState), js_idl_pair_next_visit, NULL,
    PAIR_NEXT_ALGORITHM, PAIR_NEXT_STEPS, 0, NULL,
    /* the key is composed before each ask reads it (idl_name_chain_ask), so its bytes are plain at rest */
    .plain_rest = 1
};

/* Mints an iterator of this realm. `magic` packs the interface's handle and the kind, since one C function
   serves every declared interface. */
static JSValue js_idl_pair_make(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    int iface = magic >> 2, kind = magic & 3;
    const IdlPairIface *f = &g_pair[iface];
    IdlPairIter *it;
    JSValue obj;

    (void)argc; (void)argv;
    if (f->ops->count(ctx, this_val) < 0)
        return JS_ThrowTypeError(ctx, "not a %s", f->ops->iface);
    {
        /* §3.7.9.2's iterator prototype object is per realm: it inherits the realm's own %Iterator.prototype%. */
        JSValue iproto = JS_GetClassProto(ctx, f->class_id);
        DCHECK(!JS_IsNull(iproto), "an iterable<>'s iterator was minted in a realm that never ran its install");
        obj = JS_NewObjectProtoClass(ctx, iproto, f->class_id);
        JS_FreeValue(ctx, iproto);
    }
    if (JS_IsException(obj))
        return obj;
    it = c_alloc_record(sizeof *it);   /* a record a flow's write captures (solver/c_alloc.h) */
    it->target = JS_DupValue(ctx, this_val);
    it->kind = kind;
    JS_SetOpaque(obj, it);
    return obj;
}

/* §3.7.9 step 2.4's forEach(callback, thisArg), and §3.7.11.6's and §3.7.12.6's over entries: one call of the page's
   callback per pair, so a machine whose rest point is that call. The pairs are read again at each step (step 8.3),
   so one the callback appends is visited. */
typedef struct {
    uint8_t   cphase;   /* the call request's own phase */
    int       i;        /* the walk's place (pair_iter_seek) */
    /* [this, callback], then the three arguments (value, key, target) */
    JSValue   cb[5];
    IdlNameChainKey key;   /* the ask's constraint key over unknown pairs (an inline array; no value to visit) */
} IdlPairForEachState;

#define PAIR_FOREACH_CB_SLOTS 5

static void js_idl_pair_foreach_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    IdlPairForEachState *s = st;
    int k;
    for (k = 0; k < PAIR_FOREACH_CB_SLOTS; k++)
        v->val(ctx, &s->cb[k]);
}

/* Step 8's loop is the machine's one stage, with `i` as its cursor: of its four steps only 8.2, the callback's
   invocation, can suspend. */
#define PAIR_FOREACH_ALGORITHM "Web IDL §3.7.9 forEach(callback, thisArg)"
#define PAIR_FOREACH_STAGES(X) \
    X(PAIR_FOREACH_INVOKE, \
      PAIR_FOREACH_ALGORITHM " steps 8.1-8.4 (invoke callback with the pair's value, its " \
      "key and the object; the pairs are re-read afterwards because the callback may have changed them)")
enum { IDL_STEP_STAGE_BASE(PAIR_FOREACH_STAGES) PAIR_FOREACH_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const PAIR_FOREACH_STEPS[] = { PAIR_FOREACH_STAGES(JS_STEP_STAGE_LABEL) NULL };

static int js_idl_pair_foreach(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv,
                               JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    IdlPairForEachState *s = state;
    const IdlPairIface *f = &g_pair[idl_step_magic(hdr)];
    JSValueConst fn = argv[0], this_arg = argc > 1 ? argv[1] : JS_UNDEFINED;
    JSValue ignored;
    int r, k, n;

    *presult = JS_UNDEFINED;
    DCHECK(hdr->stage == PAIR_FOREACH_INVOKE,
           "an iterable<>'s forEach resumed at a stage §3.7.9 does not have");
    if (s->cphase == 0 && s->i == 0)
        for (k = 0; k < PAIR_FOREACH_CB_SLOTS; k++) s->cb[k] = JS_UNDEFINED;   /* zeroed slots are integer 0 */
    for (;;) {
        JSValueConst args[3];
        JSValue key, value;
        JSValueConst unk = JS_UNDEFINED;
        int example_n = -1, at = s->i;

        if (s->cphase == 0) {
            n = f->ops->count(ctx, hdr->this_val);
            if (n < 0) {   /* the receiver's brand; converting the callback before it runs no page code */
                JS_FreeValue(ctx, cb_result);
                JS_ThrowTypeError(ctx, "forEach called on an object that does not implement interface %s", f->ops->iface);
                return JS_STEP_ABRUPT;
            }
            if (f->ops->unknown) unk = f->ops->unknown(ctx, hdr->this_val, &example_n);
            if (JS_IsUndefined(unk)) {
                at = pair_iter_seek(ctx, f->ops, hdr->this_val, n, &s->i);
                if (at >= n) { JS_FreeValue(ctx, cb_result); return JS_STEP_DONE; }
            } else {
                /* Over unknown pairs the loop test is the ask, put once per index before the callback is issued. */
                bool more = false;

                r = pair_iter_ask(ctx, hdr, &s->key, unk, example_n, s->i, PAIR_FOREACH_ALGORITHM, &more);
                if (r) { JS_FreeValue(ctx, cb_result); return r; }
                if (!more) { JS_FreeValue(ctx, cb_result); return JS_STEP_DONE; }
            }
            /* built for each call; step_call_run dups them into its own buffer */
            if (!JS_IsUndefined(unk)) f->ops->unknown_pair(ctx, hdr->this_val, at, &key, &value);
            else                      f->ops->pair(ctx, hdr->this_val, at, &key, &value);
            args[0] = value; args[1] = key; args[2] = hdr->this_val;
            r = step_call_run(ctx, &s->cphase, STEP_CB(s->cb), fn, this_arg, 3, args, cb_result, &ignored,
                              out_cb, out_argc);
            JS_FreeValue(ctx, key);
            JS_FreeValue(ctx, value);
        } else {
            /* The operands are already in the buffer, whose width the same argument count gives; NULL says not
               to rebuild them. */
            r = step_call_run(ctx, &s->cphase, STEP_CB(s->cb), fn, this_arg, 3, NULL, cb_result, &ignored,
                              out_cb, out_argc);
        }
        cb_result = JS_UNDEFINED;
        if (r > 0) return r;          /* parked on this pair */
        if (r < 0) return JS_STEP_ABRUPT;
        JS_FreeValue(ctx, ignored);   /* step 8.2 discards the callback's return value */
        s->i++;
    }
}

static const IdlStepDecl PAIR_FOREACH_DECL = {
    js_idl_pair_foreach, sizeof(IdlPairForEachState), js_idl_pair_foreach_visit, NULL,
    PAIR_FOREACH_ALGORITHM, PAIR_FOREACH_STEPS, 0, NULL
};

int idl_pair_iter_declare(JSContext *ctx, const char *component, const IdlPairIterOps *ops)
{
    JSRuntime *rt = JS_GetRuntime(ctx);
    int handle = g_pair_n;
    IdlPairIface *f;
    JSClassDef def;
    char name[64];

    DCHECK(g_pair_n < IDL_PAIR_ITER_MAX,
           "more iterable<> interfaces were declared than this table holds — grow it, the count is fixed "
           "because the platform's is");
    DCHECK((ops->setlike || ops->maplike) == (ops->entries != NULL),
           "a setlike or maplike states no entries for its iterators to keep a place in, or an iterable states some");
    DCHECK(!(ops->setlike && ops->maplike),
           "an interface was declared BOTH `setlike<V>` and `maplike<K, V>`. Web IDL §2.5.11 \"Maplike "
           "declarations\" and §2.5.12 \"Setlike declarations\" are two declarations an interface has at most "
           "one of, and the two flags decide different observables — which intrinsic the iterator inherits and "
           "which member @@iterator IS — so a declaration carrying both has no answer for either");
    f = &g_pair[handle];
    f->ops = ops;
    f->component = component;
    snprintf(name, sizeof name, "%s Iterator", ops->iface);
    memset(&def, 0, sizeof def);
    def.class_name = name;   /* JS_NewClass copies it */
    def.finalizer = idl_pair_iter_finalizer;
    def.gc_mark = idl_pair_iter_gc_mark;
    JS_NewClassID(rt, &f->class_id);
    /* Fatal in release too: JS_NewClassID returns a nonzero id as it is, so an id a release did not give back
       would name another component's class in this runtime, and every brand check on it would answer for that
       component's records. */
    CHECK(JS_NewClass(rt, f->class_id, &def) == 0,
          "an iterable<>'s iterator class could not be declared — if this is the second agent of one process, "
          "the id is the FIRST agent's: the declaration below is what gives it back, so reaching this with a "
          "carried id means that row's release ran without idl_pair_iter_release (core/agent_state.h, and "
          "core/idl_async_iter.c for the shape)");
    /* Declared under the interface's row, since core/platform.c calls no entry here, and as a class id: that is
       what core/platform.c counts against the ids minted. */
    snprintf(f->what, sizeof f->what,
             "Web IDL §3.7.9.1's %s default iterator object class — its brand, and §3.7.9.2's per-realm "
             "iterator prototype slot", ops->iface);
    agent_state_class(component, &f->class_id, f->what);

    {
        static const IdlArgType NONE[1] = { IDL_ANY };
        f->id_keys    = idl_method_id(ctx, NONE, 0, js_idl_pair_make, (handle << 2) | PAIR_KEYS);
        f->id_values  = idl_method_id(ctx, NONE, 0, js_idl_pair_make, (handle << 2) | PAIR_VALUES);
        f->id_entries = idl_method_id(ctx, NONE, 0, js_idl_pair_make, (handle << 2) | PAIR_ENTRIES);
        static const IdlArgType FOREACH[2] = { IDL_CALLBACK, IDL_ANY };

        f->id_foreach = idl_method_id_step(ctx, FOREACH, 2, NULL, 0, &PAIR_FOREACH_DECL, handle);
        idl_optional_from(1);
        f->id_next    = idl_method_id_step(ctx, NONE, 0, NULL, 0, &PAIR_NEXT_DECL, handle);
    }
    g_pair_n++;
    /* One entry in core/realm.h's list serves every interface: the list runs after all of them are declared. */
    if (handle == 0)
        realm_declare_intrinsic(idl_pair_iter_install_protos);
    return handle;
}

/* The claim that the owning row's release reached this file, which agent_state_reached records by the file it
   is spelled in; the row's own undo resets the class id. The table is this file's, and the last release resets
   it (see the residual at its declaration). */
void idl_pair_iter_release(int handle)
{
    DCHECK(handle >= 0 && handle < g_pair_n,
           "an iterable<>'s declaration was given back with a handle nothing declared — a handle is valid "
           "until the LAST declared interface releases, which resets the table, so this is either a second "
           "release of one handle or a release after the table was already put back");
    agent_state_reached(g_pair[handle].component);
    g_pair_released++;
    if (g_pair_released == g_pair_n)
        g_pair_n = g_pair_released = 0;
}

/* Builds each declared interface's iterator prototype object (Web IDL §3.7.9.2) in one realm. A maplike's
   inherits %MapIteratorPrototype% (§3.7.11.2) and a setlike's %SetIteratorPrototype% (§3.7.12.2). The standard hands
   out an iterator whose prototype is that intrinsic itself; Chrome 159 puts an object of the interface's own under
   it, with its own `next` and its own class string, as this does. The intrinsic's `next` refuses an object that is
   not the engine's own iterator, so the `next` here is needed too. */
void idl_pair_iter_install_protos(JSContext *ctx)
{
    int i;

    for (i = 0; i < g_pair_n; i++) {
        IdlPairIface *f = &g_pair[i];
        /* %Iterator.prototype% is where @@iterator returning `this` and the iterator helpers come from; the other
           two inherit it. */
        JSValue intrinsic = f->ops->maplike   ? JS_GetMapIteratorPrototype(ctx)
                            : f->ops->setlike ? JS_GetSetIteratorPrototype(ctx)
                                              : JS_GetIteratorPrototype(ctx);
        JSValue proto = JS_NewObjectProto(ctx, intrinsic);
        char name[64];

        JS_FreeValue(ctx, intrinsic);
        CHECK(!JS_IsException(proto), "an iterator prototype object could not be allocated");
        snprintf(name, sizeof name, "%s Iterator", f->ops->iface);
        /* §3.7.9.2: writable, enumerable and configurable */
        idl_install_method(ctx, proto, "next", f->id_next);
        JS_DefinePropertyValue(ctx, proto, JS_DupAtom(ctx, JS_WellKnownSymbolAtom(JS_WKS_TO_STRING_TAG)),
                               JS_NewString(ctx, name), JS_PROP_CONFIGURABLE);
        JS_SetClassProto(ctx, f->class_id, proto);
    }
}

void idl_pair_iter_install(JSContext *ctx, JSValueConst proto, int handle)
{
    JSValue entries;

    DCHECK(handle >= 0 && handle < g_pair_n, "an iterable<> was installed with a handle nothing declared");
    idl_install_method(ctx, proto, "keys", g_pair[handle].id_keys);
    idl_install_method(ctx, proto, "values", g_pair[handle].id_values);
    idl_install_method(ctx, proto, "entries", g_pair[handle].id_entries);
    idl_install_method(ctx, proto, "forEach", g_pair[handle].id_foreach);
    /* §3.7.9 step 2.1 and §3.7.12.2: @@iterator is the same function object as `entries`, or as `values` for a
       setlike. */
    entries = JS_GetPropertyStr(ctx, proto, g_pair[handle].ops->setlike ? "values" : "entries");
    JS_DefinePropertyValue(ctx, (JSValue)proto, JS_DupAtom(ctx, JS_WellKnownSymbolAtom(JS_WKS_ITERATOR)),
                           entries, JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE);
}


