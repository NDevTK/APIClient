/* USER ACTIVATION — HTML §6.4. See user_activation.h for why this is state and not a constant. */
#include <math.h>
#include <stdio.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "core/dom/document.h"
#include "core/frame/window_proxy.h"
#include "core/dom/node.h"   /* node_of, for a frame's container */
#include "core/events/listener_act.h"   /* an act's target locator */
#include "core/html/close_watcher.h"
#include "core/html/html_iframe.h"
#include "core/html/user_activation.h"
#include "core/timing/hr_time.h"
#include "core/timing/event_loop.h"   /* the unsafe moment a deferred Window's notification is stored at */
#include "solver/act_record.h"
#include "solver/act_replay.h"
#include "solver/compose.h"
#include "solver/concolic.h"
#include "solver/decide.h"
#include "solver/engine.h"   /* the routed record a remote ancestor's notification crosses as */
#include "solver/flow.h"
#include "solver/reclaim.h"
#include "solver/world.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* HTML §6.4.1 Data model's three per-Window values: a last activation timestamp ("either a DOMHighResTimeStamp,
   positive infinity (indicating that W has never been activated), or negative infinity (indicating that the
   activation has been consumed). Initially positive infinity."), a has history-action activation boolean and a
   has sticky activation boolean, both initially false. Only transient activation compares the timestamp against
   the clock; sticky and history-action activation are the booleans.
   Where the timestamp is the unknown the record was born holding, each boolean holds that unknown too: its
   initial value is whether the user interacted, which is the sticky question over the unknown (ua_flag_run).
   The record keeps an invariant the walks below rely on: the timestamp is positive infinity exactly where has
   sticky activation is false, because the notification writes both and the consumption leaves positive infinity
   alone. */
#define UA_LAST    "lastActivation"
#define UA_HISTORY "hasHistoryActionActivation"
#define UA_STICKY  "hasStickyActivation"
/* The unknown the record was born holding, kept after a notification overwrites UA_LAST, so the answer a flow
   settled about it can still be read (user_activation_unsettled). Written once, at the Window's document install. */
#define UA_SOURCE  "activationSource"

/* §6.4.1's TRANSIENT ACTIVATION DURATION — "a constant number indicating how long a user activation is
   available for certain user activation-gated APIs", which the standard leaves to the user agent and bounds
   only by intent: "expected to be at most a few seconds, so that the user can possibly perceive the link
   between an interaction with the page and the page calling the activation-gated API". This user agent's is
   five seconds. That is also what Chrome ships, which is confirmation and not the source — the source is the
   sentence above, and five seconds is the largest value that still reads as "a few". */
#define UA_TRANSIENT_ACTIVATION_DURATION_MS 5000.0

/* THE UNKNOWN, AND THE TWO PREDICATES OVER IT — see the header for why the initial timestamp is a source and
   not a constant. The shape is what an @H record would display it as; the source identity is what the flow's
   path constraint is keyed by, and it is the Window's: §6.4.1 gives each Window its own last activation
   timestamp, and §6.4.2's notification activates a subset of the page's Windows (an ancestor chain and a
   same-origin subtree), so a click in one frame leaves its sibling unactivated. UA_SRC followed by `@` and the
   Window's document name (one realm per document in this engine) is that identity.
   The OPERATION strings are the other half of the key (decide.c keys an outcome fork by source-then-operation),
   so the two questions stay independent facts about one Window's source. */
#define UA_SHAPE       "{user has interacted}"
#define UA_SRC         "window.userActivation"
#define UA_OP_STICKY    "HTML §6.4.1 sticky activation"
#define UA_OP_TRANSIENT "HTML §6.4.1 transient activation"
/* A deferred Window that a consumption reached while nothing had been written for it: its realm adopts negative
   infinity as the last activation timestamp and keeps its own unknown as has sticky activation. */
#define UA_DEFERRED_CONSUMED_UNKNOWN 4

/* THE TWO QUESTIONS user_activation_transient_run ASKS IN SEQUENCE, as the caller's phase byte spells them.
   Zero is "ask the first", which is what a zeroed byte already reads as and what every answered question
   leaves behind. */
enum { UA_PH_STICKY = 0, UA_PH_RECENT };

/* The byte a deferred navigable carries beside its stored timestamp (window_proxy_deferred_activation): whether
   §6.4.2's notification ran for its Window, and whether a history-action consumption ran after the last one. */
enum { UA_DEFERRED_NOTIFIED = 1, UA_DEFERRED_HISTORY_SPENT = 2 };

static JSClassID g_slot = JS_INVALID_CLASS_ID;

/* THIS REALM'S §6.4.1 RECORD. Owned — the caller frees. */
static JSValue ua_record(JSContext *ctx)
{
    JSValue rec = realm_value_get(ctx, g_slot);

    DCHECK(JS_IsObject(rec), "a realm answered for its Window's §6.4.1 user activation state with no record");
    return rec;
}

/* The last activation timestamp or the activation source, OWNED. Either a real number — a DOMHighResTimeStamp
   this engine's own §6.4.2 notification wrote, or one of the two infinities — or a concolic: the source the
   record was born holding ("the user may or may not have interacted and this engine has no way to see which"),
   or a moment of an unknown clock a notification stored. */
static JSValue ua_ts(JSContext *ctx, const char *field)
{
    JSValue rec = ua_record(ctx), v = JS_GetPropertyStr(ctx, rec, field);

    JS_FreeValue(ctx, rec);
    DCHECK(JS_IsNumber(v) || concolic_is(v),
           "a §6.4.1 activation timestamp is neither a number nor a concolic — the record holds a "
           "DOMHighResTimeStamp, the two infinities or the source the initial value is, and nothing else ever "
           "writes it");
    return v;
}

/* Whether `v` is this realm's activation source itself, by identity. */
static bool ua_is_source(JSContext *ctx, JSValueConst v)
{
    JSValue src = ua_ts(ctx, UA_SOURCE);
    bool same = concolic_is(src) && JS_VALUE_GET_TAG(v) == JS_VALUE_GET_TAG(src) &&
                JS_VALUE_GET_PTR(v) == JS_VALUE_GET_PTR(src);

    JS_FreeValue(ctx, src);
    return same;
}

/* A TIMESTAMP THIS ENGINE KNOWS THE VALUE OF. Every caller has already established that the value is not the
   unknown — by testing concolic_is, or by having written it itself — so a non-number here is a caller that
   skipped that test and would otherwise coerce a source object to NaN and compare against it. */
static double ua_number(JSContext *ctx, JSValueConst v)
{
    double d = 0;

    DCHECK(!concolic_is(v), "a §6.4.1 activation timestamp that is UNKNOWN was read as a number — the "
                            "comparison would be against NaN, which answers every one of §6.4.1's three "
                            "questions false without asking the solver any of them");
    JS_ToFloat64(ctx, &d, v);
    return d;
}

/* WRITTEN INTO THE REALM WHOSE WINDOW IT IS, which is why every writer below takes a realm rather than acting
   on the asking one: §6.4.2's notification and consumptions each set the values of a SET of Windows, and
   every one of them is a different realm in this agent. The write is an ordinary property write, so the heap
   COW captures it into the running flow's delta — one arm consuming an activation leaves its sibling's.
   `v` is CONSUMED. */
static void ua_set(JSContext *rctx, const char *field, JSValue v)
{
    JSValue rec = ua_record(rctx);

    JS_SetPropertyStr(rctx, rec, field, v);
    JS_FreeValue(rctx, rec);
}

/* §6.4.1's INITIAL LAST ACTIVATION TIMESTAMP — positive infinity, "indicating that W has never been
   activated", carried as the EXAMPLE of the source it actually is. concolic_source_wrap is the seam: a host
   with no source overlay (a conformance run) gets the bare positive infinity back and every question below is
   plain arithmetic, so test262 sees the standard's own answers and forks nothing.
   An arm that answers sticky activation true over this unknown assumes §6.4.2's activation notification steps
   ran for this Window at a moment before the question; the close watcher manager is notified at the question
   (ua_ask), where a recipe's replay performs that notification.
   Named residual: not covered is the rest of that notification's set, the Window's ancestors and same-origin
   descendants, which a real activation of this Window activates too. The next diff writes this Window's source
   into each of their records still holding its own unknown, on the activated arm. Its absence shows as a world
   in which a frame reads navigator.userActivation.hasBeenActive true while its parent reads false. */
static JSValue ua_never_activated(JSContext *ctx, uint32_t doc)
{
    char *src = composef("%s@%s", UA_SRC, world_doc_name(doc));
    JSValue v;

    CHECK(src != NULL, "user activation: OOM composing a Window's activation source identity");
    /* A timestamp or an infinity: a Number. */
    v = concolic_source_wrap(ctx, UA_SHAPE, src, CONCOLIC_TYF_NUMBER, JS_NewFloat64(ctx, INFINITY));
    free(src);
    return v;
}

/* ONE QUESTION OVER THE UNKNOWN, through the seam a step machine forks at. The operand is BORROWED for the
   length of the request and the REALM'S RECORD is what owns it — the driver reads h->fork_over on the line
   after this machine returns, with nothing running in between, and the record the value came from holds its own
   reference for the life of the realm. So the local reference is released here on both paths.
   Outcome 0 is the example's answer (no activation), the ordinary completion. */
/* What the tool's activation of `ctx`'s Window, the newest act of `f`'s path, makes hold, stated on the act so the
   recipe states no forced arm for it. A replay performs HTML §6.4.2 Processing model's activation notification steps
   for the Window at the first read of its activation state (ua_flag_run), so §6.4.1's sticky question over the
   Window's activation source answers activated (completion 1), and a transient question over that source answers
   within the transient activation duration (completion 1): every activation moment that answer admits lies between
   the duration before the question and the first read, a range holding the first read's own moment.
   Named residual. Not covered: a transient question over the source that answered not within the duration, which
   the recipe states as a forced arm the replay never asks, since its notification wrote a concrete timestamp. Next
   diff builds: the activation's due point placed the duration before that question. Its absence shows as a re-fire
   diverging on a forced arm never asked, on a path that read transient activation false and sticky activation true
   of one Window. */
static void ua_act_entails(JSContext *ctx, Flow *f)
{
    JSValue src = ua_ts(ctx, UA_SOURCE);

    DCHECK(concolic_is(src), "the tool's activation was stated of a Window whose activation source is no unknown — "
                             "a host with no source overlay asks no question that takes the activated arm");
    for (int c = 0; c < 2; c++) {
        char *sticky = solver_outcome_key(src, UA_OP_STICKY, c), *recent = solver_outcome_key(src, UA_OP_TRANSIENT, c);

        CHECK(sticky != NULL && recent != NULL, "user activation: OOM spelling what an activation entails, or an "
                                                "activation source with no identity");
        flow_recipe_act_entail(f, sticky, c == 1);
        flow_recipe_act_entail(f, recent, c == 1);
        free(sticky);
        free(recent);
    }
    JS_FreeValue(ctx, src);
}

/* The act a person performs for the activated arm of `ctx`'s Window's sticky question, or that a replay performs
   where its recipe states it (ua_flag_run): an activation triggering input event in its document (§6.4.2), stated
   with the Window's frame path, each step its container's locator in its parent's document, outermost first, and
   what it entails (ua_act_entails). A modelled act is the tool's, so pushing it onto the running flow makes its
   requests driven (flow_path_driven), as a modelled scroll's or close request's are. Pushed once per Window on a
   path: an ask the flow's path already settled states nothing new, and answers false.
   Named residual. Not covered: a Window whose ancestors a peer instance holds, whose path is stated from this
   agent's outermost document. Next diff builds: the remaining path from the zone's frame-tree record. Its absence
   shows as an activation act naming a frame path that does not start at the top-level document. */
static bool ua_push_act(JSContext *ctx)
{
    Flow *f = flow_running();
    JSValue cur = JS_DupValue(ctx, document_window_proxy(ctx)), parent;
    char *frames = reclaim_strdup(""), *act;
    int at;

    CHECK(f != NULL && frames != NULL, "user activation: an activated arm was taken outside a flow, or OOM");
    while (window_proxy_is(parent = window_proxy_parent_navigable(ctx, cur)) && !window_proxy_is_remote(parent)) {
        JSValue container = window_proxy_container(ctx, cur);
        char *loc = listener_act_target_locator(window_proxy_realm(ctx, parent), node_of(container));
        char *next = composef("\"%s\"%s%s", loc ? loc : "", *frames ? "," : "", frames);

        CHECK(next != NULL, "user activation: OOM spelling an activation act's frame path");
        free(loc);
        free(frames);
        frames = next;
        JS_FreeValue(ctx, container);
        JS_FreeValue(ctx, cur);
        cur = parent;
    }
    JS_FreeValue(ctx, parent);
    JS_FreeValue(ctx, cur);
    act = composef("{\"kind\":\"activation\",\"target\":\"document\",\"frames\":[%s]}", frames);
    free(frames);
    CHECK(act != NULL, "user activation: OOM spelling an activation act");
    for (int i = 0; i < f->user_acts_n; i++)
        if (!strcmp(f->user_acts[i], act)) {
            free(act);
            return false;
        }
    at = !f->orphan ? 0 : f->orphan_want ? f->orphan_claim_at : f->orphan_chain_n;
    flow_user_act_push(f, act, at);
    act_record(f, ctx, "tool", "activation", NULL, "document", "{}");
    ua_act_entails(ctx, f);
    return true;
}

static int ua_ask(JSContext *ctx, JSStepHdr *h, JSValue last, const char *op, bool *out)
{
    int arm = 0, rc;

    DCHECK(concolic_is(last), "§6.4.1's fork seam was asked about a timestamp this engine knows the value of — "
                              "a known state has one feasible answer and forking it would park a sibling flow "
                              "exploring a world that cannot happen");
    rc = step_fork_run(ctx, h, last, op, 2, JS_OUTCOME_REAL_UNSTATED, &arm);
    JS_FreeValue(ctx, last);
    if (rc) return rc;
    *out = (arm == 1);
    /* §6.4.2 step 5.4 for this Window, at the question: the moment the activated arm places the notification, as a
       recipe's replay performs it (ua_flag_run), so both notify the close watcher manager after the same
       establishes. */
    if (arm == 1 && !strcmp(op, UA_OP_STICKY) && ua_push_act(ctx)) close_watcher_notify_user_activation(ctx);
    return 0;
}

/* §6.4.1's "current high resolution time given W" — HR-TIME §4's operation, over the event loop's one virtual
   clock (core/timing/hr_time.h). It used to read that clock directly, which answered a DIFFERENT question:
   §6.4.1 measures from W's own environment's TIME ORIGIN, and the raw clock is the unsafe shared current time,
   so the two agree only while every environment's origin is zero. `ctx` IS the W the standard names — the
   three questions below are asked of a Window and answered against a timestamp stored in that same Window's
   record, so both ends of every comparison are measured from one origin. */
/* AND IT IS A MOMENT AND NOT A `double`, for the same reason `last` is a value: the event loop's clock is a
   moment, and once a timer set with an unknown `timeout` has fired the clock — and every duration measured
   from it — is unknown external input (core/timing/event_loop.h). Which makes the three questions below
   questions over TWO possibly-unknown operands rather than one, and each arm of each of them is a real
   program: a page that believes it has a transient activation and one that does not. OWNED. */
static JSValue ua_now(JSContext *ctx)
{
    return hr_time_current(ctx);
}

/* One of §6.4.1's two booleans of this realm's Window: the value where this engine wrote it, and otherwise the
   sticky question over the activation source the field holds, which is the one fact both booleans start as.
   A recipe's activation of this Window that is due here (act_replay_activation_due) is performed first, as §6.4.2
   Processing model's activation notification steps: the first read of the Window's activation state is where the
   path it was recorded on took it, and the steps write both booleans, so the read asks nothing. */
static int ua_flag_run(JSContext *ctx, JSStepHdr *h, const char *field, bool *out)
{
    JSValue rec = ua_record(ctx), v = JS_GetPropertyStr(ctx, rec, field);
    Flow *f = flow_running();

    JS_FreeValue(ctx, rec);
    if (!JS_IsBool(v) && f != NULL && act_replay_activation_due(ctx, f)) {
        JS_FreeValue(ctx, v);
        if (!ua_push_act(ctx))
            DFAIL("a recipe's activation was due at a read of a Window whose path already states it — the act is "
                  "pushed once per Window, and a performed act moves the path's next act past it");
        user_activation_notify(ctx);
        rec = ua_record(ctx);
        v = JS_GetPropertyStr(ctx, rec, field);
        JS_FreeValue(ctx, rec);
        DCHECK(JS_IsBool(v) && JS_VALUE_GET_BOOL(v),
               "§6.4.2's activation notification left its own Window's §6.4.1 boolean other than true — its step 5 "
               "sets has history-action activation and has sticky activation to true");
    }
    if (JS_IsBool(v)) {
        *out = JS_VALUE_GET_BOOL(v);
        return 0;
    }
    DCHECK(ua_is_source(ctx, v), "a §6.4.1 activation boolean holds neither a boolean nor its realm's activation "
                                 "source — the install writes one of the two and only the notification and the "
                                 "consumptions write it after");
    return ua_ask(ctx, h, v, UA_OP_STICKY, out);
}

int user_activation_sticky_run(JSContext *ctx, JSStepHdr *h, uint8_t *phase, bool *out)
{
    /* "When W's has sticky activation is true, then W is said to have sticky activation." */
    DCHECK(*phase == UA_PH_STICKY,
           "§6.4.1's sticky-activation question was asked on a phase byte the transient chain left mid-question "
           "— the two questions would then answer each other, since the second is only ever asked inside the "
           "first's true arm");
    return ua_flag_run(ctx, h, UA_STICKY, out);
}

int user_activation_transient_run(JSContext *ctx, JSStepHdr *h, uint8_t *phase, bool *out)
{
    /* "When the current high resolution time given W is greater than or equal to the last activation timestamp
       in W, and less than the last activation timestamp in W plus the transient activation duration" — a
       conjunction, asked left to right so no flow holds "recently but never". The first conjunct is has sticky
       activation: a timestamp is a moment the clock has already passed, or an infinity, and it is positive
       infinity exactly where the boolean is false (the record's invariant). */
    JSValue last;
    int rc;

    if (*phase == UA_PH_STICKY) {
        bool sticky = false;

        rc = ua_flag_run(ctx, h, UA_STICKY, &sticky);
        if (rc) return rc;
        if (!sticky) {                      /* the first conjunct is false, so the second is never asked */
            *out = false;
            return 0;
        }
        *phase = UA_PH_RECENT;
    }
    DCHECK(*phase == UA_PH_RECENT, "§6.4.1's transient-activation question resumed in a phase it never parks in");
    last = ua_ts(ctx, UA_LAST);
    if (concolic_is(last)) {
        rc = ua_ask(ctx, h, last, UA_OP_TRANSIENT, out);
    } else {
        double l = ua_number(ctx, last);
        JSValue nowv;

        JS_FreeValue(ctx, last);
        DCHECK(l != INFINITY, "§6.4.1's transient question reached a never-activated timestamp in a Window whose "
                              "has sticky activation is true — the notification writes both, and the consumption "
                              "leaves positive infinity alone");
        if (l == -INFINITY) {               /* consumed: the infinite past plus the duration is still before now */
            *out = false;
            *phase = UA_PH_STICKY;
            return 0;
        }
        nowv = ua_now(ctx);
        if (concolic_is(nowv)) {
            rc = ua_ask(ctx, h, nowv, UA_OP_TRANSIENT, out);
        } else {
            double now = ua_number(ctx, nowv);

            JS_FreeValue(ctx, nowv);
            *out = now >= l && now < l + UA_TRANSIENT_ACTIVATION_DURATION_MS;
            rc = 0;
        }
    }
    if (rc) return rc;
    *phase = UA_PH_STICKY;                  /* the chain is finished; the byte is ready for the next question */
    return 0;
}

int user_activation_history_action_run(JSContext *ctx, JSStepHdr *h, uint8_t *phase, bool *out)
{
    /* "When W's has history-action activation is true, then W is said to have history-action activation." */
    DCHECK(*phase == UA_PH_STICKY, "§6.4.1's history-action question was asked on a phase byte left mid-question");
    return ua_flag_run(ctx, h, UA_HISTORY, out);
}

bool user_activation_unsettled(JSContext *wctx)
{
    JSValue rec = ua_record(wctx), history = JS_GetPropertyStr(wctx, rec, UA_HISTORY);
    bool unsettled;

    JS_FreeValue(wctx, rec);
    if (JS_IsBool(history)) return false;
    DCHECK(ua_is_source(wctx, history), "a §6.4.1 history-action boolean holds neither a boolean nor its realm's "
                                        "activation source — the install writes one of the two");
    /* Completion 1 of ua_ask's sticky question is "activated"; either completion settled is an answer. */
    unsettled = solver_outcome_settled(history, UA_OP_STICKY, 2) < 0;
    JS_FreeValue(wctx, history);
    return unsettled;
}

/* ---- §6.4.2's PROCESSING MODEL ------------------------------------------------------------------------------
 *
 * THE TWO WALKS ARE DIFFERENT SETS ON PURPOSE, and the standard says so in a note: "an activation consumption
 * changes (to false) the transient activation states for all browsing contexts in the page, but an activation
 * notification changes (to true) the states for a subset of those browsing contexts. The exhaustive nature of
 * consumption here is deliberate: it prevents malicious sites from making multiple calls to an activation
 * consuming API from a single user activation (possibly by exploiting a deep hierarchy of iframes)." So the
 * notification walks ancestors plus SAME-ORIGIN descendants, and both consumptions walk the whole page from
 * the top-level traversable down, cross-origin frames included. Sharing one walk between them would have been
 * the security hole the note names. */

/* HTML §6.4.2 Processing model's activation notification step 5, for one window: four sub-steps. 5.1 sets the
   last activation timestamp; 5.2 and 5.3 set the has history-action activation and has sticky activation
   booleans; 5.4 notifies §6.10.2's close watcher manager, which §6.10.2 gives to the Window, so §6.12's popovers
   and §4.11.4's dialogs establish into it without the CloseWatcher interface. */
static void ua_activate(JSContext *rctx)
{
    /* Step 5.1 — and this is the write that turns the unknown into a fact. Once a trusted input event has
       reached this Window, this engine has OBSERVED the activation and its timestamp is an ordinary number, so
       every one of §6.4.1's three questions is arithmetic from here and nothing forks over it again.
       THE MOMENT IS THIS WINDOW'S OWN, and that is why it is read here rather than passed in. §6.4.2
       Processing model's step 5.1 sets "window's last activation timestamp to THE CURRENT HIGH RESOLUTION
       TIME", which HR-TIME §4 defines only
       given a global object — and §6.4.1 then reads it back through `ua_now` given that same Window. Each
       Window in this walk has its own environment and therefore its own TIME ORIGIN, so one number computed in
       the initiating document and written into every frame of the page would be a duration measured from one
       origin and compared against another: an ancestor created before this document would report an activation
       in its own future, and §6.4.1's transient-activation window would be shifted by the difference.
       "AN ORDINARY NUMBER" IS NOW CONDITIONAL, AND THE FIRST PARAGRAPH SAID IT WAS NOT. The moment this
       stores is the current high resolution time, which is a MOMENT — unknown external input once a timer set
       with an unknown `timeout` has moved the event loop's clock there (core/timing/event_loop.h). So the
       observation is still real (a trusted input event DID reach this Window) while WHEN it happened may not
       be, and §6.4.1's three questions go on forking over the stored value exactly as they fork over the
       clock. Storing the value is what keeps those two facts apart; flattening it here would report an
       activation at a moment nothing computed. */
    ua_set(rctx, UA_LAST, ua_now(rctx));
    ua_set(rctx, UA_HISTORY, JS_TRUE);   /* step 5.2 */
    ua_set(rctx, UA_STICKY, JS_TRUE);    /* step 5.3 */
    /* Step 5.4 — "Notify the close watcher manager about user activation given window." It is THIS window's
       manager, which is why it takes the same realm step 5.1 wrote: §6.4.2's step 5 walks a SET of Windows and
       every one of them is a different realm in this agent, so a manager notified out of the asking realm
       would raise one Window's allowance for another Window's interaction. */
    close_watcher_notify_user_activation(rctx);
}

/* §6.4.2 step 5 for the active window of `proxy`, a navigable of this agent: its realm's record where the realm is
   built, and otherwise the navigable's deferred values (window_proxy_deferred_activation), stored as the unsafe
   moment so the realm adopts the timestamp measured from its own time origin when it is built (user_activation_
   adopt). A realm is never built from this walk: materializing every navigable a frontier created in order to
   look at it is the heap exhaustion the deferral exists to avoid. Answers the realm, or NULL for a deferred
   navigable, which shows its initial about:blank and has no child navigables (window_proxy_materialized). */
static JSContext *ua_activate_navigable(JSContext *ctx, JSValueConst proxy)
{
    JSContext *rctx;

    DCHECK(!window_proxy_is_remote(proxy),
           "§6.4.2's step 5 was performed here for a navigable whose active window is a peer instance's — the "
           "ancestor walk posts that window's notification (ua_post_ancestor) and the descendant walk filters a "
           "peer's navigable out as cross-origin");
    if (!window_proxy_materialized(proxy)) {
        JSValueConst last;
        uint8_t flags;

        window_proxy_deferred_activation(proxy, &last, &flags);
        window_proxy_set_deferred_activation(ctx, proxy, event_loop_now(ctx),
                                             (uint8_t)((flags | UA_DEFERRED_NOTIFIED) &
                                                       ~(UA_DEFERRED_HISTORY_SPENT | UA_DEFERRED_CONSUMED_UNKNOWN)));
        return NULL;
    }
    rctx = window_proxy_realm(ctx, proxy);
    ua_activate(rctx);
    return rctx;
}

/* §6.4.2 step 3 across an instance boundary. `parent` is a peer instance's navigable, the parent of this agent's
   navigable `below`, so its active window and every ancestor above it are the peer's to activate. The notification
   crosses as the routed record `useractivation.notify <parent's document> <world> <marks> <below's document>
   <activated>` and the posting flow's clock, where `activated` names the Document the input event is dispatched in.
   The zone routes it only after checking its own frame-tree record (host/src/session.rs's route_activation), and
   the instance holding the parent performs step 5 there and walks on (user_activation_route), as Chromium's browser
   process propagates a frame's activation to the frame tree's other renderer processes. */
static void ua_post_ancestor(JSContext *ctx, JSValueConst parent, JSValueConst below, const char *activated)
{
    Flow *f = flow_running();
    const char *below_doc = world_doc_name(window_proxy_doc(below));
    char clock[ENGINE_CLOCK_TOKEN_CAP], *head, *notice;
    size_t cap;

    CHECK(f != NULL, "§6.4.2's activation notification crossed an instance outside a flow — there would be no "
                     "world to carry and no point on a path to place its arrival by");
    head = engine_record_head(USER_ACTIVATION_ROUTED_OP, world_doc_name(window_proxy_doc(parent)), f);
    engine_notice_clock(clock);
    cap = strlen(head) + strlen(below_doc) + strlen(activated) + sizeof clock + 4;
    notice = lexbor_malloc(cap);
    CHECK(notice != NULL, "user activation: OOM building the cross-instance notification — a dropped one leaves "
                          "the embedding page reporting no interaction after the person's click in its frame");
    snprintf(notice, cap, "%s\t%s\t%s\t%s", head, below_doc, activated, clock);
    engine_host_notify(ctx, notice);
    free(notice);
    free(head);
}

/* STEP 3 — "Extend windows with the active window of each of document's ancestor navigables". NO ORIGIN FILTER:
   a cross-origin ancestor is activated too, which is what makes a click inside an advertisement's frame count
   as an interaction with the page that embeds it. The walk is this agent's while the ancestors are; the first
   ancestor a peer holds takes the rest of it. `activated` names the Document the event is dispatched in. */
static void ua_notify_ancestors(JSContext *ctx, JSValueConst self, const char *activated)
{
    JSValue below = JS_DupValue(ctx, self), p = window_proxy_parent_navigable(ctx, self);

    while (window_proxy_is(p)) {
        JSValue next;

        if (window_proxy_is_remote(p)) {
            ua_post_ancestor(ctx, p, below, activated);
            break;
        }
        (void)ua_activate_navigable(ctx, p);
        next = window_proxy_parent_navigable(ctx, p);
        JS_FreeValue(ctx, below);
        below = p;
        p = next;
    }
    JS_FreeValue(ctx, below);
    JS_FreeValue(ctx, p);   /* JS_UNDEFINED at the top of the tree — window_proxy.h's engine-walk spelling */
}

/* STEP 4 — "Extend windows with the active window of each of document's descendant navigables, filtered to
   include only those navigables whose active document's origin is same origin with document's origin".
   The filter does not prune the subtree, and that is why a cross-origin descendant is a cross-instance gap the
   walk asserts rather than a case to skip past: a same-origin grandchild under a cross-origin child is
   a descendant navigable whose active document is same origin, so it is in this set, and skipping the child
   would silently drop everything under it. Within one instance the filter is therefore always true — an
   instance is an origin-keyed agent cluster — which is asserted rather than assumed, because a filter that
   cannot fail and a filter that is not evaluated look identical afterwards.
   THE STACK IS A JS ARRAY, the shape navigable.c's tree walk already uses: no C recursion, so a document nested
   as deeply as a page cares to nest it costs heap and not stack. */
static void ua_notify_descendants(JSContext *ctx, JSContext *from)
{
    JSValue stack = JS_NewArray(ctx);
    uint32_t ntop = 0;
    int i, n;

    CHECK(!JS_IsException(stack),
          "OOM walking §6.4.2 step 4's descendant navigables — a walk that loses half the subtree leaves "
          "documents in the page reporting no interaction while their siblings report one");
    n = iframe_child_navigable_count(from);
    for (i = n - 1; i >= 0; i--)
        JS_DefinePropertyValueUint32(ctx, stack, ntop++, iframe_child_navigable(from, i), JS_PROP_C_W_E);
    while (ntop > 0) {
        JSValue kid = JS_GetPropertyUint32(ctx, stack, --ntop);
        JSContext *kctx;
        bool same;

        JS_DefinePropertyValueUint32(ctx, stack, ntop, JS_UNDEFINED, JS_PROP_C_W_E);
        /* A DESTROYED NAVIGABLE IS NOT A DESCENDANT NAVIGABLE — §7.5.10 step 6 made its browsing context null,
           so it has no active document for the walk to reach and no active window to activate. */
        if (window_proxy_destroyed(kid)) {
            JS_FreeValue(ctx, kid);
            continue;
        }
        /* A peer instance's navigable is cross-origin with this document (a child is held in this agent exactly
           when it is same origin with it, navigable.c's child_in_this_agent), so the filter leaves it out.
           Named residual. Not covered: this agent's own same-origin documents nested under a cross-origin child,
           which the walk reaches only through that child. Next diff builds: their notification, posted through
           the zone, whose frame-tree record names the documents under the peer's navigable. Absence shows as: a
           frame same origin with the clicked document, nested in a cross-origin frame, reporting no activation. */
        if (window_proxy_is_remote(kid)) {
            JS_FreeValue(ctx, kid);
            continue;
        }
        same = window_proxy_same_origin_of(kid);
        DCHECK(same,
               "a navigable THIS agent holds answered cross-origin — an instance is an origin-keyed agent "
               "cluster, so every document in it shares one origin");
        kctx = same ? ua_activate_navigable(ctx, kid)
             : window_proxy_materialized(kid) ? window_proxy_realm(ctx, kid) : NULL;
        if (kctx == NULL) {   /* a deferred navigable has no child navigables */
            JS_FreeValue(ctx, kid);
            continue;
        }
        n = iframe_child_navigable_count(kctx);
        for (i = n - 1; i >= 0; i--)
            JS_DefinePropertyValueUint32(ctx, stack, ntop++, iframe_child_navigable(kctx, i), JS_PROP_C_W_E);
        JS_FreeValue(ctx, kid);
    }
    JS_FreeValue(ctx, stack);
}

void user_activation_notify(JSContext *ctx)
{
    JSValueConst self = document_window_proxy(ctx);

    /* STEP 1. A document that is not fully active is not being interacted with: it is not the active document
       of a navigable in the tree, so there is no input path to it at all. */
    DCHECK(document_fully_active(ctx),
           "§6.4.2 step 1: an activation notification was performed for a Document that is not FULLY ACTIVE — "
           "a trusted input event is dispatched into the navigable's active document and nothing else");
    DCHECK(window_proxy_is(self), "§6.4.2's activation notification ran in a realm with no navigable");
    ua_activate(ctx);                             /* step 2: « document's relevant global object » */
    ua_notify_ancestors(ctx, self, world_doc_name(window_proxy_doc(self)));   /* step 3 */
    ua_notify_descendants(ctx, ctx);              /* step 4 */
}

void user_activation_route(JSContext *rctx, const char *tail)
{
    const char *activated = strchr(tail, '\t');

    DCHECK(activated != NULL && activated[1] != 0,
           "a routed activation notification carried no activated document — the zone parses the record "
           "ua_post_ancestor writes, its parent's document, world, marks, child's document and activated document");
    ua_activate(rctx);   /* step 5 for this ancestor's active window */
    ua_notify_ancestors(rctx, document_window_proxy(rctx), activated + 1);   /* step 3, the ancestors above it */
}

/* THE TWO CONSUMPTIONS' SHARED SET — steps 1-4 of both: "If W's navigable is null, then return"; the top-level
   traversable; "the inclusive descendant navigables of top's active document"; the active window of each.
   `history` picks which of the two fields step 5 writes, because the two algorithms differ in that one line
   and writing the walk twice would be two chances to get the SET wrong — and the set is the half of this that
   is a security property.
   The transient consumption's step 5 condition, "if window's last activation timestamp is not positive
   infinity", is that Window's has sticky activation (the record's invariant). Where the boolean still holds the
   Window's unknown, both answers leave the Window without transient activation, so the walk writes negative
   infinity and keeps the unknown as has sticky activation: a later transient question asks the sticky one
   first and finds the timestamp consumed in its activated arm. So the walk asks nothing and cannot suspend. */
static void ua_consume_page(JSContext *ctx, bool history)
{
    JSValueConst self = document_window_proxy(ctx);
    JSValue stack, top;
    uint32_t ntop = 0;

    DCHECK(window_proxy_is(self),
           "§6.4.2's consume user activation ran in a realm with no navigable — its step 1 returns for a "
           "Window whose navigable is null, and every Window this agent builds has one");
    stack = JS_NewArray(ctx);
    CHECK(!JS_IsException(stack),
          "OOM walking §6.4.2's inclusive descendant navigables — a consumption that misses a frame leaves it "
          "holding an activation the page has already spent, which is the abuse the exhaustive walk prevents");
    top = window_proxy_top_navigable(ctx, self);   /* step 2 */
    JS_DefinePropertyValueUint32(ctx, stack, ntop++, top, JS_PROP_C_W_E);
    while (ntop > 0) {                             /* steps 3-4, and step 5 as each item is reached */
        JSValue nav = JS_GetPropertyUint32(ctx, stack, --ntop);
        JSContext *nctx;
        int i, n;

        JS_DefinePropertyValueUint32(ctx, stack, ntop, JS_UNDEFINED, JS_PROP_C_W_E);
        if (window_proxy_destroyed(nav)) {
            JS_FreeValue(ctx, nav);
            continue;
        }
        DCHECK(!window_proxy_is_remote(nav),
               "§6.4.2's consumption reached a navigable whose ACTIVE WINDOW is a PEER instance's — the walk "
               "is deliberately NOT origin-filtered, so a cross-origin frame is IN this set and skipping it "
               "would leave it holding an activation this page has already spent; POST the consumption to the "
               "instance holding that document exactly as a cross-instance read is posted");
        if (!window_proxy_materialized(nav)) {
            /* A Window whose realm is deferred: step 5 writes the navigable's deferred values, which its realm
               adopts when it is built (user_activation_adopt). Where nothing wrote them it is born holding the
               activation source this realm's record holds, so `sticky` answers for it as for any Window holding
               it. It has no child navigables. */
            JSValueConst last;
            uint8_t flags;

            window_proxy_deferred_activation(nav, &last, &flags);
            if (history)
                window_proxy_set_deferred_activation(ctx, nav, JS_DupValue(ctx, last),
                                                     (uint8_t)(flags | UA_DEFERRED_HISTORY_SPENT));
            else if (!JS_IsUndefined(last))
                window_proxy_set_deferred_activation(ctx, nav, JS_NewFloat64(ctx, -INFINITY), flags);
            else
                window_proxy_set_deferred_activation(ctx, nav, JS_UNDEFINED,
                                                     (uint8_t)(flags | UA_DEFERRED_CONSUMED_UNKNOWN));
            JS_FreeValue(ctx, nav);
            continue;
        }
        nctx = window_proxy_realm(ctx, nav);
        if (history) {
            /* "set window's has history-action activation to false" */
            ua_set(nctx, UA_HISTORY, JS_FALSE);
        } else {
            /* "if window's last activation timestamp is not positive infinity, then set it to negative
               infinity" — a Window that was never activated STAYS never-activated, so a consumption cannot
               hand a page sticky activation it never earned. */
            JSValue rec = ua_record(nctx), flag = JS_GetPropertyStr(nctx, rec, UA_STICKY);
            JSValue last = ua_ts(nctx, UA_LAST);
            bool unknown = !JS_IsBool(flag);
            bool activated = !unknown && JS_VALUE_GET_BOOL(flag);

            JS_FreeValue(nctx, rec);
            DCHECK(!unknown || ua_is_source(nctx, flag),
                   "a §6.4.1 has sticky activation holds neither a boolean nor its realm's activation source");
            DCHECK(unknown || concolic_is(last) || (ua_number(nctx, last) == INFINITY) == !activated,
                   "a §6.4.1 record's last activation timestamp is positive infinity where has sticky activation "
                   "is true, or finite where it is false — the notification writes both and nothing else writes "
                   "positive infinity");
            JS_FreeValue(nctx, flag);
            JS_FreeValue(nctx, last);
            if (unknown || activated) ua_set(nctx, UA_LAST, JS_NewFloat64(nctx, -INFINITY));
        }
        n = iframe_child_navigable_count(nctx);
        for (i = n - 1; i >= 0; i--)
            JS_DefinePropertyValueUint32(ctx, stack, ntop++, iframe_child_navigable(nctx, i), JS_PROP_C_W_E);
        JS_FreeValue(ctx, nav);
    }
    JS_FreeValue(ctx, stack);
}

void user_activation_consume(JSContext *ctx)
{
    ua_consume_page(ctx, false);
}

void user_activation_consume_history_action(JSContext *ctx)
{
    ua_consume_page(ctx, true);
}

void user_activation_adopt(JSContext *rctx, JSValueConst last, uint8_t flags)
{
    bool notified = (flags & UA_DEFERRED_NOTIFIED) != 0;
    bool consumed = JS_IsNumber(last) && !concolic_is(last) && ua_number(rctx, last) == -INFINITY;

    DCHECK(flags <= (UA_DEFERRED_NOTIFIED | UA_DEFERRED_HISTORY_SPENT | UA_DEFERRED_CONSUMED_UNKNOWN) &&
           (JS_IsUndefined(last) ? !notified : notified || consumed) &&
           (!(flags & UA_DEFERRED_CONSUMED_UNKNOWN) || JS_IsUndefined(last)),
           "a deferred Window's §6.4.1 values are inconsistent — a stored timestamp is a notification's moment or "
           "a consumption's negative infinity, only a notification sets the notified flag, and a consumption of "
           "an unknown Window stores no timestamp");
    if (flags & UA_DEFERRED_CONSUMED_UNKNOWN)   /* has sticky activation stays the Window's unknown */
        ua_set(rctx, UA_LAST, JS_NewFloat64(rctx, -INFINITY));
    if (!JS_IsUndefined(last)) {
        /* Step 5.1's "current high resolution time" given this Window at the notification's moment, or the
           consumption's negative infinity; step 5.3's sticky activation holds either way. */
        ua_set(rctx, UA_LAST, consumed ? JS_NewFloat64(rctx, -INFINITY) : hr_time_relative(rctx, last));
        ua_set(rctx, UA_STICKY, JS_TRUE);
    }
    if (flags & UA_DEFERRED_HISTORY_SPENT) ua_set(rctx, UA_HISTORY, JS_FALSE);
    else if (notified) ua_set(rctx, UA_HISTORY, JS_TRUE);   /* step 5.2 */
    /* Step 5.4. No close watcher of this Window existed before its realm, so its manager is the initial one, on
       which a second notification with no group established between changes nothing. */
    if (notified) close_watcher_notify_user_activation(rctx);
}

/* ---- §6.4.4's UserActivation INTERFACE -----------------------------------------------------------------------
 *
 *   [Exposed=Window] interface UserActivation {
 *     readonly attribute boolean hasBeenActive;
 *     readonly attribute boolean isActive;
 *   };
 *
 * THE OBJECT CARRIES NO STATE OF ITS OWN, and that is the standard's shape rather than a stub: both getters
 * read "this's relevant global object", so the state they answer from is the record above and what the object
 * IS is the identity a page holds and brand-checks. It is minted with the realm below — §6.4.4 says "upon
 * creation of the Window object" — so the [SameObject] guarantee comes from the realm slot rather than from a
 * cache in navigator.c's getter, and no flow can make its own first read into every sibling's baseline. */
static JSClassID g_ua_class;
static JSClassID g_obj_slot = JS_INVALID_CLASS_ID;

/* THE RECORD — the Window §6.4.4's getters answer about, carried by the UserActivation rather than looked up
 * from the realm the getter was DEFINED in.
 *
 * WHY. §6.4.4 says "The hasBeenActive getter steps are to return true if this's relevant global object has
 * sticky activation" and "The isActive getter steps are to return true if this's relevant global object has
 * transient activation" — the subject is THIS's global. A C member runs in the realm that DEFINED it
 * (js_call_c_function sets `ctx = p->u.cfunc.realm`), so a getter reading the per-realm §6.4.1 record answered
 * about whichever realm's prototype the call went through.
 *
 * THE ASSERT THAT STOOD HERE WAS A PAGE-HELD ABORT SWITCH: it compared the receiver against this realm's own
 * UserActivation and DCHECKed them equal, and a receiver is PAGE-SUPPLIED INPUT, which a DCHECK may never
 * stand on. `Object.getOwnPropertyDescriptor(UserActivation.prototype, "isActive").get
 * .call(otherFrame.navigator.userActivation)` is two lines of ordinary JavaScript and ended the process.
 * `ua_brand` answers Web IDL §3.7.6's question one line above every caller and is the whole of what §3.7.6 asks.
 *
 * ITS REMEDY CLAUSE NAMED A DIFFERENT MECHANISM AND IS RECORDED AS WRONG RATHER THAN QUIETLY DROPPED, because
 * a reader who re-derives it will build it. It said to "hand each realm's UserActivation its navigable's
 * WindowProxy once §7.4 has built one, resolve it with window_proxy_realm, and read the timestamps out of THAT
 * realm". A WINDOWPROXY IS THE WRONG HANDLE FOR THIS FACT, and the difference is not a simplification: HTML
 * §7.2.3 makes a WindowProxy's realm FOLLOW its navigable across a navigation, so an object resolved through
 * one would start answering about a document that replaced the one it belongs to. §6.4.4's subject is "this's
 * relevant global object", and this object is minted with its Window and belongs to that Window for its whole
 * life, so the handle is the REALM. core/frame/bar_prop.c reaches the opposite conclusion for `visible` and is
 * right to: that member's answer is a fact about the NAVIGABLE, which does move on. The clause also gated the
 * repair on §7.4 having built a WindowProxy, and nothing here needs one.
 *
 * `global` IS WHAT MAKES `realm` SAFE, and it is a declared JSValue edge rather than a `JS_DupContext`: a
 * context reference hung off an opaque is invisible to gc_decref and would make the realm permanently
 * uncollectable, while a live global is a live realm because its members hold counted references to the realm
 * that defined them. core/timing/performance.c states that reasoning at its own record. */
typedef struct {
    JSContext *realm;    /* the W §6.4.1's timestamps are stored for. NOT a counted reference */
    JSValue    global;   /* "this's relevant global object" — OWNED, and what holds `realm` up */
} UserActivationRec;


/* WEB IDL §3.7.6 Attributes' BRAND CHECK. `UserActivation.prototype.isActive` read off a plain object is a
   TypeError, and
   a page tells that apart from `false` — which is the whole reason the members cannot be plain data properties
   on the one object. */
static bool ua_brand(JSContext *ctx, JSValueConst this_val)
{
    DCHECK(g_ua_class != 0, "a UserActivation getter ran before user_activation_init declared the class — the "
                            "getter is only reachable through a prototype the per-realm install builds, so "
                            "there is no route here that has not run the declaration first");
    if (JS_GetClassID(this_val) == g_ua_class) return true;
    JS_ThrowTypeError(ctx, "a UserActivation getter was read off something that is not a UserActivation");
    return false;
}

/* The accessor every member reaches the record through. The record is written once, by its mint before
   JS_SetOpaque, and never again, so it answers const, has no write accessor and is never captured. */
static const UserActivationRec *ua_rec(JSValueConst v)
{
    const UserActivationRec *r = g_ua_class ? JS_GetOpaque(v, g_ua_class) : NULL;
    return r;
}

/* JS_GetAnyOpaque and not JS_GetOpaque in BOTH — core/agent_state.h's rule: the collector dispatched here
   THROUGH the class, so the id is a fact it already has and must not look up. */
static void ua_finalizer(JSRuntime *rt, JSValue val)
{
    JSClassID id = 0;
    UserActivationRec *r = JS_GetAnyOpaque(val, &id);

    (void)id;
    DCHECK(r != NULL, "a UserActivation was finalized with no record — §6.4.4's object has exactly one mint "
                      "and it attaches the record with nothing in between that could collect");
    JS_FreeValueRT(rt, r->global);
    free(r);
}

static void ua_gc_mark(JSRuntime *rt, JSValueConst val, JS_MarkFunc *mark_func)
{
    JSClassID id = 0;
    const UserActivationRec *r = JS_GetAnyOpaque(val, &id);

    (void)id;
    DCHECK(r != NULL, "a UserActivation was marked with no record — its global is a counted reference and an "
                      "unmarked child keeps the internal count gc_decref subtracts, so gc_scan reads it as "
                      "rooted from OUTSIDE the heap and it is never collected at all");
    JS_MarkValue(rt, r->global, mark_func);
}

/* "THIS's RELEVANT GLOBAL OBJECT" — the W §6.4.4's two getters are about, ANSWERED off the receiver rather
   than asserted about. Every assert here stands on a value THIS component wrote at the mint, which is the only
   thing a DCHECK may stand on; the receiver's own brand is a TypeError one line above every caller. */
static JSContext *ua_environment(JSValueConst this_val)
{
    const UserActivationRec *r = ua_rec(this_val);

    DCHECK(r != NULL, "a UserActivation reached a getter with no record — the brand is the class and the mint "
                      "attaches the record before the object leaves it, so a branded object without one came "
                      "from a second mint that does not exist");
    DCHECK(r->realm != NULL, "a UserActivation names no Window — §6.4.4's mint is the one writer of this field "
                             "and it writes the realm it is installing into");
    return r->realm;
}

/* §6.4.4's TWO GETTERS, AND THEY ARE STEP MACHINES — which for a getter that takes no arguments and runs none
 * of the page's code needs saying, because the reason is neither of those. It is that the answer may be
 * UNKNOWN, and a question over an unknown FORKS: the getter has to be able to hand this flow one answer while
 * a sibling flow is snapshotted holding the other, and step_fork_run is the seam that does it. A plain C getter
 * cannot — it would take one arm silently, and `if (navigator.userActivation.isActive)` would then explore one
 * of its two branches and delete the other.
 *   IT IS ALSO WHAT KEEPS THE PAGE'S ANSWER AND THE ENGINE'S THE SAME ONE. `showPicker()` asks §6.4.1's
 * transient question through this same seam, so both are the one predicate in the flow's path constraint: a
 * page that reads `isActive` and then calls `showPicker()` cannot be told yes and then throw NotAllowedError.
 * Handing the page a concolic instead would have keyed its own `if` by the bare source, which is a DIFFERENT
 * predicate from the engine's, and the two would disagree in half the worlds.
 *
 *   §6.4.4 The UserActivation interface states both:
 *   "The hasBeenActive getter steps are to return true if this's relevant global object has sticky activation,
 *    and false otherwise."
 *   "The isActive getter steps are to return true if this's relevant global object has transient activation,
 *    and false otherwise." */
#define UA_GET_STAGES(X) \
    X(UA_GET_ASK, "HTML §6.4.4 the hasBeenActive / isActive getter steps (this's relevant global object's " \
                  "§6.4.1 sticky / transient activation state)")
enum { IDL_STEP_STAGE_BASE(UA_GET_STAGES) UA_GET_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const UA_GET_STEPS[] = { UA_GET_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* WHICH OF THE TWO GETTERS, as the magic one declaration carries — they are one algorithm over §6.4.1's two
   boolean states, and a second machine would be a second copy of the brand check and the realm assert. */
enum { UA_GET_STICKY = 0, UA_GET_TRANSIENT };

/* THE ONLY STATE EITHER GETTER HOLDS: which of the transient chain's two questions is outstanding. It holds no
   JSValue at all, so there is nothing for the visit to trace and nothing for a teardown to release — declared
   rather than omitted, because a machine with no `visit` is refused at registration. */
typedef struct { uint8_t phase; } UaGetState;

static void ua_get_visit(JSContext *ctx, void *st, JSStepVisit *v) { (void)ctx; (void)st; (void)v; }

static int ua_get_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                       JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    UaGetState *s = st;
    int magic = idl_step_magic(hdr);
    bool state = false;
    int rc;

    (void)argc; (void)argv; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    DCHECK(hdr->stage == UA_GET_ASK, "a UserActivation getter resumed into a stage §6.4.4 does not have");
    if (!ua_brand(ctx, hdr->this_val)) return -1;
    /* THE W IS THE RECEIVER'S, AND `ctx` IS THE CALL'S. §6.4.4's two getters are about "this's relevant global
       object", so the Window whose §6.4.1 timestamps are read is the one THIS belongs to — while the brand's
       TypeError above and the boolean below belong to the realm that made the call. That split is what the
       deleted assert was standing in for.
       IT IS THE `ctx` PARAMETER OF `*_run` AND NOT A NEW ARGUMENT, because that parameter ALREADY means the W:
       `ua_now`'s own declaration says so in as many words — "`ctx` IS the W the standard names — the three
       questions below are asked of a Window and answered against a timestamp stored in that same Window's
       record, so both ends of every comparison are measured from one origin". Passing the receiver's realm
       makes that sentence true for the one call shape it was not true for; it does not widen the contract. */
    rc = (magic == UA_GET_TRANSIENT)
             ? user_activation_transient_run(ua_environment(hdr->this_val), hdr, &s->phase, &state)
             : user_activation_sticky_run(ua_environment(hdr->this_val), hdr, &s->phase, &state);
    if (rc) return rc;
    *presult = JS_NewBool(ctx, state);
    return JS_STEP_DONE;
}

static const IdlStepDecl UA_GET_DECL = { ua_get_step, sizeof(UaGetState), ua_get_visit, NULL,
                                         "HTML §6.4.4 UserActivation.hasBeenActive / .isActive",
                                         UA_GET_STEPS };
static int g_id_has_been_active = -1, g_id_is_active = -1;

JSValue user_activation_object(JSContext *ctx)
{
    return realm_value_get(ctx, g_obj_slot);   /* OWNED — realm_value_get asserts the realm ran its install */
}

/* ---- the declaration and the per-realm record ----------------------------------------------------------- */

/* ONE RECORD PER REALM, BUILT WITH THE REALM. §6.4.1's values belong to a Window and a Window is created with
   its realm, so the record is written here and not lazily on the first read: a record built on first touch
   would be built inside whichever flow happened to ask first, and that flow's baseline would become every
   other flow's. §6.4.4's prototype, interface object and Window-associated object are built here for the same
   reason and in the same breath — they are this Window's, and §3.7 gives every realm its own. */
static void user_activation_install_realm(JSContext *ctx)
{
    JSValue rec = JS_NewObjectProto(ctx, JS_NULL);
    JSValue proto, prev, global, obj;
    UserActivationRec *r;

    CHECK(!JS_IsException(rec), "user activation: OOM building a realm's §6.4.1 record");
    /* The record's four values are written by user_activation_install_document, which knows the Window's
       document name its source identity is composed from. */
    realm_value_set(ctx, g_slot, rec);

    prev = JS_GetClassProto(ctx, g_ua_class);
    DCHECK(JS_IsNull(prev), "user_activation_install_realm ran twice in one realm — everything already holding "
                            "the first UserActivation.prototype would answer out of a discarded object");
    JS_FreeValue(ctx, prev);
    proto = JS_NewObject(ctx);
    CHECK(!JS_IsException(proto), "UserActivation.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "UserActivation");
    DCHECK(g_id_has_been_active >= 0 && g_id_is_active >= 0,
           "§6.4.4's getters were installed on a realm's prototype before user_activation_init declared them");
    idl_install_accessor_step(ctx, proto, "hasBeenActive", g_id_has_been_active, -1);
    idl_install_accessor_step(ctx, proto, "isActive", g_id_is_active, -1);
    JS_SetClassProto(ctx, g_ua_class, JS_DupValue(ctx, proto));

    /* §3.7.1's INTERFACE OBJECT, on THIS realm's global. §6.4.4 declares no constructor, so `new
       UserActivation()` is a TypeError — and its presence is what tells a feature-detecting bundle that the
       interface exists at all, which is exactly the gate this component was built to stop lying about. */
    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "UserActivation",
                                         idl_interface_object(ctx, "UserActivation", proto));
    JS_FreeValue(ctx, global);

    /* "Upon creation of the Window object, its associated UserActivation must be set to a new UserActivation
       object created in the Window object's relevant realm." */
    obj = JS_NewObjectProtoClass(ctx, proto, g_ua_class);
    JS_FreeValue(ctx, proto);
    CHECK(!JS_IsException(obj), "the Window's associated UserActivation could not be allocated");
    /* THE RECORD, ATTACHED BEFORE THE OBJECT LEAVES THIS FUNCTION — which is what ua_environment's "a branded
       object without one came from a second mint that does not exist" rests on, and there is no second mint.
       The quoted sentence above is why the realm written here is the right one: the object is "created in the
       Window object's relevant realm", so the realm it is installed into IS the W it answers about. */
    r = lexbor_calloc(1, sizeof *r);
    CHECK(r != NULL, "this realm's UserActivation record could not be allocated");
    r->realm = ctx;
    r->global = JS_GetGlobalObject(ctx);   /* OWNED by the record from here */
    JS_SetOpaque(obj, r);
    realm_value_set(ctx, g_obj_slot, obj);
}

void user_activation_init(JSContext *ctx)
{
    JSClassDef d = { "UserActivation", .finalizer = ua_finalizer, .gc_mark = ua_gc_mark };

    DCHECK(g_slot == JS_INVALID_CLASS_ID, "user_activation_init ran twice — the record's slot is declared once per AGENT");
    g_slot = realm_value_declare(ctx, "HTML §6.4.1 the Window's user activation values");
    /* THE CLASS IS BOTH THE PER-REALM PROTOTYPE SLOT AND THE BRAND: the one object per realm WEARS it, so
       §3.7.6 Attributes' check is a class-id comparison and a page cannot forge one. */
    JS_NewClassID(JS_GetRuntime(ctx), &g_ua_class);
    CHECK(JS_NewClass(JS_GetRuntime(ctx), g_ua_class, &d) == 0,
          "UserActivation: the per-realm prototype slot could not be declared");
    /* AND THE CLASS IS AGENT STATE BESIDE THE TWO SLOTS BELOW, UNDER THE SAME ROW. It is minted inside
       core/platform.c's declare column by the same allocator realm_value_declare draws from, so leaving it
       undeclared is a class id that column minted and this browser was never told about — the direction
       that file's conservation identity aborts on. */
    agent_state_class("element", &g_ua_class, "HTML §6.4.4's UserActivation class");
    g_obj_slot = realm_value_declare(ctx, "HTML §6.4.4 the Window's associated UserActivation");
    /* THE TWO GETTERS ARE ONE DECLARATION WITH TWO MAGICS — declared once per AGENT, like every other member,
       because the id a declaration returns is the RUNTIME's and a per-realm declaration would mint the machine
       once per document. */
    g_id_has_been_active = idl_getter_id_step(ctx, &UA_GET_DECL, UA_GET_STICKY);
    g_id_is_active = idl_getter_id_step(ctx, &UA_GET_DECL, UA_GET_TRANSIENT);
    /* WHAT THIS COMPONENT HOLDS FOR THE AGENT, DECLARED — core/agent_state.h. The row is `element` and
       NOT this file: HTML §6.4 is declared from html_form_declare, which
       element_init reaches through html_element_init, so element_free is the release that reaches
       this one, and a sub-component names the row that releases it. The slot is a CLASS ID —
       core/realm.c's realm_value_declare mints one — taken inside core/platform.c's declare column
       and named to no declaration, which is the direction that file's conservation identity aborts
       on. */
    agent_state_realm_slot("element", &g_slot,
                           "HTML §6.4.1's per-realm user-activation values slot");
    agent_state_realm_slot("element", &g_obj_slot,
                           "HTML §6.4.4's per-realm associated UserActivation slot");
    realm_declare_intrinsic(user_activation_install_realm);
}

void user_activation_install_document(JSContext *ctx, uint32_t doc)
{
    JSValue rec = ua_record(ctx), had = JS_GetPropertyStr(ctx, rec, UA_SOURCE);
    /* The unknown is baked into the baseline: whether the user has interacted with this Window is not a fact any
       flow established, so a value minted on the first read would make whichever flow asked first the source of
       every sibling's answer. The two booleans start as that same unknown, or as false where a host with no
       source overlay gives the plain positive infinity. */
    JSValue src = ua_never_activated(ctx, doc);
    bool unknown = concolic_is(src);

    DCHECK(JS_IsUndefined(had), "a realm's §6.4.1 record was given its values by a second document install — a "
                                "realm hosts one document here, so the second Window would answer from the first's "
                                "source");
    JS_FreeValue(ctx, had);
    JS_SetPropertyStr(ctx, rec, UA_SOURCE, JS_DupValue(ctx, src));
    JS_SetPropertyStr(ctx, rec, UA_HISTORY, unknown ? JS_DupValue(ctx, src) : JS_FALSE);
    JS_SetPropertyStr(ctx, rec, UA_STICKY, unknown ? JS_DupValue(ctx, src) : JS_FALSE);
    JS_SetPropertyStr(ctx, rec, UA_LAST, src);
    JS_FreeValue(ctx, rec);
}

void user_activation_free(void)
{
    /* The RECORDS, the prototypes, the interface objects and the Window-associated objects are the realms' —
       each is released with its context, and a UserActivation's own record goes with it through ua_finalizer.
       What the agent holds is the two slots, and a slot id is a class id in a runtime that is going away with
       it. */
    g_id_has_been_active = -1;
    g_id_is_active = -1;
    /* THE TWO SLOTS ARE NOT PUT BACK HERE ANY MORE. They are declared under `element`, whose release ends
       in agent_state_undo — one reset, computed from the registry that already holds each one's address
       and its kind. Lines here as well would be a SECOND resetter beside that one, which is the pair
       core/agent_state.h's undo exists to stop being kept by hand. */
    /* AND THE CASCADE REACHED THIS FILE — the claim that entitles element_free's last line to put this
       file's slot back. See core/agent_state.h's agent_state_reached. */
    agent_state_reached("element");
}
