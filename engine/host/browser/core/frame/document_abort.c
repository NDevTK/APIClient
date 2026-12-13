/* HTML §7.5.11 "Aborting a document load" — see document_abort.h. */
#include "core/frame/document_abort.h"

#include "check.h"
#include "quickjs.h"
#include "core/dom/document.h"   /* step 4's load parser and the Document's flag */
#include "core/frame/window_proxy.h"
#include "core/html/document_open.h"   /* step 4's script-created parser */
#include "core/html/html_iframe.h"   /* a Document's document-tree child navigables */
#include "core/timing/task_source.h"
#include "solver/flow.h"
#include "solver/quantum.h"

void document_abort_visit(JSContext *ctx, DocumentAbortRun *a, JSStepVisit *v)
{
    int k;

    if (!a->begun) return;   /* the zeroed state owns nothing before abort a Document's first leg */
    v->val(ctx, &a->ev);
    STEP_CB_FOREACH(a->cb, k) v->val(ctx, &a->cb[k]);
}

int document_abort_run(JSContext *realm, uint32_t doc, DocumentAbortRun *a, JSValue in, JSValue **out_cb,
                       int *out_argc)
{
    if (!a->begun) {
        Flow *f = flow_running();
        int k;

        DCHECK(JS_IsUndefined(in), "§7.5.11 abort a Document's first leg was handed an answer it never asked for");
        a->ev = JS_UNDEFINED;
        STEP_CB_FOREACH(a->cb, k) a->cb[k] = JS_UNDEFINED;
        a->begun = 1;
        /* Step 1: "Assert: this is running as part of a task queued on document's relevant agent's event loop." */
        DCHECK(f != NULL && quantum_slice_open() && doc != 0,
               "§7.5.11 abort a Document ran outside a flow's task, or for the NONE document");
        /* Step 2. Step 2's "make document unsalvageable" and step 4.3's need no write: core/frame/document_lifecycle.c
           holds no salvageable field, since every reader of it is on a path where it is already false. */
        flow_abort_document_load(f, doc);
        /* Step 3 is WebDriver BiDi's, which this engine does not implement: no navigation ID is ever recorded. */
        /* Step 4. A Document whose navigable is unmaterialized has no parser, and an active parser is either the
           load's (its task performs abort a parser's steps 3 and 8 at its next fill) or §8.4.1's script-created
           one, aborted here. Both cannot stand at once: §8.4.1 step 5 refuses an open from a script the load's
           parser is running, and the load holds the agent between its fills. */
        if (realm == NULL) return 0;
        if (document_load_parser_standing(realm)) {
            DCHECK(!document_open_stream_standing(realm, document_object(realm)),
                   "§7.5.11 step 4 found a Document with both a load parser and a script-created parser standing");
        } else if (document_open_stream_standing(realm, document_object(realm))) {
            document_open_stream_abort(realm, document_object(realm), document_associated(realm));
        } else {
            return 0;
        }
    }
    DCHECK(realm != NULL, "§7.5.11 step 4's parser abort was resumed for a Document with no realm");
    return document_active_parser_abort_run(realm, &a->step, &a->fphase, STEP_CB(a->cb), &a->ev, in, out_cb,
                                            out_argc);   /* steps 4.1-4.2 */
}

/* The descendant navigables of `realm`'s Document whose active document this agent holds and has materialized,
   in tree order, as an Array (owned). An unmaterialized navigable's initial about:blank has run no code and has
   no child navigables, so it has nothing to abort. */
static JSValue descendants_held(JSContext *ctx, JSContext *realm)
{
    JSValue out = JS_NewArray(ctx), stack = JS_NewArray(ctx);
    uint32_t nout = 0, ntop = 0;
    int n, i;

    CHECK(!JS_IsException(out) && !JS_IsException(stack), "§7.5.11: OOM listing a document's descendant navigables");
    n = iframe_child_navigable_count(realm);
    for (i = n - 1; i >= 0; i--) JS_DefinePropertyValueUint32(ctx, stack, ntop++, iframe_child_navigable(realm, i),
                                                              JS_PROP_C_W_E);
    while (ntop > 0) {
        JSValue kid = JS_GetPropertyUint32(ctx, stack, --ntop);
        JSContext *kr;

        JS_DefinePropertyValueUint32(ctx, stack, ntop, JS_UNDEFINED, JS_PROP_C_W_E);
        if (!window_proxy_is(kid) || window_proxy_destroyed(kid) || !window_proxy_materialized(kid) ||
            window_proxy_is_remote(kid)) {
            JS_FreeValue(ctx, kid);
            continue;
        }
        kr = window_proxy_realm(ctx, kid);
        n = iframe_child_navigable_count(kr);
        for (i = n - 1; i >= 0; i--) JS_DefinePropertyValueUint32(ctx, stack, ntop++, iframe_child_navigable(kr, i),
                                                                  JS_PROP_C_W_E);
        JS_DefinePropertyValueUint32(ctx, out, nout++, kid, JS_PROP_C_W_E);   /* the list takes this reference */
    }
    JS_FreeValue(ctx, stack);
    return out;
}

/* The global task abort a document and its descendants step 3 queues for one descendant navigable: "Abort
   descendantNavigable's active document", read when the task runs. Step 3.2's salvageable propagation has no
   field to write, as above. The task is queued in the descendant's active window, so §7.5.10 step 5 drops it if
   that document is destroyed first. Its one argument is the descendant's WindowProxy. */
#define ABORT_KID_STAGES(X) \
    X(ABORT_KID, "HTML §7.5.11 abort a document and its descendants step 3.1")
enum { ABORT_KID_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const abort_kid_steps[] = { ABORT_KID_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;   /* first — the driver writes the def and the operand bounds through it */
    uint8_t started;
    DocumentAbortRun a;
} AbortKidRun;

static void abort_kid_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    document_abort_visit(ctx, &((AbortKidRun *)st)->a, v);
}

static int abort_kid_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    AbortKidRun *s = st;
    JSValueConst kid = step_arg(&s->hdr, 0);
    int r;

    STEP_DISPATCH(ABORT_KID_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(ABORT_KID);
        if (!s->started) {
            DCHECK(window_proxy_is(kid), "§7.5.11's descendant abort task was queued without the navigable it is for");
            if (window_proxy_destroyed(kid)) { JS_FreeValue(ctx, cb_result); return JS_STEP_DONE; }
            DCHECK(window_proxy_materialized(kid) && !window_proxy_is_remote(kid),
                   "§7.5.11's descendant abort task ran for a navigable whose active document this agent no longer "
                   "holds materialized, while the task queued in that document's window was not dropped with it");
            s->started = 1;
        }
        r = document_abort_run(window_proxy_realm(ctx, kid), window_proxy_doc(kid), &s->a, cb_result, out_cb,
                               out_argc);
        if (r > 0) return r;
        return r < 0 ? JS_STEP_ABRUPT : JS_STEP_DONE;
}

static const JSTrampStepDef abort_kid_def = {
    sizeof(AbortKidRun), abort_kid_step, NULL, 0,
    .visit = abort_kid_visit,
    .algorithm = "HTML §7.5.11 abort a document and its descendants step 3's task",
    .steps = abort_kid_steps,
    .host_steps = 1   /* minted only as a queued task's callee */
};

static int g_abort_kid_stepid = -1;

void document_abort_init_agent(JSContext *ctx)
{
    DCHECK(g_abort_kid_stepid < 0, "§7.5.11's descendant abort task was registered twice in one agent");
    g_abort_kid_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &abort_kid_def);
    CHECK(g_abort_kid_stepid >= 0, "§7.5.11's descendant abort task could not be registered with this runtime");
}

void document_abort_agent_free(void)
{
    g_abort_kid_stepid = -1;   /* an index into this runtime's step table, which goes with it */
}

int document_abort_and_descendants_run(JSContext *ctx, JSValueConst proxy, DocumentAbortRun *a, JSValue in,
                                       JSValue **out_cb, int *out_argc)
{
    JSContext *realm;

    DCHECK(window_proxy_is(proxy), "§7.5.11 abort a document and its descendants was given no navigable");
    /* Step 1 is document_abort_run's. A peer instance's active document is that instance's to abort.
       Named residual. Not covered: a navigable whose active document a peer instance holds. Next diff builds:
       the abort posted to that instance with the navigation. Absence shows as: a peer's outgoing document
       starting a program or receiving a reply after its navigable began a navigation here. */
    if (window_proxy_is_remote(proxy)) {
        DCHECK(JS_IsUndefined(in), "§7.5.11's descendant form was handed an answer for a peer's document");
        return 0;
    }
    if (!window_proxy_materialized(proxy)) return document_abort_run(NULL, window_proxy_doc(proxy), a, in, out_cb,
                                                                     out_argc);
    realm = window_proxy_realm(ctx, proxy);
    if (!a->queued) {
        JSValue kids, len;
        uint32_t n = 0, i;

        DCHECK(!window_proxy_destroyed(proxy),
               "§7.5.11 abort a document and its descendants was given a navigable with no active document");
        a->queued = 1;
        /* Steps 2 and 3, in tree order (the standard asks "in what order?"). */
        kids = descendants_held(ctx, realm);
        len = JS_GetPropertyStr(ctx, kids, "length");
        JS_ToUint32(ctx, &n, len);
        JS_FreeValue(ctx, len);
        DCHECK(g_abort_kid_stepid >= 0, "§7.5.11's descendant abort task was queued before it was registered");
        for (i = 0; i < n; i++) {
            JSValue kid = JS_GetPropertyUint32(ctx, kids, i);
            JSContext *kr = window_proxy_realm(ctx, kid);
            JSValue fn = JS_NewCFunction2(kr, NULL, "abortDescendant", 1, JS_CFUNC_step, g_abort_kid_stepid);

            CHECK(!JS_IsException(fn), "§7.5.11: OOM queueing a descendant navigable's abort task");
            JS_EnqueueCallTask(kr, fn, 1, (JSValueConst *)&kid, TASK_SOURCE_NAVIGATION_AND_TRAVERSAL);
            JS_FreeValue(kr, fn);
            JS_FreeValue(ctx, kid);
        }
        JS_FreeValue(ctx, kids);
    }
    return document_abort_run(realm, window_proxy_doc(proxy), a, in, out_cb, out_argc);   /* step 4 */
}
