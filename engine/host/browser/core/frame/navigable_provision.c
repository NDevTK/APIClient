/* The provision rendezvous and its delivery. See navigable_provision.h. */
#include <string.h>

#include <stdlib.h>

#include "check.h"
#include "quickjs-step.h"
#include "core/css/css_presentational_hints.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/frame/navigable_provision.h"
#include "core/frame/session_history.h"
#include "core/frame/remote_object.h"
#include "core/frame/viewport.h"
#include "core/frame/window_proxy.h"
#include "core/permissions_policy/permissions_policy.h"
#include "solver/engine.h"
#include "solver/flow.h"
#include "solver/world.h"

static int g_commit_stepid = -1;

/* The delivery's captures, in closure-data order. */
enum {
    COMMIT_PROXY,        /* the WindowProxy being navigated */
    COMMIT_KIND,         /* NavigableCommit */
    COMMIT_INCOMING,     /* the incoming Document's name, as its handle */
    COMMIT_URL,          /* the address the incoming Document is at */
    COMMIT_ORIGIN,       /* its origin, as origin_id's handle: an opaque origin does not survive a serialization */
    COMMIT_NAVIGATION,   /* §7.4.2.2's navigationId */
    COMMIT_HANDLING,     /* its historyHandling */
    COMMIT_N
};

#define COMMIT_STAGES(X)                                                                                       \
    X(COMMIT_ANSWERED, "HTML §7.4.2.2 \"Beginning navigation\"'s in-parallel steps, at the trusted zone's "     \
                       "answer to the provision of a Document another agent builds")
enum { COMMIT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const COMMIT_STEPS[] = { COMMIT_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct { JSStepHdr hdr; } CommitState;

/* The state is the header alone: every value is read through JS_StepClosureData or step_arg, which the runtime
   owns, so a reference taken here would be one nobody released. */
static void commit_visit(JSContext *ctx, void *st, JSStepVisit *v) { (void)ctx; (void)st; (void)v; }
_Static_assert(sizeof(CommitState) == sizeof(JSStepHdr),
               "the provision delivery's state gained a field that commit_visit does not declare");

static uint32_t commit_u32(JSContext *ctx, const CommitState *s, int i)
{
    uint32_t v = 0;

    CHECK(JS_ToUint32(ctx, &v, JS_StepClosureData(&s->hdr, i)) == 0,
          "navigable_provision: a delivery's integer capture would not convert");
    return v;
}

static int commit_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    CommitState *s = st;
    JSValueConst proxy = JS_StepClosureData(&s->hdr, COMMIT_PROXY);
    JSValueConst answer = step_arg(&s->hdr, 0);
    const uint32_t incoming = commit_u32(ctx, s, COMMIT_INCOMING);
    const NavigableCommit kind = (NavigableCommit)commit_u32(ctx, s, COMMIT_KIND);

    (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    STEP_DISPATCH(COMMIT_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(COMMIT_ANSWERED);
    DCHECK(s->hdr.argc == 1, "the provision delivery was called with something other than the zone's answer");
    DCHECK(window_proxy_is(proxy) && (kind == NAVIGABLE_COMMIT_TO_PEER || window_proxy_is_top_level(proxy)),
           "the provision delivery captured something other than a WindowProxy, or a swap of a nested navigable's");
    /* The zone refused the document: the failure arm of flow_decline_fork carries Fetch's network error.
       Named residual. Not covered: HTML §7.4.5 "Populating a session history entry"'s arm for a null navigation
       params, which sets the entry's document to "a document for inline content that doesn't have a DOM" (an
       error page). Next diff builds that error Document in this agent for a refused provision. Its absence shows
       as a navigable whose cross-origin navigation the zone refused still answering as its old Document. */
    if (JS_IsNull(answer)) {
        window_proxy_navigation_ended(proxy, commit_u32(ctx, s, COMMIT_NAVIGATION));
        return JS_STEP_DONE;
    }
    {
        JSValue seatedv = JS_GetPropertyStr(ctx, answer, "seated");
        const char *seated = JS_ToCString(ctx, seatedv);

        DCHECK(JS_IsString(seatedv) && seated != NULL && !strcmp(seated, world_doc_name(incoming)),
               "the zone answered a provision with a document other than the one this record minted — it names "
               "the seated document on every answer, and the rendezvous is this record's alone");
        JS_FreeCString(ctx, seated);
        JS_FreeValue(ctx, seatedv);
    }
    /* §7.4.2.2's in-parallel steps abort a navigation once "navigable's ongoing navigation is no longer
       navigationId": a later navigation of the navigable begun since the ask replaces this one. A navigable whose
       browsing context is gone (§7.3.1.6's destroy, a swap) presents nothing to move. */
    if (window_proxy_ongoing_navigation(proxy) != commit_u32(ctx, s, COMMIT_NAVIGATION) ||
        window_proxy_browsing_context_null(ctx, proxy))
        return JS_STEP_DONE;
    /* The presented traversable's Document is unloaded before the navigable moves on (window_proxy_go_to_successor). */
    if (window_proxy_materialized(proxy) && engine_presents(window_proxy_realm(ctx, proxy))) {
        const char *handling = JS_ToCString(ctx, JS_StepClosureData(&s->hdr, COMMIT_HANDLING));

        CHECK(handling != NULL, "navigable_provision: OOM reading a navigation's history handling");
        if (kind == NAVIGABLE_COMMIT_TO_PEER) {
            const char *url = JS_ToCString(ctx, JS_StepClosureData(&s->hdr, COMMIT_URL));

            CHECK(url != NULL, "navigable_provision: OOM reading the incoming Document's address");
            window_proxy_succeeded_by_peer(ctx, proxy, incoming, url, origin_by_id(commit_u32(ctx, s, COMMIT_ORIGIN)));
            JS_FreeCString(ctx, url);
        }
        session_history_document_left(ctx, handling, incoming);
        JS_FreeCString(ctx, handling);
        window_proxy_navigation_ended(proxy, commit_u32(ctx, s, COMMIT_NAVIGATION));
        return JS_STEP_DONE;
    }
    if (kind == NAVIGABLE_COMMIT_SWAP) {
        /* §7.1.3.2 step 10's note: "browsingContext will not be used by the new Document that we are about to
           create". Per flow, through the WindowProxy record's capture. */
        window_proxy_discard_browsing_context(ctx, proxy);
        return JS_STEP_DONE;
    }
    DCHECK(kind == NAVIGABLE_COMMIT_TO_PEER, "the provision delivery captured a commit kind it does not name");
    {
        const char *url = JS_ToCString(ctx, JS_StepClosureData(&s->hdr, COMMIT_URL));
        const Origin *origin = origin_by_id(commit_u32(ctx, s, COMMIT_ORIGIN));

        CHECK(url != NULL, "navigable_provision: OOM reading the incoming Document's address");
        /* HTML §7.5.10 Destroying documents step 2's abort of the outgoing Document, whose §7.5.11 step 2 cancels
           the fetches it began: its navigable no longer presents it.
           Named residual. Not covered: §7.4.6.1's unload of the outgoing Document and §7.5.10's other steps at
           this move (§7.5.11 step 4's parser abort, step 5's removal of its queued tasks). Next diff runs
           §7.4.6.1's unload and destroy here. Its absence shows as a task or parser of a Document whose navigable
           a peer now presents running in this timeline. */
        flow_abort_document_load(flow_running(), window_proxy_doc(proxy));
        window_proxy_navigate_to_peer(ctx, proxy, incoming, url, origin);
        viewport_peer_child_committed(ctx, proxy);
        window_proxy_navigation_ended(proxy, commit_u32(ctx, s, COMMIT_NAVIGATION));
        JS_FreeCString(ctx, url);
    }
    return JS_STEP_DONE;
}

static const JSTrampStepDef commit_def = {
    sizeof(CommitState), commit_step, NULL, 0, .visit = commit_visit,
    .algorithm = "HTML §7.4.2.2 \"Beginning navigation\" — a Document another agent builds, committed",
    .steps = COMMIT_STEPS,
    .host_steps = 1 /* minted only as a provision rendezvous's delivery */
};

void navigable_provision_declare(JSContext *ctx)
{
    g_commit_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &commit_def);
    CHECK(g_commit_stepid >= 0, "the provision delivery could not be registered with this runtime");
}

void navigable_provision_forget(void)
{
    g_commit_stepid = -1;   /* an index into the runtime's step table, which goes with it */
}

void navigable_provision_ask(JSContext *ctx, JSValueConst proxy, NavigableCommit commit, const char *op,
                             uint32_t incoming, const char *url, const Origin *origin, uint32_t navigation_id,
                             const char *handling)
{
    JSValue data[COMMIT_N], deliver;

    DCHECK(g_commit_stepid >= 0, "a provision was asked before navigable_init registered its delivery");
    DCHECK(window_proxy_is(proxy) && op != NULL && *op && url != NULL && *url && origin != NULL,
           "a provision was asked with no navigable, record, address or origin");
    DCHECK(!world_doc_hosted(incoming),
           "a provision was asked for a document this agent hosts — its name is minted here and never adopted");
    DCHECK(navigation_id != 0, "a provision was asked with no navigation ID — the load job carries one");
    data[COMMIT_PROXY] = JS_DupValue(ctx, proxy);
    data[COMMIT_KIND] = JS_NewUint32(ctx, (uint32_t)commit);
    data[COMMIT_INCOMING] = JS_NewUint32(ctx, incoming);
    data[COMMIT_URL] = JS_NewString(ctx, url);
    data[COMMIT_ORIGIN] = JS_NewUint32(ctx, origin_id(origin));
    data[COMMIT_NAVIGATION] = JS_NewUint32(ctx, navigation_id);
    data[COMMIT_HANDLING] = JS_NewString(ctx, handling);
    CHECK(!JS_IsException(data[COMMIT_URL]) && !JS_IsException(data[COMMIT_HANDLING]),
          "navigable_provision: OOM capturing the incoming Document's address");
    deliver = JS_NewStepClosure(ctx, g_commit_stepid, 1, COMMIT_N, data);
    CHECK(!JS_IsException(deliver), "navigable_provision: the provision's delivery could not be allocated");
    for (int i = 0; i < COMMIT_N; i++) JS_FreeValue(ctx, data[i]);
    /* The navigation's commit waits on the zone as §7.4.5's fetch does, so the agent runs on meanwhile. */
    engine_host_request_async(ctx, op, deliver);
    JS_FreeValue(ctx, deliver);
}

void navigable_nesting_of(JSContext *ctx, JSValueConst proxy, const Origin *origin, NavigableNesting *out)
{
    JSValue container, parent;
    JSContext *pctx;
    PermissionsPolicy *policy;

    if (window_proxy_is_top_level(proxy)) {
        out->top_level_url = strdup("-");
        out->parent = remote_object_encode(ctx, JS_UNDEFINED);
        out->container_policy = strdup(PERMISSIONS_POLICY_SERIALIZED_NO_CONTAINER);
        out->ancestor_origins = strdup(DOCUMENT_ANCESTOR_ORIGINS_SERIALIZED_NONE);
        out->frame_owner = css_frame_owner_margins_serialize(NULL);
    } else {
        DCHECK(!window_proxy_parent_is_peer(proxy),
               "a navigable whose container another instance holds was navigated into a peer: its nesting facts "
               "(Permissions Policy §9.5 for the new origin, HTML §3.1.3's list) are the container's instance's to "
               "compute; build the ask to that instance through the zone");
        container = window_proxy_container(ctx, proxy);
        DCHECK(JS_IsObject(container) && node_of(container) != NULL,
               "a nested navigable navigated into a peer has no container element — §7.3.1.6's destroy clears "
               "the link and ends its navigations, so a live one has its container");
        pctx = document_realm_of(node_of(container));
        DCHECK(pctx != NULL, "a nested navigable's container is in a document with no realm");
        parent = window_proxy_parent_navigable(ctx, proxy);
        policy = document_permissions_policy_for_container(container, origin);
        out->top_level_url = strdup(window_proxy_top_level_url(proxy));
        out->parent = remote_object_encode(pctx, parent);
        out->container_policy = permissions_policy_serialize(policy);
        out->ancestor_origins = document_ancestor_origins_for_child(pctx, container, origin);
        out->frame_owner = css_frame_owner_margins_serialize(lxb_dom_interface_element(node_of(container)));
        permissions_policy_free(policy);
        JS_FreeValue(ctx, parent);
        JS_FreeValue(ctx, container);
    }
    CHECK(out->top_level_url && out->parent && out->container_policy && out->ancestor_origins && out->frame_owner,
          "navigable_provision: OOM stating a navigable's nesting facts for the zone");
}

void navigable_nesting_free(NavigableNesting *n)
{
    free(n->top_level_url);
    free(n->parent);
    free(n->container_policy);
    free(n->ancestor_origins);
    free(n->frame_owner);
}

void navigable_container_free(NavigableContainer *c)
{
    free(c->self_origin);
    free(c->coep);
    free(c->coep_endpoint);
    free(c->coep_report_only);
    free(c->coep_report_only_endpoint);
    free(c->referrer_policy);
    free(c->policy);
    free(c->policy_report_only);
}
