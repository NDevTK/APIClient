/* window.postMessage — HTML §9.3.3 "Posting messages", the WINDOW POST MESSAGE STEPS.
 *
 * WHAT IT IS FOR HERE. Two things, and the second is the one that matters to this project.
 *
 * The first is that it is ordinary: a great deal of real code posts to its OWN window to defer work past the
 * current task, and a bundle that does it and never receives its message has stopped running. That case is
 * complete below.
 *
 * The second is that `message` is one of the platform's richest ATTACKER SOURCES, and this file declares both
 * halves of it: `message.data` and `message.origin`, with the delivery mechanism a reproduction is built from
 * (SRC_DELIVER_CROSS_DOCUMENT_MESSAGE — the attacker holds the victim open in a document of their own and
 * posts to it, which is neither a navigation nor a §S(b) plant).
 *
 * THE TWO ARE DIFFERENT KINDS OF ATTACKER INPUT AND THE WHOLE VERDICT TURNS ON THAT. The attacker WRITES
 * `data`; the attacker only OWNS `origin`, because §9.3.2.2 "User agents" makes the browser stamp it — "the
 * integrity of this API is based on the inability for scripts of one origin to post arbitrary events … to
 * objects in other origins" — and §9.3.2.1 "Authors" is why every real bundle checks it. So `origin` is
 * declared a PRINCIPAL (solver/concolic.h): a forgeable check (endsWith, includes, startsWith) pins nothing
 * and is SOLVED, while an exact `===` PINS the principal: the sender must be a document at that origin, so
 * the finding parks with that sender as its demand (a gadget there), never a PoC from an attacker origin.
 *
 * WHICH MESSAGES ARE ATTACKER INPUT IS DECIDED AT ONE PLACE — window_message_deliver_remote, against this
 * agent's own origin. An agent is origin-keyed, so a post from inside it is the app posting to itself and its
 * data is the app's own value; a routed post from a CROSS-ORIGIN document is, from the receiver's side, exactly
 * what an attacker's post would be, so its `origin` and its `data` are both unknown external input carrying
 * what arrived as their example.
 *
 * WHAT IS STILL MISSING IS THE ATTACKER'S OWN POST, AND IT IS THE TRUSTED ZONE'S TO MAKE. This file's inbound
 * half is complete — window_message_route takes a routed record and window_message_deliver_remote turns it
 * into §9.3.3's step 8 task — but nothing ever ROUTES one from a document the attacker controls, so on a real
 * page the two sources above are minted only when a cross-origin peer instance posts. The engine may not
 * manufacture one: SECURITY.md keys the sending origin on the trusted zone precisely because an origin the
 * untrusted engine chose would defeat every `event.origin` check in every bundle. What is owed is a routed
 * delivery whose sender is an attacker document at an origin the trusted zone stamps; nothing in this file
 * changes when it arrives.
 *
 * THE TARGET IS A NAVIGABLE'S ACTIVE WINDOW, WHICH IS WHY IT TAKES A WindowProxy. §9.3.3's steps are given a
 * targetWindow and the member runs them on `this`; with a cross-document target that Window is in
 * another agent — under this engine's one-WASM-instance-per-document rule, another WASM instance. The proxy is
 * where that indirection lives (see window_proxy.c) and it is why `source` on the event is a proxy rather than
 * a Window: the receiver holds a handle to the SENDER'S NAVIGABLE, not to a Window object it could never have.
 *
 * WHAT IS NOT BUILT, AND IS A CRASH RATHER THAN A WRONG ANSWER. A post whose target proxy names another
 * instance travels — the message, its origin, and the SENDING FLOW'S WORLD, because two arms of a fork post two
 * different messages and the receiver must not merge them into one timeline — but its TRANSFER LIST does not.
 * §2.7.8 has detached the transferables by the time the notice is built, and a holder is a live JS value of
 * this instance, so sending the bytes alone would destroy them silently. window_message_send_remote aborts
 * there instead, naming the holder each kind needs. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "core/structured_clone.h"
#include "core/events/event_target.h"
#include "core/events/message_event.h"
#include "core/events/message_port.h"
#include "core/frame/window_message.h"
#include "core/frame/window_proxy.h"
#include "core/dom/document.h"
#include "core/url/url.h"
#include "solver/concolic.h"
#include "core/idl_lang_types.h"
#include "solver/engine.h"
#include "solver/flow.h"
#include "solver/post_index.h"
#include "solver/attacker_window.h"
#include "solver/solve.h"   /* the @S oracle at the attacker page's receipt */
#include "solver/world.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */
#include "solver/reclaim.h"

/* THIS DOCUMENT'S WindowProxy is §7.2.3's ONE-per-navigable, and it is READ from where that rule lives
   rather than cached here: a same-origin child is a second realm in this agent, so a file-scope copy would be
   whichever document installed last and `e.source` from one document would have compared equal to the other's.
   The document handle is the identity, and window_proxy.c owns the mapping. */
static JSValueConst win_proxy(JSContext *ctx) { return document_window_proxy(ctx); }
static JSValue g_deliver_fn = JS_UNDEFINED;
static int     g_deliver_stepid = -1;   /* §9.3.3's queued delivery task, as a machine */

/* One queued post: the message, the origin check it still owes, and the target. Held as a JS Array for the
   reason a port's queue is one — it is frontier data, it has to park, and the collector should own it. */
/* PQ_SOURCE IS CAPTURED AT THE POST, not read at the delivery. §9.3.3 step 8.3's `source` is the INCUMBENT
   settings object's global — the window that CALLED postMessage — and the delivery task has no way to know
   that later: its callee is one function object for the agent, so the ctx it runs under is whichever realm
   minted it, and reading the sender from there named the first document for every post in the instance. This
   is §scheduler's rule that an operation which becomes a work item takes its inputs with it. */
/* PQ_SENDER_ORIGIN IS THE EVENT'S `origin`, AND IT TRAVELS RATHER THAN BEING READ AT DELIVERY. Within one
   instance it is always this agent's own — an agent is origin-keyed — which is why it could be a module static
   for as long as every post was local. A post from ANOTHER instance is cross-origin by construction, its
   origin is stamped by the trusted zone, and `event.origin` is the check every bundle in this corpus writes:
   answering it from the receiver's own origin would tell a page that a foreign message came from itself. */
/* PQ_ROUTED SAYS WHICH HALF OF THIS FILE BUILT THE ENTRY, and it is a FACT ABOUT THE POST rather than a flag:
   a message from ANOTHER INSTANCE is one the trusted zone handed in, so nothing in a replayed program re-causes
   it and the solver's routed census (solver/engine.h) is about exactly those. It travels on the entry for
   §scheduler's reason — an operation that becomes a work item takes its inputs with it — because by the time
   the task runs there is no other way to know: the callee is one function object per agent, so its realm names
   whichever document minted it and never the sender. */
/* PQ_SYMBOLS is the record's second array and NOT a second kind of holder -- structured_clone.h states why
   the two are separate fields, and the short of it is that the routing refusal below names a MessagePort and
   an ArrayBuffer as what to build, which is the wrong diagnosis for a concolic. It is APPENDED, because this
   enum is the only speller of these positions and PQ_N is derived from it. */
/* PQ_DATA_SRC is the attacker-source name this delivery's `data` is minted under, or null for a message whose
   sender is this agent. window_message_deliver_remote decides it where the stamp is in hand, so the task reads
   that decision rather than re-deriving it from the origin it carries. */
/* PQ_TARGET_DOCUMENT is window_proxy_active_document of the target when the task was queued: §9.3.3 step 8
   queues a global task given targetWindow, so the task's document is that Window's associated Document. */
enum { PQ_DATA = 0, PQ_HOLDERS, PQ_TARGET_ORIGIN, PQ_SOURCE, PQ_SENDER_ORIGIN, PQ_ROUTED, PQ_SYMBOLS, PQ_DATA_SRC,
       PQ_TARGET_DOCUMENT, PQ_N };

/* READ, NEVER DEFAULTED. A `JS_ToBool` over whatever came back would turn "the producer stopped writing this"
   into the perfectly plausible answer `false`, and the census would then quietly describe none of the routed
   deliveries while looking exactly like a session that received none. */
static bool delivery_is_routed(JSContext *ctx, JSValueConst entry)
{
    JSValue v = JS_GetPropertyUint32(ctx, entry, PQ_ROUTED);
    bool routed;

    DCHECK(JS_IsBool(v),
           "a queued window message does not say whether it was ROUTED — both halves of this file set the slot "
           "where they build the entry, so an entry without it was built by something else and the routed "
           "census would silently describe the wrong set of deliveries");
    routed = JS_ToBool(ctx, v) != 0;
    JS_FreeValue(ctx, v);
    return routed;
}

/* §9.3.3 step 8.1: the origin check happens IN THE TASK, not at the call — the target may have navigated
   between the post and the delivery, and the standard checks the origin it has THEN. `want` is the serialized
   target origin, or NULL for "*"; `have` is the target document's ORIGIN RECORD.
   THE TWO SIDES ARE NOT THE SAME KIND OF THING, and that asymmetry is the standard's rather than a shortcut:
   `targetOrigin` reaches this engine as a string — the page wrote one, or the trusted zone stamped one on a
   routed message — and a string can only ever name a TUPLE origin, because §7.1.1's opaque origin has "no
   serialization it can be recreated from". So the comparison is §7.1.1 step 2 with one side still in bytes,
   which is what origin_is_serialized_tuple is; an opaque target refuses every `want`, "null" included. */
static bool origin_matches(const char *want, const Origin *have)
{
    if (!want) return true;                       /* "*" — any origin */
    return origin_is_serialized_tuple(have, want);
}

/* HTML §9.3.3 Posting messages' QUEUED TASK, AS A MACHINE. The window post message steps queue ONE global
 * task on the posted message task source and its LAST step, 8.7, is "Fire an event named message at
 * targetWindow" — synchronous, in the task the origin check and the deserialize happened in. So the dispatch
 * is event_target_fire_run, the request
 * reach into §2.9, and not a second enqueue: enqueued again, a `message` listener ran behind every task already
 * standing, so `frame.postMessage(x, "*"); setTimeout(f, 0)` ran `f` first. A plain C callee had no other
 * option, because a fire it cannot park on is a fire it must queue. */
#define WM_DELIVER_STAGES(X) \
    X(WD_DESERIALIZE, "HTML §9.3.3 the window post message steps step 8.1-8.6 (the targetOrigin check, and " \
                      "StructuredDeserializeWithTransfer into the target window's realm)") \
    X(WD_FIRE,        "HTML §9.3.3 the window post message steps step 8.7 (fire an event named message at " \
                      "targetWindow, using MessageEvent)")
enum { WM_DELIVER_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const WM_DELIVER_STEPS[] = { WM_DELIVER_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr   hdr;
    uint8_t     fphase;   /* the fire request's own phase */
    /* WHICH OF §9.3.3 STEP 8'S ENDS THIS TASK REACHED, +1, so the zero js_mallocz leaves means "not yet". The
       task is a MACHINE and is therefore re-entered, so an end counted where it is DECIDED would be counted
       once per resume; recorded on the state, it is counted once per task. */
    uint8_t     end;
    JSValue     ev;       /* the MessageEvent, minted at WD_DESERIALIZE and held across the suspension (owned) */
    EventFireCb cb;       /* the fire request's buffer — the type carries §2.9's argument count */
} WmDeliverTask;

/* THE TASK'S ONE END, REPORTED WHERE IT HAPPENS. solver/engine.h declares the four and why one number could
   not say which; this is the only writer. A LOCAL post reaches the same ends and is not counted, because the
   census the four feed is about the records a PEER routed here — the ones a host handed in and can therefore
   ask about — and mixing the two would make a receiver's number depend on how much same-agent messaging the
   page happens to do. */
static void delivery_end(JSContext *ctx, WmDeliverTask *s, int end)
{
    DCHECK(s->end == 0, "§9.3.3 step 8's delivery task reported a SECOND end — its ends are exclusive by "
                        "construction (one is recorded and the task returns), so two is the machine being "
                        "re-entered past its own completion");
    DCHECK(end >= 0 && end < ROUTED_TASK_END_N, "§9.3.3 step 8's delivery task reported an end solver/engine.h "
                                                "does not name");
    s->end = (uint8_t)(end + 1);
    if (delivery_is_routed(ctx, step_arg(&s->hdr, 1)))
        engine_routed_task_end(end);
}

/* HTML §8.1.7.1 Definitions: "A task is runnable if its document is either null or fully active". The task's
   document is the target Window's associated Document (§9.3.3 step 8 queues a global task given targetWindow),
   and a navigable whose active document has since been replaced no longer shows it, so the task never runs: a
   message posted to a popup's initial about:blank is not delivered to the document its navigation loads. */
static bool delivery_document_replaced(JSContext *ctx, JSValueConst target, JSValueConst entry)
{
    JSValue v = JS_GetPropertyUint32(ctx, entry, PQ_TARGET_DOCUMENT);
    uint32_t queued;

    DCHECK(JS_IsNumber(v),
           "a queued window message does not name the target document it was queued for — both halves of this "
           "file set the slot where they enqueue the task");
    CHECK(JS_ToUint32(ctx, &queued, v) == 0, "window message: a delivery's target document did not convert");
    JS_FreeValue(ctx, v);
    DCHECK(queued <= window_proxy_active_document(target),
           "a queued window message names a target document the navigable has not shown yet — the slot is "
           "written from the target's own answer at the enqueue, and the answer only grows in one flow");
    return queued != window_proxy_active_document(target);
}

static int js_window_deliver_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    WmDeliverTask *s = st;
    JSValueConst target = step_arg(&s->hdr, 0);   /* the target WindowProxy */
    JSContext *tctx;
    int r;

    /* HTML §7.5.10 Destroying documents STEP 5 FROM THE OTHER SIDE — "Remove any tasks whose document is
       document from any task queue (without running those tasks)". This task's document is the TARGET's, and
       whether that walk reaches it depends on WHICH HALF OF THIS FILE ENQUEUED IT, which is why the same
       fact has to be stated here as well:
       the walk is keyed on the realm that ENQUEUED the job (JS_DropJobsForContext / engine.c's
       engine_drop_jobs), a LOCAL post is enqueued by the POSTER — so a destroyed target does not reach it at
       all — and a ROUTED one is enqueued by engine.c's flow_deliver in the RECEIVING document's realm, which is
       the very realm the walk keys on. So a routed delivery is removable there and a local one is not, and
       BOTH ends are the same end (solver/engine.h's ROUTED_TASK_TARGET_GONE, reported from both lines).
       This one is a POSITIVE statement rather than a guard: a navigable whose active document was destroyed has
       no Window to fire at and no listeners left to fire.
       ASKED AT EVERY STAGE, not only at the first: the destruction may be performed by one of this very
       document's own `message` listeners (`frameElement.remove()` in a handler), and the listeners after it
       belong to a document that no longer exists. Without this the fire's window_proxy_realm asks a destroyed
       navigable for an active document and crashes naming a capability that is not the missing one. */
    if (window_proxy_destroyed(target) || delivery_document_replaced(ctx, target, step_arg(&s->hdr, 1))) {
        /* AND THIS IS AN END, WHICH IS NOT THE SAME AS BEING THE END THIS TASK REACHED. Asked at every stage,
           so a listener that destroys the navigable mid-dispatch (`frameElement.remove()` in a handler) brings
           the machine back here AFTER the event was already fired — and that task's end is the FIRE. The one
           already recorded is therefore the one that stands; only a task that never got as far as the dispatch
           ends here. */
        if (!s->end) delivery_end(ctx, s, ROUTED_TASK_TARGET_GONE);
        JS_FreeValue(ctx, cb_result);
        JS_FreeValue(ctx, s->ev);
        s->ev = JS_UNDEFINED;
        return JS_STEP_DONE;
    }
    /* AND IT IS ASKED BEFORE THE DISPATCH, not after: STEP_DISPATCH jumps straight to the armed stage, so
       anything written between it and the first STEP_ARM is code no entry ever executes. */
    STEP_DISPATCH(WM_DELIVER_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(WD_DESERIALIZE);
    {
        JSValueConst entry = step_arg(&s->hdr, 1);
        StructuredWithTransfer swt;
        JSValue buf, want, data, source, sender_origin, noid, ports = JS_UNDEFINED;
        const char *want_s = NULL;
        size_t blen = 0;
        int k;

        JS_FreeValue(ctx, cb_result);
        /* EVERY OWNED FIELD BEFORE THE FIRST THING THAT CAN FAIL — the failure path tears this machine down
           through js_window_deliver_visit, which frees exactly what the state holds. */
        s->ev = JS_UNDEFINED;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        s->fphase = 0;
        want = JS_GetPropertyUint32(ctx, entry, PQ_TARGET_ORIGIN);
        if (!JS_IsNull(want)) {
            want_s = JS_ToCString(ctx, want);
            if (!want_s) {
                delivery_end(ctx, s, ROUTED_TASK_THREW);
                JS_FreeValue(ctx, want);
                return JS_STEP_ABRUPT;
            }
        }
        /* The origin the target has NOW — read through the proxy, so a flow that navigated it sees its own. */
        if (!origin_matches(want_s, window_proxy_origin(target))) {
            delivery_end(ctx, s, ROUTED_TASK_TARGET_ORIGIN);
            if (want_s) JS_FreeCString(ctx, want_s);
            JS_FreeValue(ctx, want);
            return JS_STEP_DONE;   /* §9.3.3 step 8.1: not same origin, so nothing is delivered */
        }
        if (want_s) JS_FreeCString(ctx, want_s);
        JS_FreeValue(ctx, want);
        /* The stage rests before a routed delivery's data, an attacker source, is minted: the solver may ask for
           a snapshot standing before that first read (concolic_source_cut_due), which the delivery waits for by
           yielding and re-entering this stage, whose steps above read and allocate nothing that outlives them. */
        {
            JSValue dsrc = JS_GetPropertyUint32(ctx, entry, PQ_DATA_SRC);
            int due = 0;

            DCHECK(JS_IsNull(dsrc) || JS_IsString(dsrc),
                   "a queued window message carries a data-source slot that is neither a source name nor null");
            if (JS_IsString(dsrc)) {
                const char *name = JS_ToCString(ctx, dsrc);

                CHECK(name != NULL, "window message: OOM reading a delivery's data-source name");
                due = concolic_source_cut_due(&name, 1);
                JS_FreeCString(ctx, name);
            }
            JS_FreeValue(ctx, dsrc);
            if (due) return JS_STEP_YIELD;
        }

        /* §9.3.3 step 8: THE DESERIALIZE AND THE EVENT BELONG TO THE TARGET'S REALM. The standard says "in
           targetWindow's relevant realm" for both, and it is not pedantry here: the deserialized objects and
           the MessageEvent are handed to the RECEIVING document's code, so building them under the delivery
           callee's own realm gave a child document a message whose every object belonged to the parent. */
        tctx = window_proxy_realm(ctx, target);
        DCHECK(tctx != NULL, "a window message was delivered to a navigable this agent holds no realm for");
        source = JS_GetPropertyUint32(ctx, entry, PQ_SOURCE);   /* the sender's proxy, taken at the post */
        /* §9.3.3 STEP 8.2's `origin`, HANDED ON AS THE VALUE IT IS. It used to be taken through JS_ToCString
           and re-minted inside the event, which was a round trip with nothing to gain from it — and which
           stopped being merely wasteful the moment the queue could hold an UNKNOWN one: a message from a
           CROSS-ORIGIN document carries an origin this engine may not decide (§9.3.2.2 "User agents"), so the
           slot holds a concolic, and coercing one is exactly what the unknown boundary refuses. */
        sender_origin = JS_GetPropertyUint32(ctx, entry, PQ_SENDER_ORIGIN);
        DCHECK(JS_IsString(sender_origin) || concolic_is(sender_origin),
               "a queued window message carried no sender origin — §9.3.3 step 8.2's `origin` is the one field "
               "a page's check is written against, and it is either this agent's serialization or the unknown "
               "principal of a document outside it");
        buf = JS_GetPropertyUint32(ctx, entry, PQ_DATA);
        swt.holders = JS_GetPropertyUint32(ctx, entry, PQ_HOLDERS);
        swt.symbols = JS_GetPropertyUint32(ctx, entry, PQ_SYMBOLS);
        swt.data.buf = JS_GetArrayBuffer(ctx, &blen, buf);
        swt.data.len = blen;
        DCHECK(swt.data.buf != NULL, "a queued window message held something that is not the bytes it stored");
        data = structured_deserialize_transfer(tctx, &swt, &ports);
        if (!JS_IsException(data)) solve_message_delivered(tctx, target, data);
        JS_FreeValue(ctx, buf);
        JS_FreeValue(ctx, swt.holders);
        JS_FreeValue(ctx, swt.symbols);

        /* §9.3.3 STEP 8.5's `messageClone`, AS AN ATTACKER SOURCE — the reason this file's header calls
           `message` one of the platform's richest.
           WHICH MESSAGES: exactly those whose ORIGIN IS UNKNOWN, which is the same fact read once rather than
           a second flag beside it. window_message_deliver_remote decides it, where the trusted zone's stamp is
           in hand and this agent's own origin can be compared against it; a post from THIS agent (an
           origin-keyed cluster — every document in it is this principal's) carries a serialization and its
           data is the app's own value, which must stay concrete or every same-origin frame's protocol would
           lose its example values for nothing.
           THE ARRIVED VALUE IS THE EXAMPLE, so §Attacker-sources' one-value rule holds here as everywhere: the
           handler's `if (e.data.type === "resize")` forks BOTH arms — which is what reaches the gated code —
           while the arm the real message took keeps the bytes that peer actually sent. */
        {
            JSValue dsrc = JS_GetPropertyUint32(ctx, entry, PQ_DATA_SRC);

            DCHECK(JS_IsNull(dsrc) || JS_IsString(dsrc),
                   "a queued window message carries a data-source slot that is neither a source name nor null — "
                   "both halves of this file write it where they build the entry");
            if (JS_IsString(dsrc) && !JS_IsException(data)) {
                const char *name = JS_ToCString(ctx, dsrc);
                char *shape;

                CHECK(name != NULL, "window message: OOM reading a delivery's data-source name");
                shape = lexbor_malloc(strlen(name) + 3);
                CHECK(shape != NULL, "window message: OOM composing a delivery's data-source shape");
                sprintf(shape, "{%s}", name);
                /* HTML §2.7.4 StructuredSerializeInternal throws for a Symbol and for a callable, so a
                   message's data is neither. */
                data = concolic_source_wrap(tctx, shape, name,
                                            CONCOLIC_TYF_ALL & ~(CONCOLIC_TYF_SYMBOL | CONCOLIC_TYF_FUNCTION), data);
                free(shape);
                JS_FreeCString(ctx, name);
            }
            JS_FreeValue(ctx, dsrc);
        }
        /* §9.1's `lastEventId`, which §9.3.3's window post message steps do not set — steps 8.2 and 8.3 name
           `data`, `origin` and `source`, so the member keeps the empty string its IDL gives it. Minted once,
           before the branch, because it is the same fact on both arms; stated at the call rather than
           defaulted inside the mint, because having no last event ID is a statement about §9.3.3 and not a
           hole. It is NOT the sender's origin re-used: they are different members of §9.1, and one
           local standing for both is the shape where a later diff giving one of them a value gives it to the
           other. */
        noid = JS_NewString(tctx, "");
        CHECK(!JS_IsException(noid), "§9.3.3: a delivered message's empty last event ID could not be allocated");
        if (JS_IsException(data)) {
            JS_FreeValue(tctx, JS_GetException(tctx));
            JS_FreeValue(tctx, ports);
            s->ev = message_event_new(tctx, "messageerror", JS_UNDEFINED, sender_origin, noid, source,
                                      JS_UNDEFINED);
        } else {
            /* §9.3.3 steps 8.2 and 8.3: the origin is the SENDER'S and the source is the sender's WindowProxy
               — which is what a handler's `event.origin` check is about, and the whole reason this event is
               worth anything to the solver. `ports` is `newPorts`: the MessagePorts among the
               [[TransferredValues]], so a transferred ArrayBuffer arrives inside `data` and is not one. */
            JSValue new_ports = message_event_ports_of(tctx, ports);
            JS_FreeValue(tctx, ports);
            if (JS_IsException(new_ports)) {
                delivery_end(ctx, s, ROUTED_TASK_THREW);
                JS_FreeValue(tctx, data);
                JS_FreeValue(tctx, noid);
                JS_FreeValue(ctx, sender_origin);
                JS_FreeValue(ctx, source);
                return JS_STEP_ABRUPT;
            }
            s->ev = message_event_new(tctx, "message", data, sender_origin, noid, source, new_ports);
            JS_FreeValue(tctx, data);
            JS_FreeValue(tctx, new_ports);
        }
        JS_FreeValue(tctx, noid);
        JS_FreeValue(ctx, sender_origin);
        JS_FreeValue(ctx, source);
        if (JS_IsException(s->ev)) {
            delivery_end(ctx, s, ROUTED_TASK_THREW);
            s->ev = JS_UNDEFINED;
            return JS_STEP_ABRUPT;
        }
        /* THE FIRE IS THE END, AND IT IS RECORDED AS THE DISPATCH IS ENTERED rather than after it returns.
           §9.3.3 step 8.7's fire is what a page's listener IS, so from this line the message has been
           delivered — and the dispatch suspends (it is a request into §2.9), so a task that is preempted,
           parked or torn down inside a listener has still delivered. Recorded after it, every one of those
           would read as a delivery that never reached the page. */
        delivery_end(ctx, s, ROUTED_TASK_FIRED);
        STEP_GOTO(s->hdr.stage, WD_FIRE, &s->fphase, NULL);
        return JS_STEP_YIELD;
    }

    STEP_ARM(WD_FIRE);
    /* THE REALM AND THE WINDOW ARE RESOLVED TOGETHER, at the moment the dispatch is made — a pair that
       disagreed would fire this document's event under another document's ctx. Re-reading them across the
       yield above is sound where holding one of the two would not be: the proxy's active document is per-flow
       state under the COW delta, and this flow has not navigated it between the two stages, so what another
       flow's navigation did is invisible here by construction. */
    tctx = window_proxy_realm(ctx, target);
    DCHECK(tctx != NULL, "§9.3.3's delivery resumed at its fire with no realm for the target navigable");
    DCHECK(JS_IsObject(s->ev), "§9.3.3's delivery resumed at its fire with no MessageEvent to dispatch");
    {
        JSValue w = window_proxy_window(tctx, target);

        r = event_target_fire_run(tctx, &s->fphase, STEP_CB(s->cb), w, s->ev, JS_UNDEFINED, cb_result,
                                  NULL, out_cb, out_argc);
        JS_FreeValue(tctx, w);
    }
    if (r > 0) return r;
    if (r < 0) return JS_STEP_ABRUPT;
    JS_FreeValue(tctx, s->ev);
    s->ev = JS_UNDEFINED;
    return JS_STEP_DONE;
}

static void js_window_deliver_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    WmDeliverTask *s = st;
    int k;

    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
}

static const JSTrampStepDef js_window_deliver_def = {
    sizeof(WmDeliverTask), js_window_deliver_step, NULL, 0,
    .visit = js_window_deliver_visit,
    .algorithm = "HTML §9.3.3 the posted message task source delivery task",
    .steps = WM_DELIVER_STEPS,
    .host_steps = 1   /* g_deliver_fn is only ever a queued task's callee */
};

/* The routed post's index record (solver/post_index.h): every path at which the message holds one of this
   sender's unknowns, with that unknown's source and shape, under the record's identity. */
typedef struct { JSContext *ctx; JSValueConst syms; PostIndexSymbol *out; size_t n, cap; } PostPaths;

static void post_paths_visit(void *opaque, uint32_t k, const char *path)
{
    PostPaths *pp = opaque;
    JSValue rec = JS_GetPropertyUint32(pp->ctx, pp->syms, k);
    JSValue sh = JS_GetPropertyUint32(pp->ctx, rec, 0), sr = JS_GetPropertyUint32(pp->ctx, rec, 1);
    const char *shape = JS_ToCString(pp->ctx, sh), *src = JS_ToCString(pp->ctx, sr);

    CHECK(shape != NULL && src != NULL, "window message: OOM reading a routed post's unknown");
    if (pp->n == pp->cap) {
        size_t c = pp->cap ? pp->cap * 2 : 4;
        PostIndexSymbol *a = lexbor_realloc(pp->out, c * sizeof *a);

        CHECK(a != NULL, "window message: OOM indexing a routed post's unknowns");
        pp->out = a;
        pp->cap = c;
    }
    pp->out[pp->n].src = reclaim_strdup(src);
    pp->out[pp->n].shape = reclaim_strdup(shape);
    pp->out[pp->n].path = reclaim_strdup(path);
    CHECK(pp->out[pp->n].src && pp->out[pp->n].shape && pp->out[pp->n].path,
          "window message: OOM indexing a routed post's unknowns");
    pp->n++;
    JS_FreeCString(pp->ctx, shape);
    JS_FreeCString(pp->ctx, src);
    JS_FreeValue(pp->ctx, sh);
    JS_FreeValue(pp->ctx, sr);
    JS_FreeValue(pp->ctx, rec);
}

/* The target's relation to the sending navigable, from the sender's side of the navigable tree. Proxies are
   compared by identity: a navigable has one WindowProxy in an agent (window_proxy_for_document). */
static const char *post_relation(JSContext *ctx, JSValueConst sender, JSValueConst target)
{
    JSValue sp = window_proxy_parent_navigable(ctx, sender), so = window_proxy_opener_navigable(ctx, sender);
    JSValue tp = window_proxy_parent_navigable(ctx, target), to = window_proxy_opener_navigable(ctx, target);
    const char *rel = "other";

    if (JS_VALUE_GET_PTR(sp) == JS_VALUE_GET_PTR(target) && JS_IsObject(sp)) rel = "parent";
    else if (JS_VALUE_GET_PTR(tp) == JS_VALUE_GET_PTR(sender) && JS_IsObject(tp)) rel = "child";
    else if (JS_VALUE_GET_PTR(so) == JS_VALUE_GET_PTR(target) && JS_IsObject(so)) rel = "opener";
    else if (JS_VALUE_GET_PTR(to) == JS_VALUE_GET_PTR(sender) && JS_IsObject(to)) rel = "opened";
    JS_FreeValue(ctx, sp);
    JS_FreeValue(ctx, so);
    JS_FreeValue(ctx, tp);
    JS_FreeValue(ctx, to);
    return rel;
}

/* §9.3.3 STEP 8 ACROSS INSTANCES — an EMISSION, and every part of that word is load-bearing.
 *
 * The bytes are already serialized and immutable, so nothing has to un-send this when the posting flow parks or
 * is outranked, and it needs no COW capture: that is why a message crosses as an emission rather than as shared
 * mutation. What the engine cannot do is ROUTE it — only the trusted zone knows which instance holds the target
 * document — and what it MUST NOT do is stamp the sender's origin. `event.origin` is the check every bundle in
 * this corpus writes; an origin the untrusted engine chose would defeat all of them, and would make the solver
 * report cross-origin XSS that is not real and miss the ones that are. So the notice carries no origin at all
 * and the offscreen adds the one it knows, exactly as SECURITY.md keys authorization on `sender.tab.url`.
 *
 * THE SENDING FLOW'S WORLD TRAVELS WITH IT, with its ancestry, because two arms of a fork post two messages
 * belonging to two contradictory worlds — and a peer that received only the bytes would merge them into a
 * timeline neither sender was in. What the receiver does with the vector is engine_route's: the delivery is
 * made by each live flow of the receiving document, in that flow's own timeline (the page's listener was
 * registered by a script and lives in the delta of the flow that ran it), CONJOINED with this instance's
 * segment for the world named here — which the ancestry is what materializes, by forking the nearest ancestor
 * the receiver already holds.
 *
 * THE BYTES RIDE AS BASE64 because the notice channel is text. The codec is the ENGINE'S (JS_Base64Encode) —
 * the one the spec already made it implement for `btoa` — rather than a second one grown here. */
static void window_message_send_remote(JSContext *ctx, JSValueConst target, JSValueConst entry)
{
    Flow *f = flow_running();
    JSValue buf = JS_GetPropertyUint32(ctx, entry, PQ_DATA);
    JSValue want = JS_GetPropertyUint32(ctx, entry, PQ_TARGET_ORIGIN);
    const char *want_s = NULL;
    uint8_t *bytes;
    size_t blen = 0, b64_cap, n;
    char *head, *op, *b64, *notice;
    JSValue holders = JS_GetPropertyUint32(ctx, entry, PQ_HOLDERS);
    uint32_t nheld = structured_transfer_len(ctx, holders);
    JSValue syms = JS_GetPropertyUint32(ctx, entry, PQ_SYMBOLS);
    StructuredData plain = { NULL, 0 };
    uint8_t *own_bytes;
    size_t own_len;

    /* §9.4.4's MessagePort crosses as its wire form (message_port_holder_ship). Every other transferable is
       still missing one, and §2.7.8 has already detached it here, so the message is not sent at all rather than
       sent with its body naming a holder the record cannot carry. */
    for (uint32_t k = 0; k < nheld; k++) {
        JSValue data = structured_holder_of(ctx, holders, k, "MessagePort");

        if (JS_IsUndefined(data)) {
            DFAIL("HTML §9.3.3 window post message steps step 8: postMessage transferred an object that is not a "
                  "MessagePort to another instance. Build that interface's wire form beside the MessagePort's, "
                  "the bytes of an ArrayBuffer as a base64 field");
            JS_FreeValue(ctx, holders);
            JS_FreeValue(ctx, syms);
            JS_FreeValue(ctx, want);
            JS_FreeValue(ctx, buf);
            return;
        }
        JS_FreeValue(ctx, data);
    }
    CHECK(f != NULL, "a cross-instance post was made outside a flow — there would be no world to carry and no "
                     "point on a path to place its arrival by");
    bytes = JS_GetArrayBuffer(ctx, &blen, buf);
    DCHECK(bytes != NULL, "a queued window message held something that is not the bytes it stored");
    own_bytes = bytes;
    own_len = blen;
    /* The triples cross as their examples, the bytes a browser without the solver sends. Every routed sender
       is cross-origin to its receiver (an instance is one origin-keyed agent cluster of one browsing context
       group, and a WindowProxy does not leave its group), so window_message_deliver_remote mints the whole of
       `data` as attacker input and forks every branch on it; a sender's source name minted in that heap would
       name the receiver's own input of the same name. Which of this sender's sources sits at which path stays
       here, in the routed-post index below. */
    if (structured_transfer_len(ctx, syms) > 0) {
        StructuredWithTransfer rec = { { bytes, blen }, holders, syms };

        CHECK(structured_examples_serialize(ctx, &rec, &plain) == 0,
              "window message: a queued message's examples could not be serialized again");
        bytes = plain.buf;
        blen = plain.len;
    }
    head = engine_record_head("windowproxy.post", world_doc_name(window_proxy_doc(target)), f);

    b64_cap = JS_Base64EncodedSize(blen) + 1;
    b64 = lexbor_malloc(b64_cap);
    CHECK(b64 != NULL, "window message: OOM encoding a cross-instance post — a dropped message is a delivery "
                       "the peer never makes and a handler this solver never reaches");
    n = JS_Base64Encode(b64, b64_cap, bytes, blen);
    CHECK(n > 0 || blen == 0, "the base64 buffer was sized wrong for this message");
    b64[n] = 0;

    /* §9.3.3 step 8.1's origin check is the RECEIVER'S to make — it tests the target's origin at DELIVERY, and
       the target may navigate between this call and then — so the requested target origin travels rather than
       being resolved here. "*" is the spec's any-origin, and an absent one means the same. */
    if (!JS_IsNull(want) && !JS_IsUndefined(want))
        want_s = JS_ToCString(ctx, want);
    b64_cap = strlen(head) + strlen(want_s ? want_s : "*") + n + 8;
    op = lexbor_malloc(b64_cap);
    CHECK(op != NULL, "window message: OOM building the cross-instance post notice");
    snprintf(op, b64_cap, "%s\t%s\t%s", head, want_s ? want_s : "*", b64);
    /* The transferred ports, `-` for none, else each one's wire form in holder order separated by ','. Port k
       is the pair `<id>.<k>`, <id> naming the record up to this field (window_message_record_id), so every
       timeline admitting the record names one pair alike, and the trusted zone registers which instance holds
       each end as it routes the record. */
    {
        char pid[17], pair[32], *full;
        size_t plen = 1, pcap = 2;
        char *ports = lexbor_malloc(pcap);

        CHECK(ports != NULL, "window message: OOM building a post's transferred ports");
        strcpy(ports, "-");
        window_message_record_id(op, pid);
        for (uint32_t k = 0; k < nheld; k++) {
            JSValue data = structured_holder_of(ctx, holders, k, "MessagePort");
            char *w;
            size_t wn;

            snprintf(pair, sizeof pair, "%s.%u", pid, k);
            w = message_port_holder_ship(ctx, data, pair, world_doc_name(window_proxy_doc(target)));
            JS_FreeValue(ctx, data);
            wn = strlen(w);
            if (plen + wn + 2 > pcap) {
                pcap = (plen + wn + 2) * 2;
                ports = lexbor_realloc(ports, pcap);
                CHECK(ports != NULL, "window message: OOM building a post's transferred ports");
            }
            if (k == 0) plen = 0;
            else ports[plen++] = ',';
            memcpy(ports + plen, w, wn + 1);
            plen += wn;
            free(w);
        }
        full = lexbor_malloc(strlen(op) + plen + 2);
        CHECK(full != NULL, "window message: OOM building the cross-instance post notice");
        sprintf(full, "%s\t%s", op, ports);
        free(ports);
        free(op);
        op = full;
    }
    if (plain.buf) {
        StructuredWithTransfer rec = { { own_bytes, own_len }, holders, syms };
        PostPaths pp = { ctx, syms, NULL, 0, 0 };
        JSValue source = JS_GetPropertyUint32(ctx, entry, PQ_SOURCE);
        PostIndexHead h;
        char id[17];
        size_t i;

        structured_symbol_paths(ctx, &rec, post_paths_visit, &pp);
        window_message_record_id(op, id);
        h.id = id;
        h.target_doc = world_doc_name(window_proxy_doc(target));
        h.target_origin = want_s ? want_s : "*";
        h.relation = post_relation(ctx, source, target);
        /* A message whose every unknown sits where the walk does not reach (residual at
           structured_symbol_paths) states no path, and so no record. */
        if (pp.n > 0) post_index_record(&h, pp.out, pp.n);
        for (i = 0; i < pp.n; i++) {
            free((char *)pp.out[i].src);
            free((char *)pp.out[i].shape);
            free((char *)pp.out[i].path);
        }
        free(pp.out);
        JS_FreeValue(ctx, source);
    }
    JS_FreeValue(ctx, syms);
    JS_FreeValue(ctx, holders);
    /* The notice is the record and then the posting flow's reply clock (engine.h's engine_reply_clock), the point
       on its path the post was made at, which the zone places the receiver's due point by. The clock is the
       zone's transport field and is not routed: the record's text names the receiver's source
       (window_message_record_id), and a source name may not move with the work a path took to reach it. */
    {
        char clock[ENGINE_CLOCK_TOKEN_CAP];

        engine_notice_clock(clock);
        notice = lexbor_malloc(strlen(op) + sizeof clock + 2);
        CHECK(notice != NULL, "window message: OOM building the cross-instance post notice");
        snprintf(notice, strlen(op) + sizeof clock + 2, "%s\t%s", op, clock);
    }
    engine_routed_notify(ctx, notice);
    free(notice);
    free(head);
    free(op);
    free(b64);
    if (plain.buf) structured_data_free(ctx, &plain);
    if (want_s) JS_FreeCString(ctx, want_s);
    JS_FreeValue(ctx, want);
    JS_FreeValue(ctx, buf);
}

/* THE INBOUND HALF: a message the trusted zone ROUTED here from another instance. It is the same §9.3.3 step 8
   task the local path enqueues, built from the wire fields instead of from a call — which is the point, because
   a delivery that took a different path would be a second implementation of the one thing this file does.
 *
 * THE ORIGIN IS THE HOST'S TO SUPPLY and this function takes it as an argument rather than deriving it: the
 * engine is untrusted (SECURITY.md), so an origin it computed for a foreign message would be a forgery every
 * `event.origin` check in every bundle would then trust.
 *
 * THE SOURCE IS A REMOTE PROXY for the sending document, which is what makes `event.source.postMessage(...)` —
 * the reply half of every real messaging protocol — resolve to a route back rather than to null.
 *
 * THE WORLD IS ALREADY INSTALLED WHEN THIS RUNS, and WHICH world is the caller's statement rather than this
 * file's — the two callers answer it differently because their documents hold state differently. The solver
 * engine delivers from inside a RECEIVING FLOW (engine.c's flow_deliver, with that flow's delta applied and the
 * sender's segment asserted to add nothing to it), because a document's state there IS its flows. The WPT host
 * has no per-flow timelines — its documents' scripts run with captures dropped, so their listeners are baseline
 * — and installs the SENDING world's segment, which is the same answer for a document whose state is baseline.
 * What both owe is the same one thing: the world installed must be one in which the receiving document's
 * listeners exist, and neither this function nor any local check can decide that. */
/* The attacker sources one routed delivery mints (see window_message.h): `message.data:<id>` with <id> FNV-1a 64
   over the routed record's text, so every timeline admitting the record, a cold resume rebuilding it and a later
   session all name the same delivery the same way, and two deliveries never share a data pin; and
   `message.origin:<id>` with <id> over the sending document's name, so every message it posts shares one. Declared on first sight and given back with this component's claims.
   The encode set is empty: §9.3.3 step 7 hands the message to StructuredSerializeWithTransfer and step 8.4
   takes it back through StructuredDeserializeWithTransfer, neither of which transforms a string. The origin is
   a principal and the data is not: the attacker writes `data` and merely owns `origin` (§9.3.2.1 "Authors",
   §9.3.2.2 "User agents"), so a pin on the origin demands a sender (concolic_declare_source_principal).
   Named residual. Not covered: two records with identical text (one sender timeline posting the same bytes
   twice) share a name. Next diff builds: the per-record id engine.c's routed-record ledger names as its own
   residual, carried with the record, hashed here in place of the text. Absence shows as: a handler's second
   identical message reading the first one's pinned value. */
bool window_message_delivery_source_named(const char *src)
{
    static const char *const prefix[] = { MESSAGE_DATA_SRC ":", MESSAGE_ORIGIN_SRC ":" };

    for (size_t i = 0; i < sizeof prefix / sizeof *prefix; i++) {
        size_t n = strlen(prefix[i]);

        if (strncmp(src, prefix[i], n) || strlen(src + n) != 16) continue;
        return strspn(src + n, "0123456789abcdef") == 16;
    }
    return false;
}

void window_message_record_id(const char *record, char out[17])
{
    uint64_t h = 1469598103934665603ull;
    const unsigned char *p;

    DCHECK(record != NULL && *record, "a routed record's identity was asked of no record");
    for (p = (const unsigned char *)record; *p; p++) { h ^= *p; h *= 1099511628211ull; }
    snprintf(out, 17, "%016llx", (unsigned long long)h);
}

void window_message_delivery_source_names(const char *record, const char *sender, char *data_src, char *origin_src,
                                          size_t cap)
{
    char id[17], sid[17];
    int nd, no;

    DCHECK(record != NULL && *record && sender != NULL && *sender && data_src != NULL && origin_src != NULL,
           "a routed delivery's sources were named from no record, no sender or into no room");
    window_message_record_id(record, id);
    window_message_record_id(sender, sid);
    nd = snprintf(data_src, cap, MESSAGE_DATA_SRC ":%s", id);
    no = snprintf(origin_src, cap, MESSAGE_ORIGIN_SRC ":%s", sid);
    CHECK(nd > 0 && (size_t)nd < cap && no > 0 && (size_t)no < cap,
          "window message: a delivery's source names did not fit their room");
}

void window_message_delivery_sources(const char *record, const char *sequence, const char *sender, char *data_src,
                                     char *origin_src, size_t cap)
{
    char qid[17], event[sizeof MESSAGE_DATA_SRC + 18];

    window_message_delivery_source_names(record, sender, data_src, origin_src, cap);
    if (!concolic_source_declared_by(WM_COMPONENT, data_src)) {
        concolic_declare_source(WM_COMPONENT, data_src, "", 0, SRC_DELIVER_CROSS_DOCUMENT_MESSAGE);
        if (sequence) {
            window_message_record_id(sequence, qid);
            snprintf(event, sizeof event, MESSAGE_DATA_SRC ":%s", qid);
            concolic_declare_source_event(WM_COMPONENT, data_src, event);
        }
    }
    if (!concolic_source_declared_by(WM_COMPONENT, origin_src)) {
        concolic_declare_source(WM_COMPONENT, origin_src, "", 0, SRC_DELIVER_CROSS_DOCUMENT_MESSAGE);
        concolic_declare_source_principal(WM_COMPONENT, origin_src);
    }
}

void window_message_deliver_remote(JSContext *ctx, const char *record, const char *sender_doc,
                                   const char *sender_origin, const char *target_origin, const uint8_t *bytes,
                                   size_t len, JSValue holders)
{
    JSValue entry, buf, target, source;

    DCHECK(sender_doc && *sender_doc, "a routed message named no sending document — `event.source` would have "
                                      "nothing to name and a reply could not be routed back");
    DCHECK(sender_origin && *sender_origin,
           "a routed message carried no origin — only the trusted zone may stamp one, and a delivery without it "
           "would have to invent the one field a page's check is written against");
    target = win_proxy(ctx);
    DCHECK(!JS_IsUndefined(target), "a message was routed to an instance whose own WindowProxy does not exist");

    buf = JS_NewArrayBufferCopy(ctx, bytes, len);
    entry = JS_IsException(buf) ? buf : JS_NewArray(ctx);
    CHECK(!JS_IsException(entry), "window message: OOM receiving a routed message");
    /* §7.2.3's proxy for the SENDER, minted remote because that document lives in the instance that sent
       this. Its origin is the stamped one — the same value `event.origin` reports, and the value a
       same-origin check inside the peer would be made against. */
    /* THE STAMPED SERIALIZATION BECOMES A RECORD HERE, and it is the peer's own: origin_parse mints a fresh
       opaque origin for "null", so a sandboxed peer is same origin with nothing on this side — which is right,
       since two Documents sharing ONE opaque origin share an agent cluster and therefore an instance. */
    /* THROUGH THE ONE DOOR, which is also the fix for an identity this file was quietly breaking: a fresh
       proxy per delivery made `a.source === b.source` false for two messages from ONE document, and a reply
       posted back through the second reached the same navigable by a second name. The FIRST delivery from a
       document mints; every one after it answers with that object. */
    source = window_proxy_for_document(ctx, world_doc_intern(sender_doc), origin_parse(sender_origin), NULL,
                                       JS_UNDEFINED, JS_NULL);
    CHECK(!JS_IsException(source), "the sending document's WindowProxy could not be allocated");
    JS_DefinePropertyValueUint32(ctx, entry, PQ_DATA, buf, JS_PROP_C_W_E);
    /* The holders the record carried (window_message_route), JS_UNDEFINED for a post that transferred nothing. */
    JS_DefinePropertyValueUint32(ctx, entry, PQ_HOLDERS, holders, JS_PROP_C_W_E);
    /* And no symbols: window_message_send_remote writes each triple as its example, because this delivery's
       `data` is unknown input as a whole by §9.3.3 step 8.2's principal test below. */
    JS_DefinePropertyValueUint32(ctx, entry, PQ_SYMBOLS, JS_UNDEFINED, JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, entry, PQ_TARGET_ORIGIN,
                                 (target_origin && strcmp(target_origin, "*")) ? JS_NewString(ctx, target_origin)
                                                                       : JS_NULL, JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, entry, PQ_SOURCE, source, JS_PROP_C_W_E);
    /* §9.3.3 STEP 8.2's `origin` — AND THE ONE PLACE THIS ENGINE DECIDES WHETHER A MESSAGE IS ATTACKER INPUT.
     *
     * THE TEST IS THE PRINCIPAL, AND IT IS THE SPEC'S OWN. §9.3.2.2 "User agents" states the basis of the
     * whole API: "the integrity of this API is based on the inability for scripts of one origin to post
     * arbitrary events … to objects in other origins". So a message from a document that is NOT same origin
     * with this agent is, from the receiver's side, indistinguishable from one an attacker sent — the attacker
     * registers a domain and posts from it, which is a capability every cross-origin sender already has — and
     * its `data` and its `origin` are both unknown external input. Every routed sender is one: a same-origin
     * document of this browsing context group is a realm of this instance, never a peer.
     *
     * THE STAMPED ORIGIN IS THE EXAMPLE AND NOT THE ANSWER. It is a real measurement — the trusted zone made
     * it, and SECURITY.md is why this engine may not — so the concolic carries it and a branch marks the arm
     * that origin really takes as the primary one; what it must not do is DECIDE the branch, because the
     * attacker chooses which origin posts. Handing the serialization over concrete would let
     * `if (e.origin !== TRUSTED) return;` prune the arm every real postMessage XSS lives on.
     *
     * `origin_is_serialized_tuple` IS THE COMPARISON AND NOT A strcmp, for the reason origin_matches states one
     * screen up: HTML §7.1.1 Origins defines an opaque origin as "An internal value, with no serialization it
     * can be recreated from (it is serialized as "null" per serialization of an origin), for which the only
     * meaningful operation is testing for equality" — BOTH halves of which this comparison rests on, and the
     * second was cut off here for as long as the first was mis-transcribed as "has no". Equality-only is why
     * an opaque agent is same origin with nothing, another "null" included; un-recreatable-from-its-
     * serialization is why the tuple test is the only side of this that can be asked with one operand still in
     * bytes. */
    DCHECK(!origin_is_serialized_tuple(origin_agent(), sender_origin),
           "a message was routed here from a sender same origin with this agent — an instance is the one "
           "origin-keyed agent cluster of its browsing context group, so that sender is a realm of this "
           "instance and its post is the local path; the trusted zone provisioned two instances for one cluster");
    {
        char dsrc[64], osrc[64], oshape[68];
        JSValue org;

        window_message_delivery_sources(record, NULL, sender_doc, dsrc, osrc, sizeof dsrc);
        snprintf(oshape, sizeof oshape, "{%s}", osrc);
        org = concolic_source_wrap(ctx, oshape, osrc, idl_member_types("MessageEvent", "origin"),
                                   JS_NewString(ctx, sender_origin));
        JS_DefinePropertyValueUint32(ctx, entry, PQ_DATA_SRC, JS_NewString(ctx, dsrc), JS_PROP_C_W_E);
        /* A CONFORMANCE HOST HAS NO SOURCE OVERLAY and gets the string back unchanged (solver/concolic.h), so
           this line is not a fork in behaviour — it is the same delivery with the solver's half added where
           the solver is installed. What it must never be is UNDEFINED: that would be the one field every
           bundle's security check reads, arriving absent. */
        CHECK(!JS_IsException(org),
              "window message: the sending origin of a routed cross-origin message could not be allocated");
        JS_DefinePropertyValueUint32(ctx, entry, PQ_SENDER_ORIGIN, org, JS_PROP_C_W_E);
    }
    /* THIS IS THE ROUTED HALF, and the slot says so at the one place that knows. */
    JS_DefinePropertyValueUint32(ctx, entry, PQ_ROUTED, JS_TRUE, JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, entry, PQ_TARGET_DOCUMENT,
                                 JS_NewUint32(ctx, window_proxy_active_document(target)), JS_PROP_C_W_E);
    {
        JSValueConst args[2];
        args[0] = target;
        args[1] = entry;
        JS_EnqueueCallTask(ctx, g_deliver_fn, 2, args, TASK_SOURCE_POSTED_MESSAGE);   /* §9.3.3 step 8 */
    }
    JS_FreeValue(ctx, entry);
}

/* THE RECORD'S OWN TAIL, READ WHERE IT WAS WRITTEN. window_message_send_remote builds
   `windowproxy.post\t<target>\t<world>\t<marks>\t<targetOrigin>\t<base64>\t<ports>`; the first three fields are the
   TRANSPORT's (which instance, whose timeline, the sender's path marks) and are read by the router, and
   everything after them is this file's — so
   this is where they are taken apart. A host that split them itself was the second half of the format, written
   where nothing can check it against the writer, and both hosts that had one had written a different one.
   `tail` is `<targetOrigin>\t<base64>\t<ports>`. */
void window_message_route(JSContext *ctx, const char *record, const char *tail, const char *sender_doc,
                          const char *sender_origin)
{
    const char *b64, *ports;
    char *want;
    uint8_t *bytes;
    size_t b64n, cap, blen;
    int err = 0;
    JSValue holders = JS_UNDEFINED;

    DCHECK(tail != NULL, "a routed window message carried no payload fields");
    b64 = strchr(tail, '\t');
    DCHECK(b64 != NULL, "a routed window message had no base64 field — the record was built by something that "
                        "is not window_message_send_remote, so the two halves of this format disagree");
    want = reclaim_strndup(tail, (size_t)(b64 - tail));
    CHECK(want != NULL, "window message: OOM reading a routed message's target origin");
    b64++;
    ports = strchr(b64, '\t');
    DCHECK(ports != NULL && ports[1] != 0, "a routed window message had no ports field — the record was built by "
                                           "something that is not window_message_send_remote");
    b64n = (size_t)(ports - b64);
    ports++;
    if (strcmp(ports, "-")) {
        char *list = reclaim_strdup(ports), *save = NULL, *one;

        CHECK(list != NULL, "window message: OOM reading a routed message's ports");
        for (one = strtok_r(list, ",", &save); one; one = strtok_r(NULL, ",", &save))
            holders = structured_holders_append(ctx, holders, "MessagePort",
                                                message_port_holder_landed(ctx, one, sender_doc));
        free(list);
    }
    cap = JS_Base64DecodedMax(b64n) + 1;
    bytes = lexbor_malloc(cap);
    CHECK(bytes != NULL, "window message: OOM receiving a routed message");
    blen = JS_Base64Decode(bytes, cap, b64, b64n, &err);
    CHECK(err == 0, "a routed message did not survive the text channel it crossed — the bytes the peer sent and "
                    "the bytes this instance decoded are not the same message");
    window_message_deliver_remote(ctx, record, sender_doc, sender_origin, want, bytes, blen, holders);
    free(bytes);
    free(want);
}

/* §9.3.3's `WindowPostMessageOptions.targetOrigin` DEFAULT, STATED ONCE and read from two places that must not
   drift. The declaration places it on the converted dictionary (§3.2.17 step 4.1.5), so `postMessage(m, {})`
   arrives here carrying it; a call passing NO second argument never reaches the conversion at all, and §3.6
   step 15 answers that with `optional WindowPostMessageOptions options = {}`'s own default — a dictionary
   whose every member takes ITS default, which is this same value. `postMessage(m)` therefore posts to the
   sender's own origin, not to "*", which is what a second literal here would quietly have made it. */
#define POST_TARGET_ORIGIN_DEFAULT "/"

/* HTML §9.3.3 "Posting messages"' window post message steps, step 8's task, at the attacker page's window
   (solver/attacker_window.h). That page's agent is no instance's, so its event loop orders nothing this agent
   observes and the task runs at the post, where the sender's facts the @S oracle reads (which flow, which program)
   are the post's own. Step 8.4 deserializes in the sender's realm, since the attacker page's is not here; the
   witness's data is a Number, which no realm changes.
   Named residual. Not covered: a message the page's own code posts to the attacker page (an opener handshake
   carrying a token) is received and recorded nowhere. Next diff builds: a record of each received message with
   its data's provenance. Absence shows as: a page posting its state to `opener` under targetOrigin `*` and no
   record saying the attacker page receives it. */
static void window_message_post_attacker(JSContext *ctx, JSValueConst entry)
{
    JSValue want = JS_GetPropertyUint32(ctx, entry, PQ_TARGET_ORIGIN);
    JSValue buf, ports = JS_UNDEFINED, data;
    StructuredWithTransfer swt;
    size_t blen = 0;
    bool same = true;

    /* Step 8.1. The entry holds null for `*` and otherwise the serialization of step 5's origin. */
    DCHECK(JS_IsNull(want) || JS_IsString(want), "a queued post's target origin is neither `*` nor a serialization");
    if (JS_IsString(want)) {
        const char *w = JS_ToCString(ctx, want);
        char *o = attacker_window_origin();

        CHECK(w != NULL, "window message: OOM reading a post's target origin");
        same = !strcmp(w, o);
        JS_FreeCString(ctx, w);
        free(o);
    }
    JS_FreeValue(ctx, want);
    if (!same) return;
    buf = JS_GetPropertyUint32(ctx, entry, PQ_DATA);
    swt.holders = JS_GetPropertyUint32(ctx, entry, PQ_HOLDERS);
    swt.symbols = JS_GetPropertyUint32(ctx, entry, PQ_SYMBOLS);
    swt.data.buf = JS_GetArrayBuffer(ctx, &blen, buf);
    swt.data.len = blen;
    DCHECK(swt.data.buf != NULL, "a queued window message held something that is not the bytes it stored");
    data = structured_deserialize_transfer(ctx, &swt, &ports);
    JS_FreeValue(ctx, buf);
    JS_FreeValue(ctx, swt.holders);
    JS_FreeValue(ctx, swt.symbols);
    JS_FreeValue(ctx, ports);
    /* Step 8.4's catch: a message the attacker page cannot deserialize fires `messageerror` there, which no
       witness listens for. */
    if (JS_IsException(data)) {
        JSValue exc = JS_GetException(ctx);

        CHECK(!JS_IsOutOfMemoryError(ctx, exc), "window message: OOM deserializing a post to the attacker page");
        JS_FreeValue(ctx, exc);
        return;
    }
    solve_witness_received(ctx, data);
    JS_FreeValue(ctx, data);
}


/* §9.3.3's `postMessage(message, options)` and the legacy `postMessage(message, targetOrigin, transfer)`.
 *
 * THE ARGUMENTS ARRIVE CONVERTED, AND THE OVERLOAD IS ALREADY RESOLVED. Both of this member's second-argument
 * shapes were read from C: `targetOrigin` with a JS_GetPropertyStr and a ToString on whatever came back, and
 * the transfer list with a `length`-and-indices walk — a getter, a Proxy trap and a `toString` of the page's,
 * in an activation with no flow base under any of them. The declaration performs all three now
 * (IDL_USVSTRING_OR_DICT for §3.6's split, IDL_SEQUENCE_OBJECT for §3.2.21's iterator protocol), so what this
 * body sees at position 1 is either a real STRING or an engine-built OBJECT holding converted members, and
 * asking which is reading the arm back off a value the engine made rather than duck-typing the page's. */
static JSValue js_window_post(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValueConst second = argc > 1 ? argv[1] : JS_UNDEFINED;
    JSValue transfer = JS_UNDEFINED, tov, want = JS_NULL, entry, buf;
    StructuredWithTransfer swt;
    const char *to = NULL;
    /* §9.3.3 POSTS TO THE WINDOW IT WAS CALLED ON, and the receiver is how that is known. This discarded
       `this_val` and always delivered to THIS window, so `iframe.contentWindow.postMessage(m, "*")` — which is
       most of the real uses of this method — fired the message at the sender. Nothing could be routed by a
       target that was never read. `window.postMessage(...)` calls it on the global, which is this navigable's
       own proxy; a call on a proxy targets that proxy. */
    JSValueConst target = window_proxy_is(this_val) ? this_val : win_proxy(ctx);

    (void)magic;
    DCHECK(!JS_IsUndefined(target), "postMessage ran before this window's WindowProxy existed");
    /* THE OVERLOAD, READ BACK OFF THE CONVERTED VALUE. A STRING is §3.6's longer entry — the legacy
       `(message, targetOrigin, transfer)` — and an ENGINE-BUILT OBJECT is the options dictionary the
       declaration built. An OMITTED second argument is that dictionary too, and that is the declaration's
       doing rather than this body's: `optional WindowPostMessageOptions options = {}` means an absent one IS a
       dictionary carrying every member's default, which the argument machine materializes (core/idl_args.c,
       idl_type_is_dictionary). The sentence that used to stand here said `undefined` reached this body and
       that idl_dict_get answered the defaults for it — it does not: it answers UNDEFINED, so
       `window.postMessage(msg)` read an undefined target origin where §9.3.3 reads the IDL's "/".
       AND A CONCOLIC IS THE USVString ENTRY, WHICH IS WHY THE TEST MAY NOT ASK `JS_IsString` ALONE. Web IDL
       §3.6 Overload resolution algorithm answers the overload in two ways and the argument count selects
       between them: step 4 removes the options entry from the count alone at three arguments, and where it
       removes neither, step 12's clause chain reads the VALUE. Over an unknown that chain was decided by a
       fact about this engine's value class — a concolic wears an ordinary Object and step 12.11 names the
       dictionary entry for any Object — so IDL_USVSTRING_OR_DICT answers idl_concolic_rule
       IDL_CONCOLIC_FORKS and forks at its own resolution site with the dictionary as outcome 0. Both worlds
       then run, and neither can present a concolic HERE except step 12.15's USVString world: the dictionary
       entry builds an engine object out of the members it converted, and §3.2.12's scalar value conversion is
       not performed on unknown external input, so the USVString entry places the unknown itself — at the
       forked arity and at the arity step 4 already decided alike. `JS_IsString` alone is the test a concolic
       fails BY CONSTRUCTION, which is how every unknown used to be read as an options dictionary and have
       `targetOrigin` fetched off it.
       WHAT IS STILL MISSING IS DOWNSTREAM AND IT IS ONE MECHANISM, so it is stated ONCE, at the value it is
       about: `concolic_is(tov)` below. All three roads end at HTML §9.3.3 Posting messages step 8.1's origin
       comparison, so a second crash up here would be a second copy of that one claim. */
    DCHECK(JS_IsString(second) || JS_IsObject(second),
           "postMessage's second argument reached the body as neither a string nor an object — "
           "IDL_USVSTRING_OR_DICT places a string for §3.6 step 12.15's entry, an engine-built dictionary for "
           "step 12.11's, and unknown external input as itself on the forked USVString world; an OMITTED "
           "argument is the `= {}` dictionary rather than an absent one");
    DCHECK(JS_IsString(second) || concolic_is(second) || argc <= 2,
           "postMessage was called with three arguments and a second that is neither a string nor unknown "
           "external input — Web IDL §3.6 Overload resolution algorithm step 4 removes the options entry at "
           "that arity, so the conversion owed a USVString here, and §3.2.12's scalar value conversion is one "
           "it does not perform on an unknown");
    if (JS_IsString(second) || concolic_is(second)) {
        tov = JS_DupValue(ctx, second);
        transfer = argc > 2 ? JS_DupValue(ctx, argv[2]) : JS_UNDEFINED;
    } else {
        tov = idl_dict_get(ctx, second, "targetOrigin");
        transfer = idl_dict_get(ctx, second, "transfer");
    }
    if (JS_IsUndefined(tov)) tov = JS_NewString(ctx, POST_TARGET_ORIGIN_DEFAULT);
    if (JS_IsException(tov)) { JS_FreeValue(ctx, transfer); return JS_EXCEPTION; }
    /* THE ONE PLACE THE MISSING FORK IS NAMED, AND EVERY ROAD REACHES IT. `postMessage(msg,
       {targetOrigin: location.hash})` arrives with a real Object, the dictionary entry correctly chosen, and
       the UNKNOWN one member inside it — Web IDL §3.2.17 Dictionary types' member loop crosses that member as
       itself, so it lands here exactly as the USVString entry's own unknown does. The shape assert below once
       answered "the declaration lost its default" for it: a report about the conversion, for a value the
       conversion handled exactly as designed.
       IT IS A CONTROL-FLOW VALUE AND NOT A CARRIED ONE, which is what makes crossing insufficient here where
       it is sufficient for a DOMString a body merely stores. This string decides §9.3.3 step 8.1's
       same-origin comparison, so an unknown leaves BOTH the delivered and the dropped world feasible, and
       everything below coerces it to bytes and compares them. */
    if (concolic_is(tov))
        DFAIL("postMessage's TARGET ORIGIN is UNKNOWN EXTERNAL INPUT. The OVERLOAD is not what is missing — "
              "Web IDL §3.6 Overload resolution algorithm answers it at every arity, by step 4's count where "
              "the entries differ in length and by IDL_USVSTRING_OR_DICT's own fork where they do not — and "
              "all three roads arrive here: the `targetOrigin` member of an options dictionary, the USVString "
              "the count already chose at three arguments, and the USVString world that fork ADDS. What is "
              "missing is HTML §9.3.3 Posting messages: its step 5 parses this string and its step 8.1 "
              "compares the result against the target document's origin, so both the delivered and the "
              "dropped world stay feasible and the strcmp and url_parse below would decide between them from "
              "bytes nobody measured. Fork the post: queue the entry under each arm of that comparison, the "
              "way a branch on unknown external input forks anywhere else. ONE mechanism answers all three "
              "roads, because all three end at the same comparison");
    DCHECK(JS_IsString(tov), "postMessage's target origin is not a string — the declaration converts it as a "
                             "USVString and places the IDL's own default when the page wrote none");
    /* §9.4.4's `= []`: no `transfer` member is a transfer list of nothing. That is the IDL's own default and
       not a hole filled at the reader — see js_structured_clone, which states the same thing about the same
       dictionary member. Everything downstream walks THIS array, which the engine built. */
    if (JS_IsUndefined(transfer)) {
        transfer = JS_NewArray(ctx);
        if (JS_IsException(transfer)) { JS_FreeValue(ctx, tov); return JS_EXCEPTION; }
    }
    DCHECK(JS_IsArray(transfer), "postMessage's transfer list is not the materialized sequence — "
                                 "IDL_SEQUENCE_OBJECT is what §3.2.21 builds, and reading the page's object "
                                 "again here would run its iterator a second time");
    /* A REAL STRING, so this runs none of the page's code — the ToString §3.2.12 owed happened at the
       conversion, on the tramp, where a `toString` could park. */
    to = JS_ToCString(ctx, tov);
    JS_FreeValue(ctx, tov);
    if (!to) { JS_FreeValue(ctx, transfer); return JS_EXCEPTION; }

    /* §9.3.3 steps 4 and 5. "*" is any origin; "/" is the SENDER's own (step 4); anything else is a URL
       whose origin is taken (step 5), and a URL that does not parse is a SyntaxError — which is thrown HERE,
       at the call, because it is the page's mistake and not the delivery's.
       THERE IS NO "THE PAGE NAMED NO ORIGIN" CASE. It used to read `to && …`, which made an absent
       `targetOrigin` mean "*" — the widest possible delivery, arrived at by a C null rather than by anything
       the IDL says. §9.3.3 has no such state: the member's default IS "/", so a page that writes neither
       argument posts to its own origin. */
    if (strcmp(to, "*") != 0) {
        if (!strcmp(to, "/")) {
            /* "/" IS THE SENDER'S OWN ORIGIN, and the queue carries a SERIALIZATION because this entry may
               cross an instance (window_message_send_remote reads this very slot). A serialization can name a
               tuple origin and nothing else, so an OPAQUE sender writing "/" is a request this queue cannot
               express — and it is a real page doing a legal thing (a `data:` document posting to itself), not
               an invariant violation, so what is missing is a mechanism and not a check. */
            if (origin_is_opaque(origin_agent()))
                DFAIL("§9.3.3's `/` target origin was used by a document whose origin is OPAQUE. `/` means THE "
                      "SENDER'S OWN ORIGIN, and §7.1.1 step 1 makes that origin same origin with itself, so the "
                      "delivery must succeed — but the post queue carries the requested origin as a "
                      "SERIALIZATION (it may cross an instance, where a record cannot go) and every opaque "
                      "origin serializes to \"null\", which is same origin with nothing. Build the queue slot "
                      "as a HANDLE for a local delivery and a serialization for a routed one, so §7.1.1 step "
                      "1 decides the local case by identity — see core/url/origin.h");
            want = JS_NewString(ctx, origin_serialized(origin_agent()));
        } else {
            UrlRecord rec;
            char *o;
            url_record_init(&rec);
            if (!url_parse(&rec, to, strlen(to), NULL)) {
                url_record_free(&rec);
                JS_FreeCString(ctx, to);
                JS_FreeValue(ctx, transfer);
                return JS_ThrowDOMException(ctx, "SyntaxError", "the target origin is not a URL");
            }
            o = url_serialize_origin(&rec);
            url_record_free(&rec);
            want = JS_NewString(ctx, o ? o : "null");
            free(o);
        }
    }
    JS_FreeCString(ctx, to);

    /* §9.3.3 step 7: serialize and transfer NOW — the DataCloneError belongs to this call. */
    if (structured_serialize_transfer(ctx, argc > 0 ? argv[0] : JS_UNDEFINED, transfer, &swt) < 0) {
        JS_FreeValue(ctx, transfer);
        JS_FreeValue(ctx, want);
        return JS_EXCEPTION;
    }
    JS_FreeValue(ctx, transfer);

    buf = JS_NewArrayBufferCopy(ctx, swt.data.buf, swt.data.len);
    entry = JS_IsException(buf) ? buf : JS_NewArray(ctx);
    if (JS_IsException(entry)) {
        structured_with_transfer_free(ctx, &swt);
        JS_FreeValue(ctx, want);
        return JS_EXCEPTION;
    }
    JS_DefinePropertyValueUint32(ctx, entry, PQ_DATA, buf, JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, entry, PQ_HOLDERS, JS_DupValue(ctx, swt.holders), JS_PROP_C_W_E);
    /* THE TRIPLES THE BODY REACHED, carried so the delivery can rebuild them: a page posting `location.hash`
       sends a value that STANDS FOR unknown external input, and dropping this array would deliver the example
       alone -- after which the receiver's branch on it would be DECIDED where the sender forked. */
    JS_DefinePropertyValueUint32(ctx, entry, PQ_SYMBOLS, JS_DupValue(ctx, swt.symbols), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, entry, PQ_TARGET_ORIGIN, want, JS_PROP_C_W_E);
    /* §9.3.3 step 8.3's source, read HERE where the caller's realm is the one running. */
    JS_DefinePropertyValueUint32(ctx, entry, PQ_SOURCE, JS_DupValue(ctx, win_proxy(ctx)), JS_PROP_C_W_E);
    /* TWO SECTIONS, AND THE SENTENCE HERE USED TO BE ONE QUOTATION SPLICED OUT OF BOTH — "the serialization
       of the origin of the incumbent settings object" is in neither of them, and it read as HTML §9.1's
       because that is the number it stood beside. WHERE THE VALUE COMES FROM is HTML §9.3.3 Posting messages
       step 8.2, "Let origin be incumbentSettings's origin". WHAT IS STORED is HTML §9.1 The MessageEvent
       interface's `readonly attribute USVString origin`, whose getter steps are "If this's origin is an
       origin, then return the serialization of this's origin". So the serialization happens on the way OUT in
       the standard and on the way IN here, which is sound only because this is one of the places a
       serialization is the ANSWER rather than a lost identity — the event exposes no other view of it. */
    JS_DefinePropertyValueUint32(ctx, entry, PQ_SENDER_ORIGIN, JS_NewString(ctx, origin_serialized(origin_agent())),
                                 JS_PROP_C_W_E);
    /* A POST MADE BY A SCRIPT OF THIS AGENT — written here, where the entry is built, rather than left absent
       for the delivery to read as false: an absent slot and a false one are the same bytes to a `JS_ToBool` and
       different facts to a reader, and the delivery DCHECKs the shape rather than defaulting it. An entry that
       is ROUTED OUT of this instance never reaches a delivery at all (window_message_send_remote serializes
       the message and returns), and the peer's own window_message_deliver_remote sets the slot true where it
       rebuilds the entry from the wire. */
    JS_DefinePropertyValueUint32(ctx, entry, PQ_ROUTED, JS_FALSE, JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, entry, PQ_DATA_SRC, JS_NULL,
                                 JS_PROP_C_W_E);   /* this agent's own post: the app's value */
    structured_with_transfer_free(ctx, &swt);

    /* THE RESOLVED TARGET, not this window. A task in THIS instance can only deliver to a navigable this
       instance holds; a proxy naming another document is ROUTED. */
    if (window_proxy_is_remote(target) && attacker_window_is(target)) {
        window_message_post_attacker(ctx, entry);
        JS_FreeValue(ctx, entry);
        return JS_UNDEFINED;
    }
    if (window_proxy_is_remote(target)) {
        /* A POST TO THIS INSTANCE'S OWN DOCUMENT MUST NEVER TAKE THE ROUTE. Routing one means emitting a notice
           and returning — so if the target is in fact local, the message is handed to a host that has nothing
           to deliver it to and the handler never runs, which is silent. The two facts are named together so a
           disagreement says WHICH document each side thinks this is. */
        DCHECK(window_proxy_doc(target) != world_local_doc(),
               "postMessage routed a message OUT of the instance that holds the target document — the proxy "
               "reports remote while naming this instance's own document, so the world registry and the proxy "
               "disagree about who hosts it and the delivery would be lost on the way out");
        window_message_send_remote(ctx, target, entry);
        JS_FreeValue(ctx, entry);
        return JS_UNDEFINED;
    }
    JS_DefinePropertyValueUint32(ctx, entry, PQ_TARGET_DOCUMENT,
                                 JS_NewUint32(ctx, window_proxy_active_document(target)), JS_PROP_C_W_E);
    /* §9.3.3 step 8: a TASK on the posted message task source. Not a microtask — a page that posts and then
       awaits observes its own continuation first, which is the ordering the event loop's two halves exist for. */
    {
        JSValueConst args[2];

        args[0] = target;
        args[1] = entry;
        JS_EnqueueCallTask(ctx, g_deliver_fn, 2, args, TASK_SOURCE_POSTED_MESSAGE);   /* §9.3.3 step 8 */
        JS_FreeValue(ctx, entry);
    }
    return JS_UNDEFINED;
}

static int g_id_post = -1;

/* §9.3.3's `postMessage` ON THIS REALM'S WindowProxy PROTOTYPE. It is declared into core/realm.h's list AFTER
   window_proxy's own entry, which is what makes the object it goes onto already exist. */
void window_message_install_proto(JSContext *ctx)
{
    JSValue proto = window_proxy_proto(ctx);

    DCHECK(g_id_post >= 0, "postMessage was installed before window_message_init declared it");
    /* THE OPTIONAL INDEX IS THE DECLARATION'S, and it is stated there (window_message_init) and nowhere else.
       A second `idl_optional_from(1)` used to sit on this line, in the per-REALM install — and that setter
       names the member the LAST DECLARATION made, which by install time is whichever component happened to
       declare last. So it did not restate this member's rule twice; it wrote it onto a stranger, once per
       realm. The declaration is the only place that knows which member is being described. */
    idl_install_method(ctx, proto, "postMessage", g_id_post);
    JS_FreeValue(ctx, proto);
}

/* §9.3.3's `postMessage`, DECLARED ONCE PER AGENT — a member has one pool entry, and every realm's prototype
   carries that same one. */
void window_message_init(JSContext *ctx)
{
    /* §9.3.3's TWO OVERLOADS, AS ONE DECLARATION — the longest type list the effective overload set has, with
       the position the two split at carrying that split as its type:

           undefined postMessage(any message, USVString targetOrigin, optional sequence<object> transfer = []);
           undefined postMessage(any message, optional WindowPostMessageOptions options = {});

       §3.6 steps 3-4 remove the options entry the moment a third argument is passed, which is why position 1
       can be one row (IDL_USVSTRING_OR_DICT states exactly that) rather than a shape test in the body. */
    static const IdlArgType POST_ARGS[3] = { IDL_ANY, IDL_USVSTRING_OR_DICT, IDL_SEQUENCE_OBJECT };
    /* `dictionary WindowPostMessageOptions : StructuredSerializeOptions { USVString targetOrigin = "/"; };`
       §3.2.17 reads the INHERITED members first, so `transfer` (StructuredSerializeOptions, level 0) precedes
       `targetOrigin` (level 1) — an order no single sorted list produces, which is what `level` is for. */
    static const IdlDictMember POST_OPTS[] = {
        { "transfer",     IDL_SEQUENCE_OBJECT, false, NULL, 0 },
        { "targetOrigin", IDL_USVSTRING,       false, NULL, 1, NULL,
          IDL_DEFAULT_STRING, POST_TARGET_ORIGIN_DEFAULT },
    };

    /* THE DELIVERY TASK'S CALLEE IS THE AGENT'S — one function object for the whole runtime. It was minted in
       the per-DOCUMENT install, so a second same-origin realm overwrote it and the first realm's copy became
       unreachable with nothing to free it: JS_FreeRuntime's gc_obj_list walk counted it, which is the leak
       gate doing exactly its job. */
    /* THE DECLARATION LATCH, AND THIS COMPONENT WAS THE ONE WITHOUT ONE. Every other row on core/platform.c's
       release column asserts its own `_init` did not run twice; this one asserted nothing, so a second
       declaration would have overwritten the callee below with nothing left holding the first — the exact leak
       the paragraph under this one records, arriving by the other door. */
    DCHECK(g_id_post < 0, "window_message_init ran twice — §9.3.3's declaration is made once per AGENT");
    /* This component's attacker sources are declared per routed delivery (window_message_delivery_sources). */
    g_deliver_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &js_window_deliver_def);
    DCHECK(g_deliver_stepid >= 0, "§9.3.3's delivery machine could not be declared against this runtime");
    g_deliver_fn = JS_NewCFunction2(ctx, NULL, "", 2, JS_CFUNC_step, g_deliver_stepid);
    CHECK(JS_IsFunction(ctx, g_deliver_fn), "the window delivery task's callee could not be allocated");
    g_id_post = idl_method_id_dict(ctx, POST_ARGS, 3, POST_OPTS,
                                   (int)(sizeof POST_OPTS / sizeof POST_OPTS[0]), js_window_post, 0);
    idl_optional_from(1);
    /* AND THE SAME NUMBER FOR THE ENTRY STEP 4 LEAVES AT ARITY 3, which is a DIFFERENT list of optionality
       values and had been reading this one. `optional sequence<object> transfer = []` makes position 2
       optional in the legacy entry too — so the two agree here, which is exactly why nothing had noticed that
       only one of them was ever consulted (see idl_overload_split_optional_from). Stating it is what makes
       the agreement a fact this member declares rather than a coincidence the machine relies on. */
    idl_overload_split_optional_from(2);
    agent_state_id(WM_COMPONENT, &g_id_post, "§9.3.3's postMessage declaration, and the declaration latch");
    agent_state_value(WM_COMPONENT, &g_deliver_fn, "§9.3.3's delivery-task callee, one per agent");
    agent_state_id(WM_COMPONENT, &g_deliver_stepid, "§9.3.3's delivery task machine");
    realm_declare_intrinsic(window_message_install_proto);
}

void window_message_install(JSContext *ctx, JSValueConst global, const char *origin)
{

    /* THE ORIGIN IS THE AGENT'S — one record, in core/url/origin.c, and this file keeps no copy of it: an
       agent is origin-keyed, so a second document installing here is ordinary and a second ORIGIN would be two
       principals behind one instance, which SECURITY.md forbids. The host's per-document statement is CHECKED
       against the agent's rather than stored beside it. */
    DCHECK(origin != NULL && !strcmp(origin_serialized(origin_agent()), origin),
           "a second document was installed into this agent with a DIFFERENT origin — an agent is origin-keyed, "
           "so a cross-origin document is a second INSTANCE and never a second realm in this one");
    /* ONE DECLARATION, TWO PLACES IT IS REACHED — the global (`window.postMessage`) and every WindowProxy
       (`otherWindow.postMessage`). Declaring it twice would give the two spellings two members that can drift,
       and `window.postMessage === self.postMessage` would stop holding. The WindowProxy prototype is the
       AGENT's, so it takes the member once; the global is per realm. */
    idl_install_method(ctx, global, "postMessage", g_id_post);
}


/* §9.3.3's delivery callee is ONE function object for the whole agent, so it is released against the RUNTIME —
   which is also what puts it on core/platform.h's release column instead of in each host's own teardown. */
void window_message_free(JSRuntime *rt)
{
    /* THE SOURCE CLAIMS, GIVEN BACK, two per routed delivery. They are rows in solver/concolic.c's registry
       whose storage is that component's array and whose claim is this one's, so this release removes exactly
       this component's rows and concolic_free asserts, at the solver's own release, that nothing is left. */
    concolic_undeclare_sources(WM_COMPONENT);
    JS_FreeValueRT(rt, g_deliver_fn);
    g_deliver_fn = JS_UNDEFINED;
    g_deliver_stepid = -1;
    g_id_post = -1;   /* the latch the init above consults — see core/agent_state.h */
}
