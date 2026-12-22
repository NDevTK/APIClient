/* HTML §6.4 Tracking user activation. See user_activation.h. */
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

/* HTML §6.4.1's three values of a Window: the last activation timestamp (a DOMHighResTimeStamp, positive
   infinity while never activated, negative infinity once consumed), has history-action activation and has
   sticky activation. Only transient activation compares the timestamp with the clock.

   Where the timestamp is the unknown the record was born with, each boolean holds that unknown too, and asking
   it is the sticky question (ua_flag_run). An invariant the walks rely on: the timestamp is positive infinity
   exactly where has sticky activation is false, because the notification writes both and the consumption leaves
   positive infinity alone. */
#define UA_LAST    "lastActivation"
#define UA_HISTORY "hasHistoryActionActivation"
#define UA_STICKY  "hasStickyActivation"
/* The unknown the record was born with, kept after a notification overwrites UA_LAST, so that the answer a flow
   settled about it can still be read (user_activation_unsettled). Written once, when the Window's document
   installs. */
#define UA_SOURCE  "activationSource"

/* HTML §6.4.1's transient activation duration, "at most a few seconds". Five, as in Chrome. */
#define UA_TRANSIENT_ACTIVATION_DURATION_MS 5000.0

/* The unknown of one Window: its shape for a record, and its source identity, UA_SRC with `@` and the Window's
   document name. It is the Window's own because a notification activates some of a page's Windows and not
   others. decide.c keys a fork by source and then operation, so the two operation strings keep the two
   questions apart. */
#define UA_SHAPE       "{user has interacted}"
#define UA_SRC         "window.userActivation"
#define UA_OP_STICKY    "HTML §6.4.1 sticky activation"
#define UA_OP_TRANSIENT "HTML §6.4.1 transient activation"
/* A deferred Window that a consumption reached before anything was written for it: its realm adopts negative
   infinity as the last activation timestamp and keeps its own unknown as has sticky activation. */
#define UA_DEFERRED_CONSUMED_UNKNOWN 4

/* The two questions of user_activation_transient_run, in the caller's phase byte. Zero is the first. */
enum { UA_PH_STICKY = 0, UA_PH_RECENT };

/* The byte a deferred navigable carries beside its stored timestamp (window_proxy_deferred_activation): whether
   a notification ran for its Window, and whether a history-action consumption ran after the last one. */
enum { UA_DEFERRED_NOTIFIED = 1, UA_DEFERRED_HISTORY_SPENT = 2 };

static JSClassID g_slot = JS_INVALID_CLASS_ID;

/* This realm's record. Owned. */
static JSValue ua_record(JSContext *ctx)
{
    JSValue rec = realm_value_get(ctx, g_slot);

    DCHECK(JS_IsObject(rec), "a realm answered for its Window's §6.4.1 user activation state with no record");
    return rec;
}

/* A timestamp of the record, owned: a number, or an unknown, which is the source it was born with or a moment
   of an unknown clock that a notification stored. */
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

/* A timestamp the caller has found to be no unknown. */
static double ua_number(JSContext *ctx, JSValueConst v)
{
    double d = 0;

    DCHECK(!concolic_is(v), "a §6.4.1 activation timestamp that is UNKNOWN was read as a number — the "
                            "comparison would be against NaN, which answers every one of §6.4.1's three "
                            "questions false without asking the solver any of them");
    JS_ToFloat64(ctx, &d, v);
    return d;
}

/* Writes a field of `rctx`'s own Window, since a notification and a consumption each write a set of Windows.
   The heap delta takes the write, so one arm's consumption is not its sibling's. `v` is consumed. */
static void ua_set(JSContext *rctx, const char *field, JSValue v)
{
    JSValue rec = ua_record(rctx);

    JS_SetPropertyStr(rctx, rec, field, v);
    JS_FreeValue(rctx, rec);
}

/* The initial timestamp: positive infinity as the example of a source, or alone in a host with no source
   overlay, where every question below is arithmetic.

   An arm that answers sticky activation true over it assumes that §6.4.2's notification ran for this Window
   before the question. The close watcher manager is notified at the question (ua_ask), where a recipe's replay
   performs that notification. */

/* Named residual. Not covered: the rest of that notification's set, the Window's ancestors and same-origin
   descendants. Next diff builds: this Window's source written into each of their records that still holds its
   own unknown, on the activated arm. Absence shows as: a world in which a frame reads
   navigator.userActivation.hasBeenActive true while its parent reads false. */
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

/* What the tool's activation of `ctx`'s Window, the newest act of `f`'s path, makes hold, stated on the act so
   the recipe states no forced arm for it. A replay performs §6.4.2's notification at the first read of the
   Window's activation state (ua_flag_run), so the sticky question over its source answers activated (completion
   1), and a transient one answers within the duration (completion 1): the moments that answer admits include
   that read's own.

   Named residual. Not covered: a transient question that answered not within the duration, which the recipe
   states as a forced arm the replay never asks, since its notification wrote a concrete timestamp. Next diff
   builds: the activation's due point placed the duration before that question. Absence shows as: a re-fire
   diverging on a forced arm never asked, on a path that read transient activation false and sticky activation
   true of one Window. */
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

/* The act a person performs for the activated arm of `ctx`'s Window's sticky question, or a replay where its
   recipe states it (ua_flag_run): an activation triggering input event in its document, with the Window's frame
   path, each step its container's locator in its parent's document, outermost first, and what it entails
   (ua_act_entails). A modelled act is the tool's, so its flow's requests are driven (flow_path_driven). Answers
   false where the path already states it.

   Named residual. Not covered: a Window with ancestors in a peer instance, whose path starts at this agent's
   outermost document. Next diff builds: the rest of the path from the zone's frame-tree record. Absence shows
   as: an activation act naming a frame path that does not start at the top-level document. */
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

/* One question over the unknown `last`, consumed here. Completion 0 is the example's answer, no activation. The
   driver reads the operand after this returns, so another reference must hold it, as the record does for its
   timestamp.

   Named residual. Not covered: the current time as the operand. hr_time_current has just made it and nothing else
   holds it, so the driver reads freed memory. Next diff builds: that value on the calling machine's state until the
   answer. Absence shows as: isActive read in a timer whose delay was unknown, after a click, failing under ASan. */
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
    /* §6.4.2 step 5.4 for this Window, at the question, where a replay performs it too (ua_flag_run): both
       notify the close watcher manager after the same establishes. */
    if (arm == 1 && !strcmp(op, UA_OP_STICKY) && ua_push_act(ctx)) close_watcher_notify_user_activation(ctx);
    return 0;
}

/* The current high resolution time given W (HR-TIME §4), `ctx` being W: a Window's timestamp and the time it is
   compared with are measured from that Window's own time origin. */

/* Owned, and a value: the event loop's clock is unknown once a timer set with an unknown timeout has fired. */
static JSValue ua_now(JSContext *ctx)
{
    return hr_time_current(ctx);
}

/* One of the two booleans of this realm's Window: what this engine wrote, or else the sticky question over the
   source the field holds. A recipe's activation that is due here (act_replay_activation_due) is performed
   first, since the first read of the Window's activation state is where the recorded path took it. The
   notification writes both booleans, so the read then asks nothing. */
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
    DCHECK(*phase == UA_PH_STICKY,
           "§6.4.1's sticky-activation question was asked on a phase byte the transient chain left mid-question "
           "— the two questions would then answer each other, since the second is only ever asked inside the "
           "first's true arm");
    return ua_flag_run(ctx, h, UA_STICKY, out);
}

int user_activation_transient_run(JSContext *ctx, JSStepHdr *h, uint8_t *phase, bool *out)
{
    /* A conjunction asked left to right, so no flow holds "recently but never". The first conjunct is has
       sticky activation: a timestamp is a moment the clock has passed, or an infinity, and it is positive
       infinity exactly where that boolean is false. */
    JSValue last;
    int rc;

    if (*phase == UA_PH_STICKY) {
        bool sticky = false;

        rc = ua_flag_run(ctx, h, UA_STICKY, &sticky);
        if (rc) return rc;
        if (!sticky) {                      /* the second conjunct is never asked */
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
        if (l == -INFINITY) {               /* consumed */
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
    *phase = UA_PH_STICKY;                  /* ready for the next question */
    return 0;
}

int user_activation_history_action_run(JSContext *ctx, JSStepHdr *h, uint8_t *phase, bool *out)
{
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
    /* Completion 1 of the sticky question is "activated"; either one settled is an answer. */
    unsettled = solver_outcome_settled(history, UA_OP_STICKY, 2) < 0;
    JS_FreeValue(wctx, history);
    return unsettled;
}

/* ---- HTML §6.4.2 Processing model ------------------------------------------------------------------------------ */

/* The two walks take different sets, as the standard's note says: a notification activates the ancestors and
   the same-origin descendants, and a consumption spends the activation of every browsing context of the page,
   so that a hierarchy of frames cannot spend one interaction many times. */

/* Step 5 of the activation notification steps, for one Window: 5.1 the timestamp, 5.2 and 5.3 the booleans, 5.4
   its close watcher manager (HTML §6.10.2). */
static void ua_activate(JSContext *rctx)
{
    /* Read for this Window and not handed in, because each Window measures from its own time origin. */
    ua_set(rctx, UA_LAST, ua_now(rctx));
    ua_set(rctx, UA_HISTORY, JS_TRUE);   /* step 5.2 */
    ua_set(rctx, UA_STICKY, JS_TRUE);    /* step 5.3 */
    close_watcher_notify_user_activation(rctx);
}

/* Step 5 for the active window of `proxy`, a navigable of this agent. Where its realm is not built, the
   navigable keeps the values as the unsafe moment, and the realm adopts them (user_activation_adopt): a walk
   that built every deferred realm it looked at would exhaust the heap. Answers the realm, or NULL for a
   deferred navigable, which has no child navigables. */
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

/* Step 3 across an instance boundary. `parent`, the parent of this agent's navigable `below`, is a peer's, and
   so is the rest of the ancestor walk. The routed record is `useractivation.notify <parent's document> <world>
   <marks> <below's document> <activated>` with the posting flow's clock, `activated` naming the Document the
   input event is dispatched in. The zone routes it only after its own frame-tree record agrees
   (host/src/session.rs's route_activation), and the instance holding the parent goes on from there
   (user_activation_route). */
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

/* Step 3: the ancestor navigables, whatever their origin. The first one a peer holds takes the rest of the walk. */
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
    JS_FreeValue(ctx, p);   /* JS_UNDEFINED at the top of the tree */
}

/* Step 4: the descendant navigables whose active document is same origin. A cross-origin child does not end its
   subtree's part in the set, since a same-origin grandchild under it is in it. The stack is a JS Array, so
   nesting costs heap and not C stack. */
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
        /* HTML §7.5.10 step 6 has made its browsing context null, so it has no active window. */
        if (window_proxy_destroyed(kid)) {
            JS_FreeValue(ctx, kid);
            continue;
        }
        /* A peer's navigable is cross-origin with this document, since a same-origin child is held by this
           agent.

           Named residual. Not covered: this agent's documents nested under a cross-origin child. Next diff
           builds: their notification, posted through the zone, whose frame-tree record names the documents
           under the peer's navigable. Absence shows as: a frame same origin with the clicked document, nested
           in a cross-origin frame, reporting no activation. */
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

    DCHECK(document_fully_active(ctx),
           "§6.4.2 step 1: an activation notification was performed for a Document that is not FULLY ACTIVE — "
           "a trusted input event is dispatched into the navigable's active document and nothing else");
    DCHECK(window_proxy_is(self), "§6.4.2's activation notification ran in a realm with no navigable");
    ua_activate(ctx);                             /* step 2 */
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
    ua_notify_ancestors(rctx, document_window_proxy(rctx), activated + 1);   /* step 3 above it */
}

/* Both consumptions: the inclusive descendant navigables of the top-level traversable's active document, and
   `history` says which field step 5 writes. The transient one's condition, a timestamp that is not positive
   infinity, is that Window's has sticky activation. Where that is still unknown, either answer leaves the
   Window without transient activation, so the walk writes negative infinity and keeps the unknown: it asks
   nothing and cannot suspend.

   Named residual. Not covered: a navigable a peer instance holds, which the assert below refuses, so the
   activated arm of `open(url)` in a page with a cross-origin frame stops a dev build, and a release build
   spends nothing in the peer. Next diff builds: the consumption posted through the zone, as ua_post_ancestor
   posts the notification. Absence shows as: a cross-origin frame's isActive staying true after its parent
   opened a window, where Chrome 159 answers false. */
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
            /* A deferred Window has no child navigables. Step 5 writes the values its realm adopts when it is
               built. Where nothing was written yet, it is born with its own unknown, which
               UA_DEFERRED_CONSUMED_UNKNOWN keeps as its sticky activation. */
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
            ua_set(nctx, UA_HISTORY, JS_FALSE);
        } else {
            /* A Window that was never activated stays so: a consumption gives no sticky activation. */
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
        /* Step 5.1's time measured from this Window's origin, or the consumption's negative infinity. Has
           sticky activation is true either way. */
        ua_set(rctx, UA_LAST, consumed ? JS_NewFloat64(rctx, -INFINITY) : hr_time_relative(rctx, last));
        ua_set(rctx, UA_STICKY, JS_TRUE);
    }
    if (flags & UA_DEFERRED_HISTORY_SPENT) ua_set(rctx, UA_HISTORY, JS_FALSE);
    else if (notified) ua_set(rctx, UA_HISTORY, JS_TRUE);   /* step 5.2 */
    /* Step 5.4. No close watcher of this Window existed before its realm, so its manager is the initial one, on
       which a second notification with nothing established between changes nothing. */
    if (notified) close_watcher_notify_user_activation(rctx);
}

/* ---- HTML §6.4.4 The UserActivation interface ------------------------------------------------------------------ */

/*   [Exposed=Window] interface UserActivation {
       readonly attribute boolean hasBeenActive;
       readonly attribute boolean isActive;
     };

   One object per Window, made with its realm, so the same object answers every read of
   navigator.userActivation. The state is the record above. */
static JSClassID g_ua_class;
static JSClassID g_obj_slot = JS_INVALID_CLASS_ID;

/* Which Window the object is about: "this's relevant global object". A getter called on another frame's object
   runs in the realm that defined it, so the realm is the receiver's and is kept here. It is the realm and not a
   WindowProxy, which would go on to the document that replaced this one. */
typedef struct {
    JSContext *realm;    /* not counted: `global` keeps it alive */
    JSValue    global;   /* owned. A context reference held here would hide from the collector and keep the
                            realm forever */
} UserActivationRec;


/* Web IDL §3.7.6's brand check, which throws for any other receiver. */
static bool ua_brand(JSContext *ctx, JSValueConst this_val)
{
    DCHECK(g_ua_class != 0, "a UserActivation getter ran before user_activation_init declared the class — the "
                            "getter is only reachable through a prototype the per-realm install builds, so "
                            "there is no route here that has not run the declaration first");
    if (JS_GetClassID(this_val) == g_ua_class) return true;
    JS_ThrowTypeError(ctx, "a UserActivation getter was read off something that is not a UserActivation");
    return false;
}

/* The record is written once, before the object leaves its mint, so it is const and never captured. */
static const UserActivationRec *ua_rec(JSValueConst v)
{
    const UserActivationRec *r = g_ua_class ? JS_GetOpaque(v, g_ua_class) : NULL;
    return r;
}

/* JS_GetAnyOpaque, because the collector came here through the class (core/agent_state.h). */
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

/* The Window that §6.4.4's getters answer about. */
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

/* The two getters are step machines because their answer can be unknown: this flow takes one answer and a
   sibling the other. showPicker() asks the same question through the same seam, so a page that read isActive
   true is not refused by it. */
#define UA_GET_STAGES(X) \
    X(UA_GET_ASK, "HTML §6.4.4 the hasBeenActive / isActive getter steps (this's relevant global object's " \
                  "§6.4.1 sticky / transient activation state)")
enum { IDL_STEP_STAGE_BASE(UA_GET_STAGES) UA_GET_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const UA_GET_STEPS[] = { UA_GET_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* which getter, as the magic of its declaration */
enum { UA_GET_STICKY = 0, UA_GET_TRANSIENT };

/* The phase byte is all the state there is, so the visit has nothing to name. */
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
    /* The Window is the receiver's. The brand's TypeError and the answer are the calling realm's. */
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
    return realm_value_get(ctx, g_obj_slot);   /* owned */
}

/* ---- the declaration and the per-realm record ----------------------------------------------------------- */

/* The record and the interface's objects are made with the realm. Made on a first read, they would belong to
   whichever flow read first. */
static void user_activation_install_realm(JSContext *ctx)
{
    JSValue rec = JS_NewObjectProto(ctx, JS_NULL);
    JSValue proto, prev, global, obj;
    UserActivationRec *r;

    CHECK(!JS_IsException(rec), "user activation: OOM building a realm's §6.4.1 record");
    /* Its values are user_activation_install_document's, which knows the Window's document name. */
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

    /* There is no constructor, so `new UserActivation()` is a TypeError. */
    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "UserActivation",
                                         idl_interface_object(ctx, "UserActivation", proto));
    JS_FreeValue(ctx, global);

    obj = JS_NewObjectProtoClass(ctx, proto, g_ua_class);
    JS_FreeValue(ctx, proto);
    CHECK(!JS_IsException(obj), "the Window's associated UserActivation could not be allocated");
    /* Attached before the object leaves this function, which ua_environment relies on. */
    r = lexbor_calloc(1, sizeof *r);
    CHECK(r != NULL, "this realm's UserActivation record could not be allocated");
    r->realm = ctx;
    r->global = JS_GetGlobalObject(ctx);   /* owned by the record */
    JS_SetOpaque(obj, r);
    realm_value_set(ctx, g_obj_slot, obj);
}

void user_activation_init(JSContext *ctx)
{
    JSClassDef d = { "UserActivation", .finalizer = ua_finalizer, .gc_mark = ua_gc_mark };

    DCHECK(g_slot == JS_INVALID_CLASS_ID, "user_activation_init ran twice — the record's slot is declared once per AGENT");
    g_slot = realm_value_declare(ctx, "HTML §6.4.1 the Window's user activation values");
    /* The one object per realm has this class, so the class id is the brand. */
    JS_NewClassID(JS_GetRuntime(ctx), &g_ua_class);
    CHECK(JS_NewClass(JS_GetRuntime(ctx), g_ua_class, &d) == 0,
          "UserActivation: the per-realm prototype slot could not be declared");
    agent_state_class("element", &g_ua_class, "HTML §6.4.4's UserActivation class");
    g_obj_slot = realm_value_declare(ctx, "HTML §6.4.4 the Window's associated UserActivation");
    g_id_has_been_active = idl_getter_id_step(ctx, &UA_GET_DECL, UA_GET_STICKY);
    g_id_is_active = idl_getter_id_step(ctx, &UA_GET_DECL, UA_GET_TRANSIENT);
    /* Declared under `element`, the row whose release reaches this file, through html_form_declare. */
    agent_state_realm_slot("element", &g_slot,
                           "HTML §6.4.1's per-realm user-activation values slot");
    agent_state_realm_slot("element", &g_obj_slot,
                           "HTML §6.4.4's per-realm associated UserActivation slot");
    realm_declare_intrinsic(user_activation_install_realm);
}

void user_activation_install_document(JSContext *ctx, uint32_t doc)
{
    JSValue rec = ua_record(ctx), had = JS_GetPropertyStr(ctx, rec, UA_SOURCE);
    /* The unknown is in the realm's baseline: made on a first read, it would be whichever flow asked first. The
       booleans start as the same unknown, or false where there is no source overlay.

       Named residual. Not covered: sticky activation carried over a navigation to a same-origin document (HTML
       §6.4.1). Next diff builds: the old Window's has sticky activation handed to the new record by the
       navigation. Absence shows as: hasBeenActive answering false on the page a clicked same-origin link
       opened, where Chrome 159 answers true. */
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
    /* What the realms hold goes with them. The slots are put back by agent_state_undo with the `element` row. */
    g_id_has_been_active = -1;
    g_id_is_active = -1;
    /* This claims that the release reached this file (core/agent_state.h). */
    agent_state_reached("element");
}
