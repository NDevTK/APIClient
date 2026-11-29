/* WEB IDL'S `sequence<T>` CONVERSION, as a cursor — see idl_iter.h.
 *
 * It was inside core/fetch/headers.c, which is where it was first needed and not where it belongs: nothing in
 * it is about a header, and the second consumer (URLSearchParams' `sequence<sequence<USVString>>` arm) would
 * otherwise have copied it. Web IDL states this protocol once; so does the engine. */
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/idl_iter.h"
#include "core/agent_state.h"

enum { IT_GET_ITERFN = 0, IT_CALL_ITERFN, IT_GET_NEXT, IT_CALL_NEXT, IT_GET_DONE, IT_GET_VALUE };

/* See idl_iter.h. GetMethod's steps 2 to 4, over the answer its step 1 already obtained. */
int idl_get_method(JSContext *ctx, JSValueConst method, const char *what)
{
    if (JS_IsUndefined(method) || JS_IsNull(method)) return 0;   /* step 2 */
    if (!JS_IsFunction(ctx, method)) {                           /* step 3 */
        JS_ThrowTypeError(ctx, "%s is not callable", what);
        return -1;
    }
    return 1;                                                    /* step 4 */
}

/* See idl_iter.h — call this through `iter_cursor_init`, which is what asserts the slot is clear. */
void iter_cursor_plant(IterCursor *c)
{
    memset(c, 0, sizeof *c);
    c->iterfn = c->iter = c->next_fn = c->res = c->value = JS_UNDEFINED;
    c->cb[0] = c->cb[1] = JS_UNDEFINED;
}

/* See idl_iter.h. Asked over the SLOTS and not over the phase, because the phase is a proxy for this and the
   two disagree at the one state that matters: a cursor that has answered `done` rests at IT_CALL_NEXT holding
   nothing, and a phase test would refuse to re-plant it while a walk that stopped early at IT_GET_VALUE — the
   one that really is still holding — passes IT_GET_ITERFN's test at no phase at all. */
bool iter_cursor_empty(const IterCursor *c)
{
    return !JS_VALUE_HAS_REF_COUNT(c->iterfn) && !JS_VALUE_HAS_REF_COUNT(c->iter) &&
           !JS_VALUE_HAS_REF_COUNT(c->next_fn) && !JS_VALUE_HAS_REF_COUNT(c->res) &&
           !JS_VALUE_HAS_REF_COUNT(c->value) &&
           !JS_VALUE_HAS_REF_COUNT(c->cb[0]) && !JS_VALUE_HAS_REF_COUNT(c->cb[1]);
}

/* See idl_iter.h. The one difference from the plant above is WHERE the cursor starts: the @@iterator read has
   already happened, in the union algorithm that chose this arm, so re-running it here would be the page's
   getter called twice for one conversion. */
void iter_cursor_init_from_method(JSContext *ctx, IterCursor *c, JSValue method)
{
    DCHECK(JS_IsFunction(ctx, method),
           "an iterable cursor was planted with an @@iterator that is not callable — ECMAScript's GetMethod "
           "answers undefined for null and undefined and throws a TypeError for anything else, so the caller "
           "has already decided this and there is nothing here to fall back to");
    iter_cursor_init(c);   /* MEMSETS, and states the empty-slot invariant at this line */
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

/* The declaration above discharged, and nothing restated. §6.2's own conversion releases a cursor MID-walk (the
   previous pair's iterator, before the next pair's), which is why this stays a function; a machine whose `visit`
   names a cursor must not call it at a teardown, because the teardown discharges the same declaration. */
void iter_cursor_release(JSContext *ctx, IterCursor *c)
{
    iter_cursor_visit(ctx, c, JS_StepFreeVisitor());
}

int iter_cursor_run(JSContext *ctx, JSStepHdr *h, IterCursor *c, JSValueConst src,
                           JSValue in, JSValue **out_cb, int *out_argc)
{
    int r;

    /* A CURSOR THAT ANSWERED `done` IS FINISHED AND HOLDS NOTHING, so re-running it would call an UNDEFINED
       `next`. Web IDL §3.2.21.1 Creating a sequence from an iterable step 3.2 RETURNS on done, so no caller has
       a reason to; this is the assert that says so rather than a phase that lets it through. `done` is 0 at
       every park (it is written only where the loop either continues or ends), so a resume reaches this. */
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
        /* GetIterator step 1.b is a SECOND step past GetMethod, and only here: this cursor iterates
           unconditionally, so an ABSENT @@iterator is its own TypeError, while §3.2.25's union reads the same
           0 as "take the other arm". The cursor keeps `iterfn` on either throw — its `visit` names it. */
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
        c->done = JS_ToBool(ctx, d);
        JS_FreeValue(ctx, d);
        if (c->done) {
            /* THE WALK IS OVER, SO WHAT DROVE IT IS RELEASED HERE — at the one place `done` is decided, and not
               left for the owner. Web IDL §3.2.21.1 Creating a sequence from an iterable step 3.2 is "If next
               is done, then return an IDL sequence value of type sequence<T> of length i", whose tail names
               the elements already collected: it RETURNS, so from this step on the algorithm cannot observe the
               iterator record, the `next` method, the last iterator result or the last element pulled, and a
               cursor that goes on holding them is holding five references nothing will ever ask for.
               LEAVING THEM FOR THE OWNER WAS THE LEAK, and the reason it was invisible is that the owner is
               usually right: a step machine's `visit` names the cursor, so a teardown frees it. What no owner
               survives is being REUSED — a completed argument-position sequence followed by the DICTIONARY at
               the next declared position, whose §3.2.17 walk plants the same cursor and memsets what was left
               on it. Released here, there is nothing for any reuse to drop, and the plant's own assert then
               covers the only remaining loaded state, which is a walk that stopped EARLY.
               `done` and the phase are not values and survive this — the release names slots only, so the
               caller's `if (cursor.done)` still reads 1. */
            iter_cursor_release(ctx, c);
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
    c->phase = IT_CALL_NEXT;   /* the next call resumes the loop, not the setup */
    return 0;
}



/* ---- §3.2.23 "Records — record<K, V>"'s *convert a JavaScript value to record* --------------------------
 *
 * THE SECTION HOLDS TWO SIBLING TOP-LEVEL LISTS and the standard NAMES them — *convert a JavaScript value to
 * record* and *convert a record to a JavaScript value* — so a bare "step N" here would be ambiguous between
 * two different algorithms rather than merely imprecise. Every citation below names the algorithm. Steps were
 * counted off the fetched text with LIST DEPTH TRACKED: five top-level steps, the loop being step 4. */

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
        lv = JS_GetPropertyStr(ctx, c->keys, "length");   /* the engine's own array; nothing of the page's */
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
            /* *convert a JavaScript value to record* step 4.2: present AND enumerable, or the key is not
               part of the record. The descriptor is the engine's own object, so reading it reaches nothing
               of the page's.
               THE NUMBER HERE WAS 5.2 AND THE HEADER'S WAS 4.2.1 — one sentence about one algorithm, written
               twice, disagreeing. §3.2.23's JavaScript-to-record list has FIVE top-level steps and the loop
               is step 4, so the header was right; and the section holds TWO sibling algorithms, which is why
               the citation now NAMES the one it means rather than trusting a bare number to pick. */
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
            if (r > 0) return r;            /* parked ON THIS KEY; the resume comes back to it */
            if (r < 0) return -1;
        }
        c->i++;
        c->phase = RC_NEXT_KEY;
        return 0;
    }
}

/* ---- §3.7.9.1's default iterator object ------------------------------------------------------------------- */

#include "core/idl_args.h"
#include "core/idl_name_chain.h"
#include "core/realm.h"
#include "solver/c_alloc.h"
#include "solver/cow.h"

enum { PAIR_KEYS = 0, PAIR_VALUES, PAIR_ENTRIES };

/* One declared interface. There are as many as there are `iterable<>` interfaces, which is a handful, so the
   table is fixed and full is a DCHECK rather than a growth path nobody exercises. */
#define IDL_PAIR_ITER_MAX 8
typedef struct {
    const IdlPairIterOps *ops;
    /* core/platform.c's ROW that gives this interface's state back, kept so idl_pair_iter_release names the
       same row the declaration did rather than one its caller spells a second time. */
    const char *component;
    /* THE DECLARATION'S `what`, HELD HERE BECAUSE core/agent_state.h STORES THE POINTER AND NEVER THE TEXT,
       and it is read at the release column — long after any buffer the declaration had on its stack. It
       names the STANDARD as well as the state, which is what that header asks of a SUB-COMPONENT: this file
       has no row, so the report a reader meets is headed by somebody else's. It is NOT put back by the
       release: the registry still points at it while agent_state_check_released runs. */
    char      what[144];
    JSClassID class_id;
    int       foreach_stepid;
    /* §3.7.9's THREE OPERATIONS (its step 2.1-2.3 `entries`, `keys` and `values`), declared with the interface rather than minted at each install. A pool entry
       is an AGENT registration and the pool is SEALED once the agent's realms start building: minting here per
       realm aborted the second realm with the member's name ("keys"), which is the seal doing its job. */
    int       id_keys, id_values, id_entries;
    int       id_next;   /* §3.7.9.2's `next`, a step member over the same pool */
} IdlPairIface;

static IdlPairIface g_pair[IDL_PAIR_ITER_MAX];
static int g_pair_n;
/* HOW MANY OF THE g_pair_n DECLARED INTERFACES HAVE GIVEN THEIR DECLARATION BACK. The table is reset by the
   LAST of them and not by each — core/events/message_port.c's live-port table is released by the last port
   for the same reason — because a release that reset the count would leave every handle a LATER release
   still holds pointing past the end, and idl_pair_iter_release's own bounds check would then fire on a
   correct teardown. It needs no declaration of its own: it returns to 0 in the same line that resets the
   count, and a teardown that drops one row's release leaves that row's CLASS ID set for
   agent_state_check_released to find, which is the forcing function this must not stand in front of. */
static int g_pair_released;

/* §3.7.9.1's iterator object: the TARGET and an INDEX, not a snapshot, so a list mutated between steps is seen.
   `target` IS THIS RECORD'S ONE OWNED VALUE, AND IDL_PAIR_ITER_VALS BELOW IS THE ONE STATEMENT OF THAT rather
   than a note on a field — solver/cow.h's `val_off`, which it is, names THREE consumers here and this record
   has all three: idl_pair_iter_finalizer FREES it, idl_pair_iter_gc_mark WALKS it, and idl_pair_iter_of's
   capture DUPS it into the flow's delta. cow.h names a FOURTH, the WRITE, which this record has none of, and
   that is VERIFIED at this record rather than inherited from that paragraph: `target` is assigned at exactly
   one line, in js_idl_pair_make, and that line stands ahead of the same function's JS_SetOpaque — which is
   precisely the INITIALIZATION cow.h's cow_record_set paragraph excludes, since before JS_SetOpaque the
   collector cannot reach the record and there is no previous value to release. An assignment added anywhere
   else is owed cow_record_set. So a second JSValue added here is owed all four, and the MARK is the one it is
   likeliest to be denied — the dup and the free are each one line from the field's own use, while the mark is
   the only reading whose absence nothing in this component reports. */
typedef struct {
    JSValue target;   /* §3.7.9.1's "target" — the object this iterator iterates (OWNED) */
    int index;        /* §3.7.9.1's "index" — PER-FLOW state; see the layout and idl_pair_iter_of below */
    int kind;         /* PAIR_KEYS / PAIR_VALUES / PAIR_ENTRIES */
    int iface;        /* the g_pair handle of the interface this iterator was minted for */
} IdlPairIter;

/* `val_off` IS A REFERENCE-COUNT CONTRACT AND NOT THE CAPTURE'S EXTENT, which is the one thing a reader of
   this record has to get right, because the two answers differ here and the wrong one looks like a gap:
   cow_state_save memcpy's `rec->size` BYTES and only then dups each named value, so `index` — the per-flow
   cursor this record time-travels FOR — rides the byte copy and is fully covered by a layout naming `target`
   alone. Reaching for cow_capture_host_state to "also" cover it would be the POD-LATCH primitive on a record
   that holds a JSValue, whose memcpy makes a reference it does not count, and a second capture of this same
   entry besides. RETIREMENT: this note goes when cow.h's own type states the captured extent separately from
   the owned list, because the mistake is then unspellable rather than merely warned against. */
#define IDL_PAIR_ITER_OFF(f) (uint16_t)offsetof(IdlPairIter, f)
static const uint16_t IDL_PAIR_ITER_VALS[] = { IDL_PAIR_ITER_OFF(target) };
static const CowRecord IDL_PAIR_ITER_REC = { sizeof(IdlPairIter), IDL_PAIR_ITER_VALS,
                                             (int)(sizeof IDL_PAIR_ITER_VALS / sizeof *IDL_PAIR_ITER_VALS) };

/* THE RECORD IS REACHED WITHOUT READING THIS FILE'S TABLE, and that is the whole of why this is not the loop
   it was. core/agent_state.h states the rule by name — a finalizer reads NO static its own release resets, and
   reaches its record with JS_GetAnyOpaque, because the collector dispatched HERE THROUGH THE CLASS, so the id
   is a fact it already has and must not look up. The loop looked every class id up in `g_pair`, so the day
   those ids become declared agent state (they are minted here and declared to nobody — see the mint below)
   the owning row's `agent_state_undo` zeroes them, `JS_GetOpaque(val, 0)` answers NULL for every entry, and
   this function returns having freed NOTHING: every live iterator's target and its malloc'd record leak, in a
   teardown where the undos have already run and JS_FreeRuntime has not. That order is not a hazard to argue
   about — engine/host/main.c runs platform_agent_free (every undo) and only then JS_RunGC and JS_FreeRuntime
   (every mark and every finalizer: JS_RunGC IS the mark phase, so the ids are as gone for one as for the other).
   `g_pair_n` IS NOT CONSULTED EITHER, WHICH MATTERS FOR THE SAME REASON ONE LEVEL OUT: a table reset would
   make the loop walk zero entries and free nothing, so the count was a second static this function's answer
   depended on. It now depends on none.
   IT IS NOT THE BRAND CHECK AND MUST NOT BE READ AS ONE. idl_pair_iter_of below keeps the class-id comparison
   deliberately: its operand is a `this_val` the PAGE chose, so JS_GetAnyOpaque there would hand back a
   stranger's opaque as an IdlPairIter. Here every object that arrives is one this file minted, because
   idl_pair_iter_finalizer and idl_pair_iter_gc_mark are installed on no other class. A NULL opaque is still
   possible and still answered: js_idl_pair_make builds the object before it allocates the record, so an OOM
   between the two leaves one finalizable with nothing in it. */
static void idl_pair_iter_finalizer(JSRuntime *rt, JSValue val)
{
    JSClassID cid;
    IdlPairIter *it = JS_GetAnyOpaque(val, &cid);

    if (it) { JS_FreeValueRT(rt, it->target); c_free_record(it); }
}

/* THE OTHER READING OF THE SAME OWNERSHIP, AND THE ONE WHOSE ABSENCE IS SILENT. `target` is a COUNTED
   reference that lives nowhere the collector can see — not a property, not a slot, only the malloc'd record
   behind the class opaque — so a class declaring the free and not the walk does not merely under-report: an
   unmarked child keeps the internal reference gc_decref exists to subtract, gc_scan then reads the target as
   rooted from OUTSIDE the heap, and NEITHER object is ever collected. A page builds the cycle in one line,
   because §3.7.9's iterator is reachable from the very object it holds: `h.it = h.entries()`. The failure
   cannot surface here, which is the whole reason it needs saying at the entry rather than at the leak —
   idl_pair_iter_finalizer is exactly the entry that stops running, so the component that owns the defect is
   the one component guaranteed to stay quiet about it, and what names it is run-test262's gc_obj_list walk in
   JS_FreeRuntime, a whole run later and pointing at no component at all.
   Everything the banner over idl_pair_iter_finalizer establishes is established for this entry by the same
   sentences and is not restated: the record is reached with JS_GetAnyOpaque because the collector dispatched
   here THROUGH the class, no static this file's release resets is consulted, and the NULL is the same NULL
   from the same OOM window and is answered rather than asserted. */
static void idl_pair_iter_gc_mark(JSRuntime *rt, JSValueConst val, JS_MarkFunc *mark_func)
{
    JSClassID cid;
    IdlPairIter *it = JS_GetAnyOpaque(val, &cid);

    if (it) JS_MarkValue(rt, it->target, mark_func);
}

/* The declared interface whose instance `v` is, or NULL. */
static const IdlPairIface *idl_pair_iface_of(JSContext *ctx, JSValueConst v)
{
    int i;
    for (i = 0; i < g_pair_n; i++)
        if (g_pair[i].ops->count(ctx, v) >= 0) return &g_pair[i];
    return NULL;
}

/* The record's write accessor, and its only accessor. `index` is per-flow state behind a class opaque, so its
   write is seen by no property hook; two arms of a fork sharing one iterator would step one cursor and each see a
   proper subset of the pairs. js_idl_pair_next is the only caller and holds the only write to `index`, so it
   captures the record before answering it; the finalizer and the gc_mark reach theirs with JS_GetAnyOpaque. */
static IdlPairIter *idl_pair_iter_of_for_write(JSValueConst v)
{
    int i;
    for (i = 0; i < g_pair_n; i++) {
        IdlPairIter *it = JS_GetOpaque(v, g_pair[i].class_id);
        if (it) { cow_capture_host_record(v, it, &IDL_PAIR_ITER_REC); return it; }
    }
    return NULL;
}

/* THE QUESTION next AND forEach BOTH ASK OF A TARGET WHOSE PAIRS ARE UNKNOWN: §3.7.9.2's nextSteps step 10 and
   §3.7.9 forEach's loop compare an index with the length of the value pairs to iterate over, and that length is
   a fact about the unknown. One predicate for both, so an answer recorded in one replays in the other. Outcome
   0 is "no pair there", so a walk with no forking policy ends the iteration rather than asserting a pair. */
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
    int n, example_n = -1;
    bool more;

    (void)argc; (void)argv; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);   /* this machine makes no request that delivers a value */
    *presult = JS_UNDEFINED;
    DCHECK(hdr->stage == PAIR_NEXT_READ, "§3.7.9.2's nextSteps resumed at a stage it does not have");
    it = idl_pair_iter_of_for_write(hdr->this_val);
    if (!it) {
        JS_ThrowTypeError(ctx, "not an iterator of this interface");
        return JS_STEP_ABRUPT;
    }
    f = &g_pair[it->iface];
    n = f->ops->count(ctx, it->target);
    DCHECK(n >= 0, "an iterator outlived the object it holds a reference to");
    if (f->ops->unknown) unk = f->ops->unknown(ctx, it->target, &example_n);
    if (!JS_IsUndefined(unk)) {
        int rc = pair_iter_ask(ctx, hdr, &s->key, unk, example_n, it->index, PAIR_NEXT_ALGORITHM, &more);
        if (rc) return rc;   /* parked at the fork */
    } else {
        more = it->index < n;
    }
    if (!more) {
        *presult = pair_iter_result(ctx, JS_UNDEFINED, true);
        return JS_IsException(*presult) ? JS_STEP_ABRUPT : JS_STEP_DONE;
    }
    if (!JS_IsUndefined(unk)) f->ops->unknown_pair(ctx, it->target, it->index, &key, &value);
    else                      f->ops->pair(ctx, it->target, it->index, &key, &value);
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

/* magic packs the interface handle and the kind, because one C function serves every declared interface. */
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
        /* §3.7.9.2's ITERATOR PROTOTYPE OBJECT IS THIS REALM'S — it inherits %IteratorPrototype%, which is a
           per-realm intrinsic, so one shared object would give a child document's `h.entries()` the parent's
           iterator helpers and answer `instanceof` across a boundary. */
        JSValue iproto = JS_GetClassProto(ctx, f->class_id);
        DCHECK(!JS_IsNull(iproto), "an iterable<>'s iterator was minted in a realm that never ran its install");
        obj = JS_NewObjectProtoClass(ctx, iproto, f->class_id);
        JS_FreeValue(ctx, iproto);
    }
    if (JS_IsException(obj))
        return obj;
    it = c_alloc_record(sizeof *it);   /* a record the capture opens to a flow's writes (solver/c_alloc.h) */
    it->target = JS_DupValue(ctx, this_val);
    it->kind = kind;
    it->iface = iface;
    JS_SetOpaque(obj, it);
    return obj;
}

/* §3.7.9 forEach(callback, thisArg): the callback is the PAGE'S CODE, called once per pair with
   (value, key, this) — so this is a step machine with a call request, exactly like an event dispatch. Running
   it from a C loop is the drive-to-completion the engine aborts on. The pairs are recomputed at each step, so
   a callback that appends is seen by the steps after it. */
typedef struct {
    JSStepHdr hdr;
    uint8_t   cphase;   /* the call request's own phase */
    int       i;        /* THE RESUME POINT: the pair being handed to the callback */
    /* 2 + argc, which the call request states and which is NOT the argument count: [this, callback] and then
       the three the spec passes (value, key, target). */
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

/* WHERE THIS MACHINE RESTS. §3.7.9's forEach is EIGHT steps whose last is a While loop of four, and only one
   of those four can suspend — step 8.2's invocation of the callback — so the whole walk is that one stage,
   with `i` as its cursor. Step 8.3's re-read of the pairs is why `count` is asked again on every entry rather
   than once.
   THE SUB-NUMBERS ARE THE While's, counted off the fetched text with list depth tracked: the loop is step 8
   and holds exactly one list, so 8.1-8.4 name one thing each. They read 4.1-4.4 here until a depth-tracked
   count was run against the spec — a flat `<li>` count promotes the four sub-items to peers and shifts every
   number after them. */
#define PAIR_FOREACH_STAGES(X) \
    X(PAIR_FOREACH_INVOKE, \
      "Web IDL §3.7.9 forEach(callback, thisArg) steps 8.1-8.4 (invoke callback with the pair's value, its " \
      "key and the object; the pairs are re-read afterwards because the callback may have changed them)")
enum { PAIR_FOREACH_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const PAIR_FOREACH_STEPS[] = { PAIR_FOREACH_STAGES(JS_STEP_STAGE_LABEL) NULL };

static int js_idl_pair_foreach_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    IdlPairForEachState *s = st;
    /* WHICH INTERFACE THE RECEIVER BELONGS TO comes from the RECEIVER. One static def serves every interface,
       so its `arg` is the same for all of them — reading the interface off it made URLSearchParams.forEach
       run as Headers.forEach and throw "not a Headers". This is the same defect the body readers had, and it
       has the same fix: ask the value, not the definition. */
    const IdlPairIface *f = idl_pair_iface_of(ctx, s->hdr.this_val);
    JSValueConst fn = step_arg(&s->hdr, 0), this_arg = step_arg(&s->hdr, 1);
    JSValue ignored;
    int r, k, n;

    DCHECK(s->hdr.stage == PAIR_FOREACH_INVOKE,
           "an iterable<>'s forEach resumed at a stage §3.7.9 does not have");
    if (s->cphase == 0 && s->i == 0)
        for (k = 0; k < PAIR_FOREACH_CB_SLOTS; k++) s->cb[k] = JS_UNDEFINED;   /* a zeroed state reads as INTEGER 0 */
    if (!f) {
        JS_FreeValue(ctx, cb_result);
        JS_ThrowTypeError(ctx, "forEach was called on something that is not an iterable interface");
        return JS_STEP_ABRUPT;
    }
    if (!JS_IsFunction(ctx, fn)) {
        JS_FreeValue(ctx, cb_result);
        JS_ThrowTypeError(ctx, "%s.forEach requires a callback", f->ops->iface);
        return JS_STEP_ABRUPT;
    }
    for (;;) {
        JSValueConst args[3];
        JSValue key, value;
        JSValueConst unk = JS_UNDEFINED;
        int example_n = -1;
        n = f->ops->count(ctx, s->hdr.this_val);
        if (f->ops->unknown) unk = f->ops->unknown(ctx, s->hdr.this_val, &example_n);
        /* Over unknown pairs the loop test is the ask, put once per index before the callback is issued; a
           resume mid-callback (cphase != 0) is on an index whose pair this flow already answered exists. */
        if (JS_IsUndefined(unk) && s->i >= n) { JS_FreeValue(ctx, cb_result); return JS_STEP_DONE; }
        if (s->cphase == 0 && !JS_IsUndefined(unk)) {
            bool more = false;
            r = pair_iter_ask(ctx, &s->hdr, &s->key, unk, example_n, s->i,
                              "Web IDL §3.7.9 forEach(callback, thisArg)", &more);
            if (r) { JS_FreeValue(ctx, cb_result); return r; }
            if (!more) { JS_FreeValue(ctx, cb_result); return JS_STEP_DONE; }
        }
        if (s->cphase == 0) {
            /* the operands are built fresh each entry; step_call_run dups them into its own buffer */
            if (!JS_IsUndefined(unk)) f->ops->unknown_pair(ctx, s->hdr.this_val, s->i, &key, &value);
            else                      f->ops->pair(ctx, s->hdr.this_val, s->i, &key, &value);
            args[0] = value; args[1] = key; args[2] = s->hdr.this_val;
            r = step_call_run(ctx, &s->cphase, STEP_CB(s->cb), fn, this_arg, 3, args, cb_result, &ignored,
                              out_cb, out_argc);
            JS_FreeValue(ctx, key);
            JS_FreeValue(ctx, value);
        } else {
            /* THE ARGC MUST MATCH ON RESUME. step_call_run's buffer is 2 + argc slots and the resume half reads
               it back at that width, so handing it 0 here left the call half-built and the machine parked for
               ever — visible only as a runtime that would not tear down, because a parked flow holds its
               receiver. The operands are already in the buffer; NULL says "do not rebuild them". */
            r = step_call_run(ctx, &s->cphase, STEP_CB(s->cb), fn, this_arg, 3, NULL, cb_result, &ignored,
                              out_cb, out_argc);
        }
        cb_result = JS_UNDEFINED;
        if (r > 0) return r;          /* parked ON THIS PAIR; the callback's own body suspends and resumes */
        if (r < 0) return JS_STEP_ABRUPT;
        JS_FreeValue(ctx, ignored);   /* §3.7.9 forEach step 8.2 discards the callback's return value */
        s->i++;
    }
}

int idl_pair_iter_declare(JSContext *ctx, const char *component, const IdlPairIterOps *ops)
{
    JSRuntime *rt = JS_GetRuntime(ctx);
    int handle = g_pair_n;
    IdlPairIface *f;
    JSClassDef def;
    char name[64];
    static JSTrampStepDef foreach_def = {
        sizeof(IdlPairForEachState), js_idl_pair_foreach_step, NULL, 0,   /* forEach returns undefined */
        .visit = js_idl_pair_foreach_visit,
        .algorithm = "Web IDL §3.7.9 forEach(callback, thisArg) of an iterable<> interface",
        .steps = PAIR_FOREACH_STEPS
    };

    DCHECK(g_pair_n < IDL_PAIR_ITER_MAX,
           "more iterable<> interfaces were declared than this table holds — grow it, the count is fixed "
           "because the platform's is");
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
    /* THE RETURN IS READ, AND A `CHECK` IS WHAT IT IS READ WITH. JS_NewClass answers -1 on three states and
       every one of them is fatal in production: an id past the 16-bit class space, an OOM in any of the three
       reallocs JS_NewClass1 makes, and — the one this file can actually reach — AN ID THIS RUNTIME HAS ALREADY
       REGISTERED. That last arm is why it is not a DCHECK. `JS_NewClassID` mints only when the slot it is
       handed reads 0 and otherwise RETURNS THE NUMBER IT WAS GIVEN, and nothing in this file ever puts
       `f->class_id` back, so a second agent in one process arrives here with the FIRST agent's id — a number
       the new runtime's allocator, which restarts at JS_CLASS_INIT_COUNT, is going to hand to somebody else.
       Ignored, the two outcomes are a silent -1 leaving `f->class_id` naming a class this file did not declare
       (its finalizer is another component's, so `JS_GetOpaque` answers with that component's record and
       `JS_SetClassProto` overwrites that component's per-realm prototype), or a success that makes the LATER
       claimant of the same number the one that fails. Both are type confusion across a component boundary,
       which is core/check.h's data-integrity entry rather than a should-never-happen about this engine's own
       logic — so it must not be compiled out.
       IT IS ALSO THE SPELLING THE SIBLING ALREADY USES for the identical call, which is what makes this a
       route to a canonical answer rather than a second correct one: core/idl_async_iter.c checks this return
       on both of its class registrations.
       IT CANNOT FIRE ON THE FIRST AGENT OF A PROCESS, which is every host today: the slot starts at 0, the id
       is minted fresh, and a fresh id is by construction one no runtime has registered. So this is not a
       behaviour change for anything that runs now — it is what makes the SECOND agent loud instead of
       silently branded. */
    CHECK(JS_NewClass(rt, f->class_id, &def) == 0,
          "an iterable<>'s iterator class could not be declared — if this is the second agent of one process, "
          "the id is the FIRST agent's: the declaration below is what gives it back, so reaching this with a "
          "carried id means that row's release ran without idl_pair_iter_release (core/agent_state.h, and "
          "core/idl_async_iter.c for the shape)");
    /* THE MINT IS DECLARED ON THE LINE THAT MAKES IT, and under the INTERFACE'S row rather than any of this
       file's: core/platform.c calls no entry here, so this is a sub-component in core/agent_state.h's sense
       and the name is the row whose release reaches it. `what` names the standard because the report a reader
       meets is headed by that row, which does not lead here.
       IT IS agent_state_class AND NOT agent_state_zeroed OVER THE RECORD, though this record is a static
       aggregate with no initialiser and that entry was written for exactly such a table. Only SLOT_CLASS and
       SLOT_REALM are summed by agent_state_class_id_count, and that sum is the left-hand side of the identity
       core/platform.c brackets this column with against JS_ClassIDsMinted — so a zeroed declaration would be
       reset and checked like any other and would still leave that identity short by one per interface, which
       is the one reading it exists to get right. */
    /* IT NAMES BOTH ROLES, AND §3.7.9.1 FIRST, BECAUSE THE CLASS IS THE OBJECT'S AND NOT THE PROTOTYPE'S.
       §3.7.9.2 is `Iterator prototype object` and this id merely CARRIES one, in the per-context slot
       JS_SetClassProto fills; what it BRANDS is §3.7.9.1's `Default iterator objects`, which is what every
       JS_GetOpaque against it is asking about. Naming the prototype alone would have aimed the one sentence a
       teardown report shows at the half of the id that is not the reason it exists. */
    snprintf(f->what, sizeof f->what,
             "Web IDL §3.7.9.1's %s default iterator object class — its brand, and §3.7.9.2's per-realm "
             "iterator prototype slot", ops->iface);
    agent_state_class(component, &f->class_id, f->what);

    f->foreach_stepid = JS_RegisterStepDef(rt, &foreach_def);
    CHECK(f->foreach_stepid >= 0, "no step id for an iterable<>'s forEach");
    {
        static const IdlArgType NONE[1] = { IDL_ANY };
        f->id_keys    = idl_method_id(ctx, NONE, 0, js_idl_pair_make, (handle << 2) | PAIR_KEYS);
        f->id_values  = idl_method_id(ctx, NONE, 0, js_idl_pair_make, (handle << 2) | PAIR_VALUES);
        f->id_entries = idl_method_id(ctx, NONE, 0, js_idl_pair_make, (handle << 2) | PAIR_ENTRIES);
        f->id_next    = idl_method_id_step(ctx, NONE, 0, NULL, 0, &PAIR_NEXT_DECL, handle);
    }
    g_pair_n++;
    /* ONE ENTRY IN core/realm.h's LIST FOR EVERY iterable<>, declared with the first of them — the list is run
       after all the declarations are in, so the one install below builds every declared interface's iterator
       prototype and a component added later needs no entry of its own. */
    if (handle == 0)
        realm_declare_intrinsic(idl_pair_iter_install_protos);
    return handle;
}

/* THE DECLARATION GIVEN BACK — the claim that the owning row's cascade reached THIS file, plus the one piece
 * of bookkeeping that is this file's own.
 *
 * IT MAKES THE CLAIM AND RESETS NO SLOT, which is core/agent_state.h's contract for agent_state_reached: the
 * undo is the one reset, computed from the registry that already holds this slot's address and kind, and a
 * reset here as well would be the second resetter that header exists to stop being kept by hand.
 * core/html/element_internals.c's release says the same thing in its own words for the same reason.
 *
 * AND IT HAS TO LIVE HERE RATHER THAN IN THE FOUR CALLERS, which is not a convenience: agent_state_reached
 * matches a slot by the DECLARING FILE recorded at the declaration, so the claim is about the file the macro
 * is EXPANDED IN. Spelled in core/fetch/headers.c it would set `reached` on headers.c's own slots — which are
 * exempt anyway, being declared in the file the undo stands in — and would leave the slot above untouched, so
 * `headers`'s undo would refuse to put it back and name this file as the one that had not spoken. The four
 * callers therefore call this, and this calls agent_state_reached.
 *
 * THE COUNT, AND WHY IT IS RESET BY THE LAST RELEASE. `g_pair_n` is one object shared by every declared
 * interface, so no row may declare it (see idl_iter.h's residual) and no row's undo can put it back. Resetting
 * it at each release would leave a handle a later release still holds pointing past the end and the bounds
 * check below would fire on a correct teardown; resetting it at none leaves a second agent's first interface
 * handed a handle the first agent's declarations already used. */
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

/* §3.7.9.2's ITERATOR PROTOTYPE OBJECTS, FOR ONE REALM — one per declared iterable<>, and §3.7.11.2's for a
 * declared maplike<>.
 *
 * THE TWO SECTIONS NAME DIFFERENT INTRINSICS AND DIFFERENT TAGS, which is the whole of what `ops->maplike`
 * decides and is not a detail: §3.7.9.2 "Iterator prototype object" says "The [[Prototype]] internal slot of an
 * iterator prototype object must be %Iterator.prototype%" and gives the object a @@toStringTag of the interface
 * name plus " Iterator", while §3.7.11.2 "%Symbol.iterator%" builds the iterator with
 * `CreateIteratorFromClosure(closure, "%MapIteratorPrototype%", %MapIteratorPrototype%)` — so a maplike's
 * iterator is a MAP ITERATOR, tagged `Map Iterator` by that intrinsic itself, and nothing here re-declares it.
 *
 * A MAPLIKE'S `next` IS STILL THIS FILE'S, and that is a fact about the ENGINE rather than about the spec.
 * ECMAScript states %MapIteratorPrototype%.next over a generator brand; this engine implements a map iterator
 * natively (JS_CLASS_MAP_ITERATOR, `u.map_iterator_data`), so the inherited `next` refuses an object that is not
 * one of its own. The per-interface prototype below therefore chains TO the intrinsic and defines a `next` that
 * resumes this file's cursor — which is what makes the object a Map Iterator to every observation a page can
 * make of it while keeping the resumption the interface's.
 * THE RESIDUAL THAT LEAVES: `Object.getPrototypeOf(m.entries())` is this per-interface object and not
 * %MapIteratorPrototype% itself, where §3.7.11.2's CreateIteratorFromClosure names the intrinsic directly. The
 * next diff closes it by giving quickjs a map-iterator whose resumption a host can supply, so the shim is not
 * needed at all; its absence shows as a page comparing that prototype against
 * `Object.getPrototypeOf(new Map().entries())` and getting false where a browser answers true, and as
 * `Object.getOwnPropertyNames` of it holding `next`. What is NOT affected is the tag or the helper surface,
 * both of which are inherited. */
void idl_pair_iter_install_protos(JSContext *ctx)
{
    int i;

    for (i = 0; i < g_pair_n; i++) {
        IdlPairIface *f = &g_pair[i];
        /* §3.7.9.2: the ITERATOR PROTOTYPE OBJECT inherits from %IteratorPrototype%. That is where `@@iterator`
           returning `this` comes from (so `for (const e of h.entries())` works) and where the ES2025 iterator
           helpers come from, so none of that is re-declared here. A maplike takes §3.7.11.2's intrinsic
           instead, which inherits %IteratorPrototype% in turn and so carries the same surface. */
        JSValue intrinsic = f->ops->maplike ? JS_GetMapIteratorPrototype(ctx) : JS_GetIteratorPrototype(ctx);
        JSValue proto = JS_NewObjectProto(ctx, intrinsic);
        char name[64];

        JS_FreeValue(ctx, intrinsic);
        CHECK(!JS_IsException(proto), "an iterator prototype object could not be allocated");
        snprintf(name, sizeof name, "%s Iterator", f->ops->iface);
        /* §3.7.9.2 gives `next` all three attributes — ENUMERABLE included, unlike an interface prototype's. */
        idl_install_method(ctx, proto, "next", f->id_next);
        /* §3.7.11.2 DECLARES NO TAG OF ITS OWN, because %MapIteratorPrototype% already carries `Map Iterator`
           and the iterator INHERITS it. Defining the interface's name here would shadow the intrinsic's and
           make `String(m.entries())` read a string no browser produces. */
        if (!f->ops->maplike)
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
    /* ONE forEach def serves every interface; `arg` is which one, read off the header by the step. */
    idl_install_step_method(ctx, proto, "forEach", 1, g_pair[handle].foreach_stepid);
    /* §3.7.9 step 2.1 and §3.7.12.2: @@iterator on the interface IS `entries` for an `iterable<K, V>` and `values` for a
       `setlike<V>` — the SAME function object either way, so `h[Symbol.iterator] === h.entries` (or
       `=== s.values`) the way the spec states it. Which one comes off the declaration, not off the caller. */
    entries = JS_GetPropertyStr(ctx, proto, g_pair[handle].ops->setlike ? "values" : "entries");
    JS_DefinePropertyValue(ctx, (JSValue)proto, JS_DupAtom(ctx, JS_WellKnownSymbolAtom(JS_WKS_ITERATOR)),
                           entries, JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE);
}


