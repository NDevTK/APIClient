/* WEB IDL §3.7.10's DEFAULT ASYNCHRONOUS ITERATOR OBJECT — see core/idl_async_iter.h for what it is and why it
 * is shared. This file is §3.7.10, §3.7.10.1 and §3.7.10.2 and nothing else: the three members an
 * `async_iterable<>` declaration puts on the interface prototype object, the object they hand out, and that
 * object's prototype with its `next` and its `return`. What is ITERATED is entirely the component's — §2.5.10
 * requires the prose accompanying such an interface to define "get the next iteration result", and this file
 * calls it. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/idl_args.h"
#include "core/idl_async_iter.h"
#include "solver/c_alloc.h"
#include "solver/cow.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* §3.7.10.1's KIND — "the iteration kind". §3.7.10 mints "key" for `keys`, "value" for `values` and "key+value"
   for `entries` (and for %Symbol.asyncIterator% on a pair declaration, which IS `entries`). */
enum { AIT_KIND_KEY = 0, AIT_KIND_VALUE, AIT_KIND_KEYVALUE };

/* THE SEVEN ENTRIES §3.7.10.2's TWO ALGORITHMS ARE MADE OF. Five of them are built-in function objects the
   standard creates INSIDE those algorithms — `nextSteps`/`returnSteps` reached as an onSettled reaction, and
   the fulfil/reject handlers — so each is reached as a promise reaction, which is what a step closure is for.
   They share one step function because they share one algorithm; WHICH entry this is rides on the definition's
   `arg` beside the interface handle, and there is one definition per (interface, entry) because that is what
   makes step 7's "is object a default asynchronous iterator object FOR INTERFACE" answerable at all:
   `A.prototype.next.call(bAsyncIterator)` must reject even though the receiver is a perfectly good iterator of
   another interface, and a definition shared across interfaces could not tell. */
enum {
    AIT_NEXT = 0,      /* §3.7.10.2's `next` */
    AIT_RETURN,        /* §3.7.10.2's `return` */
    AIT_RUN_NEXT,      /* next step 10.2's onSettled — nextSteps, reached once the ongoing promise settled */
    AIT_RUN_RETURN,    /* return step 10.2's onSettled — returnSteps, likewise */
    AIT_FULFILL,       /* next step 8.6's onFulfilled over step 8.5's fulfillSteps */
    AIT_REJECT,        /* next step 8.8's onRejected over step 8.7's rejectSteps */
    AIT_RET_FULFILL,   /* return step 13's onFulfilled over step 12's fulfillSteps */
    AIT_OP_N
};

/* One declared interface. There are as many as the platform has `async_iterable<>` declarations, which is a
   handful, so the table is fixed and full is a DCHECK rather than a growth path nobody exercises. */
#define IDL_ASYNC_ITER_MAX 8

typedef struct {
    const IdlAsyncIterOps *ops;
    /* core/platform.c's ROW NAME, handed over by the declaring component — see idl_async_iter.h. It is kept
       rather than re-derived because the RELEASE needs it and the release is given only a handle: the slot
       below is declared under this name, so the claim that the cascade reached it must carry the same one. */
    const char *component;
    JSClassID class_id;                 /* the iterator object's class, and its per-realm prototype slot */
    int       stepid[AIT_OP_N];
    int       id_keys, id_values, id_entries;
    /* THE TWO JOINED STAGE LISTS — this file's stages followed by the component's, one for each machine that
       hosts one of its algorithms. Owned here and freed with the declarations, because the definitions BORROW
       them: JS_RegisterStepDef requires a definition to outlive the runtime, and a definition's `steps` is part
       of it. The strings are the two sides' own statics; the array naming them is this file's. */
    const char **steps;        /* AIT_STEP_LABELS + ops->steps, on §3.7.10.2's seven definitions */
    const char **init_steps;   /* AIM_STEP_LABELS + ops->init_steps, handed to idl_method_id_step */
} IdlAsyncIface;

static IdlAsyncIface g_async[IDL_ASYNC_ITER_MAX];
static int  g_async_n;
static bool g_async_sealed;

/* §2.5.10's END OF ITERATION, as a CLASS rather than as a value. A class id is an agent-level integer with no
   lifetime of its own, where a runtime-lifetime JSValue held in a static would be one realm's object answering
   for every document — the defect §3.7's per-realm rule names. Nothing else wears this class, so nothing a page
   can build is ever mistaken for the marker, and `undefined` stays available as a legitimate iterated value. */
static JSClassID g_end_class;

/* THE DEFINITIONS ARE STATIC STORAGE, which is what JS_RegisterStepDef requires ("BORROWED and must outlive the
   runtime"). They are FILLED at declaration rather than written out because the only field that differs among
   them is `arg`. */
static JSTrampStepDef g_defs[IDL_ASYNC_ITER_MAX][AIT_OP_N];

/* AND SO IS THE MEMBER'S — idl_method_id_step BORROWS the IdlStepDecl it is handed. One per interface, because
   the state size it declares is this interface's initialization storage. */
static IdlStepDecl g_make_decl[IDL_ASYNC_ITER_MAX];

#define AIT_HANDLE(arg) ((arg) >> 3)
#define AIT_OP(arg)     ((arg) & 7)

/* §3.7.10.1's DEFAULT ASYNCHRONOUS ITERATOR OBJECT — "an object whose [[Prototype]] internal slot is the
   asynchronous iterator prototype object for the interface", carrying the four internal values that section
   lists. `ongoing` is JS_NULL where the standard says null and never undefined, because steps 10 and 11 branch
   on exactly that. */
typedef struct {
    JSValue target;     /* "its target, which is an object whose values are to be iterated" */
    JSValue ongoing;    /* "its ongoing promise, which is a Promise or null" */
    /* The component's own per-iterator state — §2.5.10: the algorithm "receives ... the async iterator itself
       (which can be useful for storing state)". A JS VALUE, so a flow's writes to it are property writes the
       COW delta already captures and it parks to the cold tier with the flow. */
    JSValue state;
    uint8_t kind;       /* "its kind, which is the iteration kind" */
    uint8_t finished;   /* "its is finished, which is a boolean" */
    uint8_t iface;      /* which declared interface it belongs to */
} IdlAsyncIter;

#define AIT_OFF(f) (uint16_t)offsetof(IdlAsyncIter, f)
static const uint16_t AIT_VALS[] = { AIT_OFF(target), AIT_OFF(ongoing), AIT_OFF(state) };
static const CowRecord AIT_REC = { sizeof(IdlAsyncIter), AIT_VALS, (int)(sizeof AIT_VALS / sizeof *AIT_VALS) };

/* THE TWO COLLECTOR ENTRIES REACH THE RECORD WITHOUT READING THIS FILE'S TABLE, and that is the whole of why
   neither is the loop it was. core/agent_state.h states the obligation where it is created: a finalizer and a
   gc_mark run AFTER the release column, so neither may read a slot declared there — reach the record with
   JS_GetAnyOpaque, because the collector dispatched to these two functions THROUGH the class, so the id is a
   fact they already have and must not look up.
   HERE THAT WAS NOT A HAZARD TO COME, IT WAS LIVE, and the escalation is one line of this file's own
   declaration: `agent_state_class(component, &f->class_id, ...)` makes every `class_id` in `g_async` a
   SLOT_CLASS of the declaring row, and core/agent_state.c's undo writes 0 into one. main.c, test_forced.c and
   wpt_runner.c each run platform_agent_free — every undo — and only then JS_FreeRuntime, so at the moment
   either of these ran, every entry's id was already 0 and `JS_GetOpaque(val, 0)` answers NULL for every object
   there is. THE HOSTS ARE NAMED RATHER THAN COUNTED, and this sentence said "both" until the list was added
   up: a digit beside an enumeration is the half nobody sums, and `git grep -l platform_agent_free -- '*.c'`
   answers the question a number here would go stale about.
   The loop then fell off its end and the finalizer returned having freed NOTHING: §3.7.10.1's target, its
   ongoing promise, the component's own state and the record, for every iterator a page still held.
   THE gc_mark HALF WAS THE WORSE ONE, for the reason core/agent_state.h gives — an unmarked child keeps the
   internal reference gc_decref subtracts, so gc_scan reads it as rooted from outside the heap and the whole
   graph behind the target is never collected at all, silently.
   `g_async_n` IS NOT CONSULTED EITHER, ONE LEVEL OUT: idl_async_iter_free resets it, and it happens to run
   after JS_FreeRuntime in all three today — so unlike the ids it was not the live half. Dropping it anyway is
   what stops either answer depending on a teardown ORDER at all, which is a fact about this file rather than
   about whichever host links it.
   NEITHER IS THE BRAND CHECK AND NEITHER MAY BE READ AS ONE. ait_of keeps the class-id comparison
   deliberately: §3.7.10.2's `next` and `return` reach it holding `s->hdr.this_val`, so it IS step 7's "if
   object is not a default asynchronous iterator object for interface" — with `rec->iface != handle` beside it
   for the FOR-INTERFACE half — and JS_GetAnyOpaque there would hand a page's Headers iterator back as an
   IdlAsyncIter. What arrives HERE is only ever an object this file minted, because these two functions are
   installed on no other class: §2.5.10's end-of-iteration marker shares this file and carries neither.
   A NULL OPAQUE IS STILL POSSIBLE AND IS STILL ANSWERED — js_idl_async_make builds the object before it
   allocates the record, so an OOM between the two leaves one finalizable with nothing in it.
   RETIREMENT: this record goes when a check in the build refuses a read of a declared agent-state slot inside
   a function installed as a JSClassDef finalizer or gc_mark, because the rule is then true by construction and
   a reader re-derives it from the refusal instead of from here. */
static void idl_async_iter_finalizer(JSRuntime *rt, JSValue val)
{
    JSClassID cid;
    IdlAsyncIter *it = JS_GetAnyOpaque(val, &cid);

    if (it) {
        JS_FreeValueRT(rt, it->target);
        JS_FreeValueRT(rt, it->ongoing);
        JS_FreeValueRT(rt, it->state);
        c_free_record(it);
    }
}

/* THE RECORD IS A CYCLE WAITING TO HAPPEN — `for await (const [name, h] of dir)` puts the iterator inside a
   closure the target can reach — so it is marked like every other component record that holds values. It does
   NOT go through ait_of, and that reason is unchanged by the paragraph above: a COW capture during collection
   would dup values on an object being torn down. What changed is only how the record is reached. */
static void idl_async_iter_gc_mark(JSRuntime *rt, JSValueConst val, JS_MarkFunc *mark_func)
{
    JSClassID cid;
    IdlAsyncIter *it = JS_GetAnyOpaque(val, &cid);

    if (it) {
        JS_MarkValue(rt, it->target, mark_func);
        JS_MarkValue(rt, it->ongoing, mark_func);
        JS_MarkValue(rt, it->state, mark_func);
    }
}

/* The record's write accessor, and its only accessor: every caller is §3.7.10.2's machine, which writes `ongoing
   promise`, `is finished` and the component's state, so it captures the record before answering it. */
static IdlAsyncIter *ait_of_for_write(JSValueConst v)
{
    int i;

    for (i = 0; i < g_async_n; i++) {
        IdlAsyncIter *it = JS_GetOpaque(v, g_async[i].class_id);
        if (it) { cow_capture_host_record(v, it, &AIT_REC); return it; }
    }
    return NULL;
}

/* WRITE ONE OWNED SLOT OF THE RECORD, and never `JS_FreeValue(ctx, rec->ongoing); rec->ongoing = <build one>;`
   — see cow.h for the order and the defect. §3.7.10.1's `ongoing promise` is the slot that makes both sides of
   it real. The REFILL allocates: step 10.4 stores the promise JS_PerformPromiseThen just built and step 11.1
   the one an algorithm just returned, and an allocation IS a collection (js_trigger_gc has exactly one caller,
   JS_NewObjectFromShape), so a slot left naming freed storage across the build is walked by
   idl_async_iter_gc_mark and decrefs a JSObject already back on the allocator's free list. The RELEASE is the
   same hazard from the other side: giving the previous ongoing promise back can drop the last reference to a
   promise whose reaction records hold the page's own functions, and a finalizer reached that way is the page's
   platform code, which may allocate — which is why steps 8.5.1 and 8.7.1's `= JS_NULL` comes here too.
   js_idl_async_make's mint does not come here, and that is the one honest exception: it fills the record before
   JS_SetOpaque, where the collector cannot reach it and its zeroed slots hold no value to release. The
   initialization steps' write to `state` does not either, for the reason stated where they are run. */
/* THE ADDRESS PASSES THROUGH: the asserts inside are about the SLOT, so they must name the WRITE and not this
   line — see cow.h's THE SITE TRAVELS WITH THE OPERATION. */
static void ait_set_at(JSContext *ctx, JSValueConst owner, IdlAsyncIter *rec, JSValue *slot, JSValue v,
                       const char *file, int line)
{
    cow_record_set_at(ctx, owner, rec, &AIT_REC, slot, v, file, line);
}
#define ait_set(ctx_, owner_, rec_, slot_, v_) ait_set_at((ctx_), (owner_), (rec_), (slot_), (v_), __FILE__, __LINE__)

JSValue idl_async_iter_end(JSContext *ctx)
{
    DCHECK(g_end_class != 0, "§2.5.10's end of iteration was asked for before any async_iterable<> declared "
                             "itself — the class is minted by the first declaration");
    return JS_NewObjectClass(ctx, g_end_class);
}

/* ECMA-262 §7.4.17 CreateIteratorResultObject ( value, done ): OrdinaryObjectCreate(%Object.prototype%) and two
   CreateDataPropertyOrThrow. DEFINE and not Set: a page that installs a setter for "value" or "done" on
   Object.prototype must not see it run and must not be able to swallow the write. CONSUMES `value`. */
static JSValue ait_iter_result(JSContext *ctx, JSValue value, bool done)
{
    JSValue res = JS_NewObject(ctx);

    if (JS_IsException(res)) { JS_FreeValue(ctx, value); return res; }
    if (JS_DefinePropertyValueStr(ctx, res, "value", value, JS_PROP_C_W_E) < 0 ||
        JS_DefinePropertyValueStr(ctx, res, "done", JS_NewBool(ctx, done), JS_PROP_C_W_E) < 0) {
        JS_FreeValue(ctx, res);       /* both defines CONSUME their value, so nothing is left behind here */
        return JS_EXCEPTION;
    }
    return res;
}

/* ---- the machine ----------------------------------------------------------------------------------------- */

/* WHERE THIS MACHINE RESTS, AS §3.7.10.2 NUMBERS ITS TWO ALGORITHMS. `next` and `return` share the list because
   they share the shape: check the receiver, chain onto the ongoing promise or run the steps here, short-circuit
   on `is finished`, ask the component, settle.
   AND THE COMPONENT'S OWN STAGES ARE JOINED AFTER THE LAST OF THEM — AIT_SOURCE is where this machine RUNS the
   component's algorithm, so a rest INSIDE that algorithm is a stage of the component's, numbered from
   IDL_ASYNC_ITER_STEP_FIRST. Both algorithms' stages are in that one space, since both run on this machine. */
#define AIT_STAGES(X) \
    X(AIT_START, \
      "Web IDL §3.7.10.2 next steps 1-11 / return steps 1-11 (the receiver check, and then either chaining " \
      "this call onto an outstanding ongoing promise or running nextSteps/returnSteps here)") \
    X(AIT_REJECT_THIS, \
      "Web IDL §3.7.10.2 next step 7.2 / return step 7.2 (Call(thisValidationPromiseCapability.[[Reject]], " \
      "undefined, « a new TypeError ») — a resolving function reaches 27.5.1.3 step 2.f's `then` read)") \
    X(AIT_STEPS, \
      "Web IDL §3.7.10.2 next step 8.2 / return steps 8.2-8.3 (whether `is finished` short-circuits this " \
      "iteration step, and the return algorithm's setting of it)") \
    X(AIT_FINISHED, \
      "Web IDL §3.7.10.2 next step 8.2.2 / return step 8.2.2 (Call(nextPromiseCapability.[[Resolve]], " \
      "undefined, « CreateIteratorResultObject(...) »))") \
    X(AIT_SOURCE, \
      "Web IDL §3.7.10.2 next step 8.4 (getting the next iteration result with the target and this iterator) " \
      "/ return step 8.4 (running the asynchronous iterator return algorithm for the interface)")
enum { AIT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const AIT_STEP_LABELS[] = { AIT_STAGES(JS_STEP_STAGE_LABEL) NULL };
/* The two are one number seen from two sides — how many stages this machine owns, and where a component's own
   stages begin — so they agree at COMPILE time rather than by a comment asking them to. A stage added here
   without moving the base would put every component's first label on this machine's last step. */
typedef char ait_stages_match_step_first[
    ((int)(sizeof AIT_STEP_LABELS / sizeof *AIT_STEP_LABELS) - 1) == IDL_ASYNC_ITER_STEP_FIRST ? 1 : -1];

/* The component's own step storage sits in the TAIL of this state, so one allocation carries both and the
   component never owns a second lifetime. The union is what makes that tail's alignment the widest of anything
   a machine may put there rather than this struct's last member's. */
typedef union { JSValue v; double d; void *p; int64_t i; } AitAlign;

typedef struct {
    JSStepHdr hdr;
    uint8_t   phase;     /* step_call_run's cursor, for whichever settle is in flight */
    JSValue   iter;      /* the default asynchronous iterator object this entry is about (owned) */
    JSValue   result;    /* what this entry answers with — fini hands it back (owned) */
    JSValue   func;      /* a capability's [[Resolve]] or [[Reject]], while a settle is in flight (owned) */
    JSValue   value;     /* what that settle passes; for `return`, the argument it was given (owned) */
    JSValue   source;    /* the promise the component's algorithm returned (owned) */
    JSValue   cb[3];     /* step_call_run's buffer: 2 + the one argument a settle takes */
    AitAlign  work[1];   /* the component's own storage begins here */
} AitState;

#define AIT_WORK(s) ((void *)(s)->work)

static size_t ait_state_size(size_t work_size)
{
    return sizeof(AitState) + (work_size > sizeof(AitAlign) ? work_size - sizeof(AitAlign) : 0);
}

/* THE ONE DECLARATION OF WHAT THIS STATE OWNS — read by the deep-fork clone and by the teardown alike, so the
   two cannot disagree about which fields those are. The component's tail is part of it, declared by the
   component for the same reason. */
static void ait_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    AitState *s = st;
    const IdlAsyncIterOps *ops = g_async[AIT_HANDLE(s->hdr.arg)].ops;
    int k;

    v->val(ctx, &s->iter);
    v->val(ctx, &s->result);
    v->val(ctx, &s->func);
    v->val(ctx, &s->value);
    v->val(ctx, &s->source);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
    if (ops->work_visit) ops->work_visit(ctx, AIT_WORK(s), v);
}

static JSValue ait_fini(JSContext *ctx, void *st, bool take_result)
{
    AitState *s = st;
    JSValue r = JS_UNDEFINED;

    (void)ctx;
    if (take_result) { r = s->result; s->result = JS_UNDEFINED; }
    return r;
}

/* §3.7.10.2 return steps 12-14: fulfillSteps answers CreateIteratorResultObject(value, true), attached to the
   ongoing promise with NO reject handler — so a rejection out of the asynchronous iterator return algorithm
   reaches the caller unchanged, which is §2.5.10's "if it rejects, that failure will be passed on to users of
   the async iterator API". */
static int ait_return_tail(JSContext *ctx, AitState *s, IdlAsyncIter *rec)
{
    const IdlAsyncIface *f = &g_async[AIT_HANDLE(s->hdr.arg)];
    JSValueConst data[1];
    JSValue onf, cap;

    DCHECK(!JS_IsNull(rec->ongoing),
           "§3.7.10.2 return step 14 attaches to `object's ongoing promise`, and steps 10-11 have just set it "
           "— a null here means neither of them ran");
    data[0] = s->value;
    onf = JS_NewStepClosure(ctx, f->stepid[AIT_RET_FULFILL], 1, 1, data);
    if (JS_IsException(onf)) return JS_STEP_ABRUPT;
    cap = JS_PerformPromiseThen(ctx, rec->ongoing, onf, JS_UNDEFINED);
    JS_FreeValue(ctx, onf);
    if (JS_IsException(cap)) return JS_STEP_ABRUPT;
    JS_FreeValue(ctx, s->result);
    s->result = cap;                     /* step 15: return returnPromiseCapability.[[Promise]] */
    return JS_STEP_DONE;
}

/* §3.7.10.2's fulfillSteps for `next` (step 8.5), minus its first step: what the component's promise resolved
   with, read as either end-of-iteration or a value of the declaration's shape. Returns the iteration result. */
static JSValue ait_fulfil_result(JSContext *ctx, const IdlAsyncIface *f, IdlAsyncIter *rec, JSValueConst next)
{
    JSValue key, value, arr;

    if (JS_GetClassID(next) == g_end_class) {         /* step 8.5.2 */
        rec->finished = 1;
        return ait_iter_result(ctx, JS_UNDEFINED, true);
    }
    if (!f->ops->pair)                                /* step 8.5.4 */
        return ait_iter_result(ctx, JS_DupValue(ctx, next), false);

    /* step 8.5.3: "Assert: next is a value pair" — which at this layer is the two-element Array the component's
       algorithm resolved with. It is the component's own object, so reading it runs none of the page's code. */
    DCHECK(JS_IsArray(next), "a pair async_iterable<>'s get the next iteration result resolved with something "
                             "that is not a value pair — §2.5.10 requires a TUPLE of the declaration's two "
                             "types, or the end of iteration value");
    key   = JS_GetPropertyUint32(ctx, next, 0);
    value = JS_GetPropertyUint32(ctx, next, 1);
    /* §3.7.9.2's "the iterator result for a value pair pair and a kind kind", which step 8.5.3.2 reaches: the
       key, the value, or a NEW two-element Array of both. NEW, because the component's tuple is the component's
       own object and handing it out would make two iteration results alias one array. */
    if (rec->kind == AIT_KIND_KEY)   { JS_FreeValue(ctx, value); return ait_iter_result(ctx, key, false); }
    if (rec->kind == AIT_KIND_VALUE) { JS_FreeValue(ctx, key);   return ait_iter_result(ctx, value, false); }
    DCHECK(rec->kind == AIT_KIND_KEYVALUE,
           "a default asynchronous iterator object carries a kind §3.7.10 does not mint");
    arr = JS_NewArray(ctx);
    if (JS_IsException(arr)) { JS_FreeValue(ctx, key); JS_FreeValue(ctx, value); return arr; }
    /* Two defines and two checks, because each CONSUMES its value: folded into one `||` the second value is
       never handed over when the first fails, and leaks. */
    if (JS_DefinePropertyValueUint32(ctx, arr, 0, key, JS_PROP_C_W_E) < 0) {
        JS_FreeValue(ctx, value);
        JS_FreeValue(ctx, arr);
        return JS_EXCEPTION;
    }
    if (JS_DefinePropertyValueUint32(ctx, arr, 1, value, JS_PROP_C_W_E) < 0) {
        JS_FreeValue(ctx, arr);
        return JS_EXCEPTION;
    }
    return ait_iter_result(ctx, arr, false);
}

static int ait_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    AitState *s = st;
    int handle = AIT_HANDLE(s->hdr.arg), op = AIT_OP(s->hdr.arg);
    const IdlAsyncIface *f = &g_async[handle];
    bool returning = op == AIT_RETURN || op == AIT_RUN_RETURN;
    IdlAsyncIter *rec;
    JSValue funcs[2];
    int r;

    if (s->hdr.stage == AIT_START) {
        int k;

        /* A ZEROED SLOT READS AS THE INTEGER 0, not as undefined — so every owned slot is made undefined before
           the first thing that can fail, because the failure path tears this state down through the declaration
           above and frees exactly what that names. */
        s->iter = s->result = s->func = s->value = s->source = JS_UNDEFINED;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;

        if (op == AIT_RET_FULFILL) {
            /* return step 12.1: "Return CreateIteratorResultObject(value, true)" — `value` is the argument the
               member was given, captured here because the member returned long before this runs. */
            s->result = ait_iter_result(ctx, JS_DupValue(ctx, JS_StepClosureData(&s->hdr, 0)), true);
            return JS_IsException(s->result) ? JS_STEP_ABRUPT : JS_STEP_DONE;
        }

        if (op == AIT_FULFILL || op == AIT_REJECT) {
            s->iter = JS_DupValue(ctx, JS_StepClosureData(&s->hdr, 0));
            rec = ait_of_for_write(s->iter);
            DCHECK(rec != NULL, "a §3.7.10.2 reaction captured something that is not a default asynchronous "
                                "iterator object — it was captured at the ask, so it cannot have become one");
            ait_set(ctx, s->iter, rec, &rec->ongoing, JS_NULL);     /* steps 8.5.1 and 8.7.1 */
            if (op == AIT_REJECT) {
                rec->finished = 1;                         /* step 8.7.2 */
                /* step 8.7.3: "Throw reason" — which rejects the capability step 8.9 attached this to, so the
                   reason reaches the page's `catch` unchanged rather than re-wrapped. */
                JS_Throw(ctx, JS_DupValue(ctx, step_arg(&s->hdr, 0)));
                return JS_STEP_ABRUPT;
            }
            s->result = ait_fulfil_result(ctx, f, rec, step_arg(&s->hdr, 0));
            if (JS_IsException(s->result)) return JS_STEP_ABRUPT;
            DCHECK(JS_GetClassID(s->result) != g_end_class,
                   "§2.5.10's end of iteration value escaped into an iteration result — it is a marker between "
                   "a component's algorithm and this file, and a page must never be handed one");
            return JS_STEP_DONE;
        }

        if (op == AIT_NEXT || op == AIT_RETURN) {
            /* steps 3-4: the this value. There is no separate ToObject to perform — a primitive receiver
               carries no opaque, so step 7's check is what rejects it, with the same TypeError. */
            s->iter = JS_DupValue(ctx, s->hdr.this_val);
            rec = ait_of_for_write(s->iter);
            if (!rec || rec->iface != handle) {
                /* step 7: "If object is not a default asynchronous iterator object for interface" — REJECT the
                   validation capability rather than throw, because a page distinguishes the two and every
                   caller of `next` is written for a promise. */
                s->result = JS_NewPromiseCapability(ctx, funcs);           /* step 2 */
                if (JS_IsException(s->result)) return JS_STEP_ABRUPT;
                s->func = funcs[1];
                JS_FreeValue(ctx, funcs[0]);
                JS_ThrowTypeError(ctx, "%s AsyncIterator.prototype.%s was called on something that is not one",
                                  f->ops->iface, op == AIT_NEXT ? "next" : "return");
                s->value = JS_GetException(ctx);
                CHECK(!JS_IsUndefined(s->value),
                      "an asynchronous iterator's receiver check built a TypeError and none was live");
                STEP_GOTO(s->hdr.stage, AIT_REJECT_THIS, &s->phase, NULL);
            } else {
                if (op == AIT_RETURN)
                    s->value = JS_DupValue(ctx, step_arg(&s->hdr, 0));
                if (!JS_IsNull(rec->ongoing)) {
                    /* STEPS 9-11, THE ORDERING RULE. A call made while a previous one is still in flight does
                       not start a second iteration step: nextSteps/returnSteps is attached to the outstanding
                       ongoing promise as BOTH handlers — so it runs whichever way that one settles — and the
                       ongoing promise becomes the promise of THAT reaction, so the calls form a chain. */
                    JSValueConst data[2];
                    JSValue onsettled, cap;
                    int nd = 0;

                    data[nd++] = s->iter;
                    if (op == AIT_RETURN) data[nd++] = s->value;
                    /* step 10.2: CreateBuiltinFunction(nextSteps, 0, "", « ») — a LENGTH of 0, because the
                       settled value of the ongoing promise is not one of nextSteps' inputs. */
                    onsettled = JS_NewStepClosure(ctx,
                                                  f->stepid[op == AIT_NEXT ? AIT_RUN_NEXT : AIT_RUN_RETURN],
                                                  0, nd, data);
                    if (JS_IsException(onsettled)) return JS_STEP_ABRUPT;
                    cap = JS_PerformPromiseThen(ctx, rec->ongoing, onsettled, onsettled);   /* step 10.3 */
                    JS_FreeValue(ctx, onsettled);
                    if (JS_IsException(cap)) return JS_STEP_ABRUPT;
                    ait_set(ctx, s->iter, rec, &rec->ongoing, cap);                                  /* step 10.4 */
                    if (op == AIT_NEXT) {
                        s->result = JS_DupValue(ctx, rec->ongoing);                         /* step 12 */
                        return JS_STEP_DONE;
                    }
                    return ait_return_tail(ctx, s, rec);                                    /* steps 12-15 */
                }
                STEP_GOTO(s->hdr.stage, AIT_STEPS, &s->phase, NULL);   /* step 11: run the steps here */
            }
        } else {
            DCHECK(op == AIT_RUN_NEXT || op == AIT_RUN_RETURN,
                   "a §3.7.10.2 machine ran with an entry this file does not have");
            /* step 10.2's onSettled: nextSteps/returnSteps, whose `object` and (for return) `value` are the
               ones the member closed over. */
            s->iter = JS_DupValue(ctx, JS_StepClosureData(&s->hdr, 0));
            if (op == AIT_RUN_RETURN) s->value = JS_DupValue(ctx, JS_StepClosureData(&s->hdr, 1));
            STEP_GOTO(s->hdr.stage, AIT_STEPS, &s->phase, NULL);
        }
    }

    if (s->hdr.stage == AIT_REJECT_THIS) {
        JSValue settled = JS_UNDEFINED;

        r = step_call_run(ctx, &s->phase, STEP_CB(s->cb), s->func, JS_UNDEFINED, 1,
                          (JSValueConst *)&s->value, cb_result, &settled, out_cb, out_argc);
        if (r > 0) return r;
        DCHECK(!JS_IsException(settled),
               "a promise capability's [[Reject]] threw — 27.5.1.3's rejectSteps answers undefined for every input, which "
               "is why §3.7.10.2 marks this Call `!`");
        JS_FreeValue(ctx, settled);
        return JS_STEP_DONE;               /* step 7.3 */
    }

    rec = ait_of_for_write(s->iter);
    DCHECK(rec != NULL, "a §3.7.10.2 machine reached its steps holding something that is not a default "
                        "asynchronous iterator object");

    if (s->hdr.stage == AIT_STEPS) {
        if (rec->finished) {
            /* next step 8.2 / return step 8.2 — the only thing an exhausted iterator does. `return` answers
               with the ARGUMENT it was given rather than with undefined; `next` with undefined. */
            JSValue res;

            s->result = JS_NewPromiseCapability(ctx, funcs);      /* step 8.1 */
            if (JS_IsException(s->result)) return JS_STEP_ABRUPT;
            s->func = funcs[0];
            JS_FreeValue(ctx, funcs[1]);
            res = ait_iter_result(ctx, returning ? JS_DupValue(ctx, s->value) : JS_UNDEFINED, true);
            if (JS_IsException(res)) return JS_STEP_ABRUPT;
            JS_FreeValue(ctx, s->value);
            s->value = res;
            STEP_GOTO(s->hdr.stage, AIT_FINISHED, &s->phase, NULL);
        } else {
            if (returning) rec->finished = 1;                     /* return step 8.3 */
            STEP_GOTO(s->hdr.stage, AIT_SOURCE, &s->phase, NULL);
        }
    }

    if (s->hdr.stage == AIT_FINISHED) {
        JSValue settled = JS_UNDEFINED;

        r = step_call_run(ctx, &s->phase, STEP_CB(s->cb), s->func, JS_UNDEFINED, 1,
                          (JSValueConst *)&s->value, cb_result, &settled, out_cb, out_argc);
        if (r > 0) return r;
        DCHECK(!JS_IsException(settled),
               "a promise capability's [[Resolve]] threw — 27.5.1.3's resolveSteps rejects rather than throwing for every "
               "input, including a thenable whose `then` getter throws, which is why this Call is `!`");
        JS_FreeValue(ctx, settled);
        cb_result = JS_UNDEFINED;
        /* step 8.2.3: return nextPromiseCapability.[[Promise]], which s->result already holds */
    } else {
        /* AIT_SOURCE OR PAST IT: past it is the COMPONENT'S own stage, joined onto this machine's list at the
           declaration, which is where its algorithm parks. */
        DCHECK(s->hdr.stage >= AIT_SOURCE,
               "a §3.7.10.2 machine resumed into a stage neither of its algorithms nor its component's has");
        if (returning) {
            DCHECK(f->ops->ret != NULL,
                   "§3.7.10.2's `return` ran for an interface whose prose defines no asynchronous iterator "
                   "return algorithm — the member is only installed when there is one");
            r = f->ops->ret(ctx, &s->hdr, AIT_WORK(s), rec->target, s->iter, &rec->state, s->value,
                            cb_result, &s->source, out_cb, out_argc);
        } else {
            r = f->ops->next(ctx, &s->hdr, AIT_WORK(s), rec->target, s->iter, &rec->state,
                             cb_result, &s->source, out_cb, out_argc);
        }
        if (r > 0) {
            /* PARKED INSIDE THE COMPONENT'S ALGORITHM, so the stage must be the COMPONENT'S — this is the
               assertion that makes a private cursor byte impossible to reintroduce. A park still standing at
               AIT_SOURCE reports Web IDL's step for a suspension inside the component's standard, and the
               resume re-enters the algorithm at its first step, which re-runs whatever it did before the
               request. The resume returns here either way. */
            DCHECK(s->hdr.stage >= IDL_ASYNC_ITER_STEP_FIRST,
                   "an async_iterable<>'s get the next iteration result or return algorithm parked at Web IDL "
                   "§3.7.10.2's own stage — declare the step it rests at in IdlAsyncIterOps::steps and reach "
                   "it with STEP_GOTO before the request, so the park names the component's standard and the "
                   "resume continues where it left off");
            return r;
        }
        if (r < 0) return JS_STEP_ABRUPT;
        cb_result = JS_UNDEFINED;
        /* THE RECORD MAY HAVE MOVED UNDER US: the component's algorithm can suspend, and a resume re-derives
           every pointer. Re-fetch rather than trusting the one taken before the call. */
        rec = ait_of_for_write(s->iter);
        DCHECK(rec != NULL, "a §3.7.10.2 machine's iterator stopped being one across its component's algorithm");
        if (returning) {
            s->result = s->source;           /* return step 8.4: the algorithm's promise IS returnSteps' result */
            s->source = JS_UNDEFINED;
        } else {
            /* steps 8.5-8.10. PerformPromiseThen's own capability IS nextPromiseCapability: the standard
               creates one in step 8.1 and hands it to step 8.9, and it is unobservable until step 8.10 returns
               it, so creating it where it is used is the same promise by a shorter route. */
            JSValueConst data[1];
            JSValue onf, onr, cap;

            data[0] = s->iter;
            onf = JS_NewStepClosure(ctx, f->stepid[AIT_FULFILL], 1, 1, data);
            if (JS_IsException(onf)) return JS_STEP_ABRUPT;
            onr = JS_NewStepClosure(ctx, f->stepid[AIT_REJECT], 1, 1, data);
            if (JS_IsException(onr)) { JS_FreeValue(ctx, onf); return JS_STEP_ABRUPT; }
            cap = JS_PerformPromiseThen(ctx, s->source, onf, onr);
            JS_FreeValue(ctx, onf);
            JS_FreeValue(ctx, onr);
            if (JS_IsException(cap)) return JS_STEP_ABRUPT;
            s->result = cap;                 /* step 8.10 */
        }
    }

    /* step 11.1: "Set object's ongoing promise to the result of running nextSteps/returnSteps" — for the
       MEMBER only. An entry reached as step 10.2's onSettled had the ongoing promise set by step 10.4 before it
       was ever queued, and overwriting it here would drop the chain a third call is already waiting on. */
    if (op == AIT_NEXT || op == AIT_RETURN)
        ait_set(ctx, s->iter, rec, &rec->ongoing, JS_DupValue(ctx, s->result));
    if (op == AIT_RETURN) return ait_return_tail(ctx, s, rec);   /* steps 12-15 */
    return JS_STEP_DONE;                                         /* next step 12 / a reaction's own answer */
}

/* ---- §3.7.10's three members ------------------------------------------------------------------------------ */

/* WHERE THE MEMBER RESTS, AS §3.7.10 NUMBERS ITS THREE IDENTICAL STEP LISTS. It is a MACHINE and not a plain
   body because of the second stage: §2.5.10's initialization steps are the COMPONENT'S, and what a standard
   writes into them is not this file's to bound — Streams §4.2.5's first step acquires a reader, whose §4.3
   acquisition settles a promise. */
#define AIM_STAGES(X) \
    X(AIM_MINT, \
      "Web IDL §3.7.10 steps 3.1.1-3.1.5 / 4.1.1-4.1.5 / 5.1.1-5.1.5 (the receiver, its \"does not implement " \
      "definition\" TypeError, and the newly created default asynchronous iterator object for the interface)") \
    X(AIM_INIT, \
      "Web IDL §3.7.10 step 3.1.6 / 4.1.6 / 5.1.6 (running the asynchronous iterator initialization steps for " \
      "the interface with idlObject, iterator and idlArgs)")
enum { IDL_STEP_STAGE_BASE(AIM_STAGES) AIM_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const AIM_STEP_LABELS[] = { AIM_STAGES(JS_STEP_STAGE_LABEL) NULL };
/* The same one number from two sides as the machine above, offset by the prologue idl_args.c prepends to every
   declared member: AIM_INIT is where this member RUNS the initialization steps, so the component's own stages
   begin one past it. */
typedef char aim_stages_match_init_step_first[
    (AIM_INIT + 1) == IDL_ASYNC_ITER_INIT_STEP_FIRST ? 1 : -1];

/* The member's state, with the initialization steps' own storage in its TAIL — one allocation carries both, for
   the reason AitState carries the other two algorithms' the same way. */
typedef struct {
    JSValue  iter;      /* §3.7.10.1's object, owned until §3.7.10 step 3.1.7 hands it back */
    uint8_t  handle;    /* which declared interface, so the ownership declaration can reach its work_visit */
    uint8_t  minted;    /* whether the tail below is the component's storage yet, or still zeroed bytes */
    AitAlign work[1];   /* the initialization steps' own storage begins here */
} AitMakeState;

#define AIM_WORK(s) ((void *)(s)->work)

static size_t ait_make_state_size(size_t work_size)
{
    return sizeof(AitMakeState) + (work_size > sizeof(AitAlign) ? work_size - sizeof(AitAlign) : 0);
}

/* THE ONE DECLARATION OF WHAT THIS STATE OWNS. The tail is visited only once the mint has run: a member torn
   down by a THROWING ARGUMENT CONVERSION never reached this body at all, and its tail is then zeroed bytes
   rather than the component's record — which is ownership that is conditional, and therefore an `if` around the
   visit rather than a second list. */
static void ait_make_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    AitMakeState *s = st;

    v->val(ctx, &s->iter);
    if (s->minted) {
        const IdlAsyncIterOps *ops = g_async[s->handle].ops;
        if (ops->work_visit) ops->work_visit(ctx, AIM_WORK(s), v);
    }
}

/* §3.7.10 steps 3.1, 4.1 and 5.1 — one body, because the three differ only in the KIND they mint. `magic` packs
   the interface handle and that kind, since one C function serves every declared interface. */
static int js_idl_async_make(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                             JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    AitMakeState *s = st;
    int magic = idl_step_magic(hdr), handle = magic >> 2, kind = magic & 3;
    const IdlAsyncIface *f = &g_async[handle];
    IdlAsyncIter *it;
    int r;

    if (hdr->stage == AIM_MINT) {
        JSValue obj, proto;

        /* A ZEROED SLOT READS AS THE INTEGER 0, not as undefined — so the owned slot is made undefined before
           the first thing that can fail, because the failure path tears this state down through the
           declaration above and frees exactly what that names. */
        s->iter = JS_UNDEFINED;
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        DCHECK(handle >= 0 && handle < g_async_n,
               "an async_iterable<> member ran with a handle nothing declared");
        /* step 3.1.3: "If jsValue does not implement definition, then throw a TypeError." */
        if (!f->ops->implements(hdr->this_val)) {
            JS_ThrowTypeError(ctx, "not a %s", f->ops->iface);
            return -1;
        }
        /* §3.7.10.1's [[Prototype]] is THIS REALM'S asynchronous iterator prototype object — it inherits
           %AsyncIteratorPrototype%, which is a per-realm intrinsic, so one shared object would give a child
           document's `dir.values()` the parent realm's async-iterator helpers. */
        proto = JS_GetClassProto(ctx, f->class_id);
        DCHECK(!JS_IsNull(proto),
               "an async_iterable<>'s iterator was minted in a realm that never ran its install — the member "
               "and the prototype are installed together, so a mint here means one arrived without the other");
        obj = JS_NewObjectProtoClass(ctx, proto, f->class_id);
        JS_FreeValue(ctx, proto);
        if (JS_IsException(obj)) return -1;
        it = c_alloc_record(sizeof *it);   /* a record the capture opens to a flow's writes (solver/c_alloc.h) */
        /* step 3.1.5: "a newly created default asynchronous iterator object ... with idlObject as its target,
           ... as its kind, and is finished set to false". The record is COMPLETE before it is attached. */
        it->target = JS_DupValue(ctx, hdr->this_val);
        it->ongoing = JS_NULL;
        it->state = JS_UNDEFINED;
        it->kind = (uint8_t)kind;
        it->finished = 0;
        it->iface = (uint8_t)handle;
        JS_SetOpaque(obj, it);
        s->iter = obj;
        s->handle = (uint8_t)handle;
        s->minted = 1;
        if (!f->ops->init) {
            *presult = s->iter;               /* step 3.1.7: "Return iterator." */
            s->iter = JS_UNDEFINED;
            return 0;
        }
        STEP_GOTO(hdr->stage, AIM_INIT, NULL);
    }

    /* AIM_INIT OR PAST IT: past it is the initialization steps' OWN stage, joined onto this member's list at
       the declaration, which is where the component's algorithm parks. */
    DCHECK(hdr->stage >= AIM_INIT,
           "an async_iterable<> member resumed into a stage neither §3.7.10's three step lists nor its "
           "component's initialization steps have");
    it = JS_GetOpaque(s->iter, f->class_id);
    DCHECK(it != NULL,
           "an async_iterable<> member's initialization steps ran on something that is not the default "
           "asynchronous iterator object the stage before it minted");
    /* step 3.1.6: "Run the asynchronous iterator initialization steps for definition ... if any such steps
       exist." The state slot is written directly rather than through the capture accessor because this object
       was created by the running flow: it is flow-private, and the delta captures only shared baseline state. */
    r = f->ops->init(ctx, hdr, AIM_WORK(s), hdr->this_val, s->iter, argc, argv, &it->state,
                     cb_result, out_cb, out_argc);
    if (r != 0) {                             /* >0 parked inside the component's steps; <0 threw */
        /* PARKED INSIDE THE INITIALIZATION STEPS, so the stage must be theirs — the same assertion the other
           two algorithms make, for the same reason: a park still standing at AIM_INIT names §3.7.10's step for
           a suspension inside the component's standard, and its resume re-runs the steps before the request. */
        DCHECK(r < 0 || hdr->stage >= IDL_ASYNC_ITER_INIT_STEP_FIRST,
               "an async_iterable<>'s asynchronous iterator initialization steps parked at Web IDL §3.7.10's "
               "own stage — declare the step they rest at in IdlAsyncIterOps::init_steps and reach it with "
               "STEP_GOTO before the request, so the park names the component's standard and the resume "
               "continues where it left off");
        return r;
    }
    *presult = s->iter;                       /* step 3.1.7: "Return iterator." */
    s->iter = JS_UNDEFINED;
    return 0;
}

/* ---- declaration and per-realm install --------------------------------------------------------------------- */

/* JOIN a component's own stage labels onto the hosting algorithm's — the one place a rest point inside a
   component's algorithm gets its number, so no component restates this file's stages and none can index its own
   from the wrong base. `own` is NULL for an algorithm that rests at no step of its own, which joins nothing.
   OWNED by the caller; borrowed by the definitions it is handed to.
   TWO STAGES MAY NOT NAME ONE STEP, and this file no longer asks that itself. It did — a pairwise walk over the
   array below — and the check was in the right spirit and the wrong place twice over: it could only see the
   half of the list it had built, so a component label colliding with the argument prologue's or the
   custom-element epilogue's (which idl_args.c joins on AFTERWARDS, around the list this returns) was invisible
   to it, and every other joiner in the tree would have had to grow a copy of the same loop. The question
   belongs to the DEFINITION rather than to any joiner: js_step_labels_check now asks it of the whole list where
   a definition enters the runtime, which is the one point every join's output has arrived and nothing can
   bypass. */
static const char **ait_join_steps(const char *const *base, const char *const *own)
{
    int nb = 0, no = 0, k;
    const char **all;

    while (base[nb]) nb++;
    while (own && own[no]) no++;
    all = lexbor_malloc(sizeof(*all) * (size_t)(nb + no + 1));
    CHECK(all != NULL, "idl_async_iter: OOM joining a component's declared stages onto Web IDL's — an "
                       "asynchronous iteration whose stages cannot be named is a rest point nothing can check");
    for (k = 0; k < nb; k++) all[k] = base[k];
    for (k = 0; k < no; k++) all[nb + k] = own[k];
    all[nb + no] = NULL;
    return all;
}

int idl_async_iter_declare(JSContext *ctx, const char *component, const IdlAsyncIterOps *ops)
{
    JSRuntime *rt = JS_GetRuntime(ctx);
    int handle = g_async_n, i;
    IdlAsyncIface *f;
    JSClassDef def;
    char name[96];

    DCHECK(!g_async_sealed,
           "an async_iterable<> was declared after a realm had already been built — every realm's install runs "
           "the declarations that existed when it ran, so a late one is a class no live realm has a prototype "
           "for");
    DCHECK(g_async_n < IDL_ASYNC_ITER_MAX,
           "more async_iterable<> interfaces were declared than this table holds — grow it, the count is fixed "
           "because the platform's is");
    DCHECK(ops != NULL && ops->iface != NULL && ops->next != NULL && ops->implements != NULL,
           "an async_iterable<> declaration is missing the identifier, the receiver check, or §2.5.10's get "
           "the next iteration result — the standard requires the prose to define that last one");
    DCHECK(ops->work_size == 0 || ops->work_visit != NULL,
           "an async_iterable<>'s algorithms were given step storage with no declaration of what it owns — "
           "without one the fork hands two flows one state and the teardown frees none of it");
    DCHECK(ops->nmembers == 0 || ops->members != NULL,
           "an async_iterable<>'s argument list declares a dictionary with no members");
    DCHECK(ops->init_steps == NULL || ops->init != NULL,
           "an async_iterable<> declared stages for §2.5.10's initialization steps and no such steps — the "
           "stages would be rest points in an algorithm that never runs");

    DCHECK(component != NULL && *component,
           "an async_iterable<> was declared without naming the core/platform.c row whose release gives its "
           "iterator class back — the slot lives in this file's table and no caller can address it, so a row "
           "nobody named is a class id core/platform.c's declare column mints and nothing declares");
    f = &g_async[handle];
    f->ops = ops;
    f->component = component;
    /* THE COMPONENT'S STAGES, JOINED ONTO THE TWO MACHINES THAT HOST ITS ALGORITHMS, before either definition
       is registered — so the runtime's own declaration check (js_step_def_check, which refuses a definition
       whose labels argue from the page) sees the joined list rather than this file's half of it. */
    f->steps = ait_join_steps(AIT_STEP_LABELS, ops->steps);
    f->init_steps = ait_join_steps(AIM_STEP_LABELS, ops->init_steps);

    /* §2.5.10's END OF ITERATION, minted with the first declaration: agent-level, so every interface's
       algorithms speak the same marker and it belongs to no realm. */
    if (g_end_class == 0) {
        JSClassDef ed = { "end of iteration" };
        JS_NewClassID(rt, &g_end_class);
        CHECK(JS_NewClass(rt, g_end_class, &ed) == 0,
              "§2.5.10's end of iteration marker class could not be declared");
    }

    snprintf(name, sizeof name, "%s AsyncIterator", ops->iface);
    memset(&def, 0, sizeof def);
    def.class_name = name;      /* JS_NewClass copies it */
    def.finalizer = idl_async_iter_finalizer;
    def.gc_mark = idl_async_iter_gc_mark;
    JS_NewClassID(rt, &f->class_id);
    CHECK(JS_NewClass(rt, f->class_id, &def) == 0,
          "an async_iterable<>'s iterator class could not be declared");
    /* DECLARED UNDER THE CALLER'S ROW, on the line that mints it. core/platform.c brackets its declare column
       with `minted == declared`, and this mint is INSIDE that window: it was counted by the allocator and by
       nothing else, which is a class id no release could ever be caught forgetting, at any revision. The
       `what` is one sentence for every caller because the STATE is Web IDL's and identical at each — which
       interface it belongs to is the component name beside it, and is the class name the runtime holds. */
    agent_state_class(component, &f->class_id,
                      "§3.7.10.1's default asynchronous iterator object class, minted by this interface's "
                      "async_iterable<> declaration and held in core/idl_async_iter.c's own table");

    for (i = 0; i < AIT_OP_N; i++) {
        JSTrampStepDef *d = &g_defs[handle][i];

        d->size = ait_state_size(ops->work_size);
        d->step = ait_step;
        d->fini = ait_fini;
        d->arg = (handle << 3) | i;
        d->visit = ait_visit;
        d->algorithm = "Web IDL §3.7.10.2 an asynchronous iterator prototype object's next and return";
        d->steps = f->steps;
        f->stepid[i] = JS_RegisterStepDef(rt, d);
        CHECK(f->stepid[i] >= 0, "no step id for an async_iterable<>'s iteration steps");
    }

    {
        /* A member with no declared arguments still needs a type array to hand over; §3.7.10's "converting
           arguments for an asynchronous iterator method" then converts nothing, which is what an empty
           argument list means. */
        static const IdlArgType NONE[1] = { IDL_ANY };
        const IdlArgType *types = ops->nargs > 0 ? ops->arg_types : NONE;
        /* §3.7.10 defines `entries` and `keys` ONLY for a pair declaration ("If definition has a pair
           asynchronously iterable declaration, then define ..."), so a VALUE declaration declares neither —
           a member registered here and installed nowhere would be a pool entry no prototype can reach. */
        int nk = ops->pair ? 3 : 1, k;
        /* THE DECLARATION IS BORROWED by the pool, so it is static storage per interface — the same reason
           g_defs above is, and per interface because the initialization steps' storage is sized from THIS
           declaration's `work_size`. */
        IdlStepDecl *decl = &g_make_decl[handle];
        struct { int kind; int *pid; } m[3] = {
            { AIT_KIND_VALUE,    &f->id_values  },
            { AIT_KIND_KEYVALUE, &f->id_entries },
            { AIT_KIND_KEY,      &f->id_keys    },
        };

        DCHECK(ops->nargs == 0 || ops->arg_types != NULL,
               "an async_iterable<> declared an argument list with no types");
        decl->body       = js_idl_async_make;
        decl->state_size = ait_make_state_size(ops->work_size);
        decl->visit      = ait_make_visit;
        decl->release    = NULL;
        decl->algorithm  = "Web IDL §3.7.10 an asynchronously iterable declaration's values, entries and keys";
        /* The MEMBER's stages and the initialization steps' own, joined — which idl_method_id_step then joins
           onto the prologue's and the epilogue's, so a rest inside §2.5.10's initialization steps is named by
           the component and numbered from this file's last stage. */
        decl->steps      = f->init_steps;
        f->id_values = f->id_entries = f->id_keys = -1;
        for (k = 0; k < nk; k++) {
            int magic = (handle << 2) | m[k].kind;

            *m[k].pid = idl_method_id_step(ctx, types, ops->nargs, ops->members, ops->nmembers, decl, magic);
            /* §2.5.10: "If given, an asynchronously iterable declaration's arguments must all be optional
               arguments." Stated HERE and not by the component, because it is the standard's requirement
               rather than any one interface's — and it is load-bearing: `for await (const x of obj)` calls
               %Symbol.asyncIterator% with none, so a required argument would break the syntax the declaration
               exists to support. */
            if (ops->nargs > 0) idl_optional_from(0);
        }
    }

    g_async_n++;
    return handle;
}

/* §3.7.10.2's ASYNCHRONOUS ITERATOR PROTOTYPE OBJECT for this interface — the half of the install that every
   declaration has, whichever branch of §3.7.10 defines its members. */
static IdlAsyncIface *async_iter_proto(JSContext *ctx, int handle)
{
    IdlAsyncIface *f;
    JSValue intrinsic, aproto, prev;

    DCHECK(handle >= 0 && handle < g_async_n,
           "an async_iterable<> was installed with a handle nothing declared");
    f = &g_async[handle];
    if (!g_async_sealed) g_async_sealed = true;   /* the first realm's write; a frame's realm, built in a flow, reads */

    prev = JS_GetClassProto(ctx, f->class_id);
    DCHECK(JS_IsNull(prev),
           "an async_iterable<>'s asynchronous iterator prototype object was built twice in one realm — every "
           "iterator already handed out would answer out of a discarded object");
    JS_FreeValue(ctx, prev);

    /* §3.7.10.2: "The [[Prototype]] internal slot of an asynchronous iterator prototype object must be
       %AsyncIteratorPrototype%." That inheritance is where `@@asyncIterator` returning `this` comes from — so
       `for await (const e of dir.entries())` works — and where the async-iterator helpers come from, so none
       of it is re-declared here. */
    intrinsic = JS_GetAsyncIteratorPrototype(ctx);
    aproto = JS_NewObjectProto(ctx, intrinsic);
    JS_FreeValue(ctx, intrinsic);
    CHECK(!JS_IsException(aproto), "an asynchronous iterator prototype object could not be allocated");

    /* §3.7.10.2 gives `next` all three attributes — ENUMERABLE included, unlike an interface prototype's
       members — which is the descriptor JS_SetPropertyStr defines. */
    idl_install_step_method(ctx, aproto, "next", 0, f->stepid[AIT_NEXT]);
    /* "If an asynchronous iterator return algorithm is defined for the interface, then the asynchronous
       iterator prototype object must have a return data property" — and if not, it must not. A `break` out of
       a `for await` loop then runs AsyncIteratorClose, whose GetMethod finds undefined and calls nothing,
       which is the observable difference. */
    if (f->ops->ret)
        idl_install_step_method(ctx, aproto, "return", 1, f->stepid[AIT_RETURN]);
    /* §3.7.10.2: "The class string of an asynchronous iterator prototype object for a given interface is the
       result of concatenating the identifier of the interface and the string ' AsyncIterator'." §3.7.10.1's
       note makes it the ITERATOR's class string too, which is why the iterator carries none of its own. The
       composition is idl_args.c's, because that statement is also what says this object is not an interface
       prototype object and that `next` and `return` above are therefore nobody's IDL members. */
    idl_async_iterator_tag(ctx, aproto, f->ops->iface);
    JS_SetClassProto(ctx, f->class_id, aproto);
    return f;
}

/* §3.7.10 step 3.3 / step 5.4: DefineMethodProperty(target, %Symbol.asyncIterator%, F, false) — the SAME
   function object as the member just installed, so `dir[Symbol.asyncIterator] === dir.entries` for a pair
   declaration and `=== rs.values` for a value one, and `false` is the [[Enumerable]] it is defined with. */
static void async_iter_symbol(JSContext *ctx, JSValueConst proto, const char *member)
{
    JSValue fv = JS_GetPropertyStr(ctx, proto, member);

    CHECK(JS_IsFunction(ctx, fv),
          "an async_iterable<>'s %Symbol.asyncIterator% was taken before the member it is the same object as");
    JS_DefinePropertyValue(ctx, proto, JS_WellKnownSymbolAtom(JS_WKS_ASYNC_ITERATOR),
                           fv, JS_PROP_WRITABLE | JS_PROP_CONFIGURABLE);
}

/* §3.7.10 step 5 for a VALUE asynchronously iterable declaration: `values`, and %Symbol.asyncIterator% as the
   same function object. */
void idl_async_iter_install(JSContext *ctx, JSValueConst proto, int handle)
{
    IdlAsyncIface *f = async_iter_proto(ctx, handle);

    DCHECK(!f->ops->pair,
           "a PAIR async_iterable<> was installed through §3.7.10's VALUE entry point — its declaration has "
           "two type parameters, so the interface has `entries` and `keys` and this path installs neither");
    idl_install_method(ctx, proto, "values", f->id_values);
    async_iter_symbol(ctx, proto, "values");
}

/* §3.7.10 steps 3, 4 and 5 for a PAIR asynchronously iterable declaration, IN THAT ORDER: step 3 defines
   %Symbol.asyncIterator% and `entries` together, step 4 `keys`, step 5 `values`. */
void idl_async_iter_install_pair(JSContext *ctx, JSValueConst proto, int handle)
{
    IdlAsyncIface *f = async_iter_proto(ctx, handle);

    DCHECK(f->ops->pair,
           "a VALUE async_iterable<> was installed through §3.7.10's PAIR entry point — its declaration has "
           "one type parameter, so the interface has no `entries` and no `keys` to define");
    idl_install_method(ctx, proto, "entries", f->id_entries);
    async_iter_symbol(ctx, proto, "entries");
    idl_install_method(ctx, proto, "keys", f->id_keys);
    idl_install_method(ctx, proto, "values", f->id_values);
}

/* See core/idl_async_iter.h. The claim and nothing else — the class id is put back by the owning row's undo,
   which is the whole reason this may be called mid-cascade. */
void idl_async_iter_release(int handle)
{
    DCHECK(handle >= 0 && handle < g_async_n,
           "an async_iterable<> declaration was released under a handle nothing declared");
    agent_state_reached(g_async[handle].component);
}

/* See core/idl_async_iter.h. The joined arrays are this file's; the STRINGS in them are statics belonging to
   this file and to the components, so nothing here frees one. */
void idl_async_iter_free(void)
{
    int i;

    for (i = 0; i < g_async_n; i++) {
        free((void *)g_async[i].steps);
        free((void *)g_async[i].init_steps);
        g_async[i].steps = g_async[i].init_steps = NULL;
        g_async[i].ops = NULL;
    }
    g_async_n = 0;
    g_async_sealed = false;
    /* §2.5.10's END OF ITERATION marker went down with the runtime that registered its class, so the id it was
       minted from names no class any more. Zeroing it is what makes the NEXT agent's first declaration mint and
       REGISTER one again — JS_NewClassID keeps a non-zero id, and the class this file registers beside it is
       the runtime's. The per-interface iterator classes need no such line: their JS_NewClass runs on every
       declaration, so a kept id is re-registered on whichever runtime is current. */
    g_end_class = 0;
}
