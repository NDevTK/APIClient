/* HTML §6.10.1 Close requests: the close request steps, and the task its preamble queues to perform them. A
   step number is §6.10.1's. */
#include <stdbool.h>
#include <stdint.h>

#include "check.h"
#include "core/agent_state.h"   /* the step id the agent's release gives back */
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/events/event.h"
#include "core/fullscreen/fullscreen.h"
#include "core/html/close_request.h"
#include "core/html/close_watcher.h"

/* The steps' cursor. The calling machine's one stage hosts them; CRQ_WATCHERS is the phase that parks. */
enum { CRQ_START = 0, CRQ_WATCHERS, CRQ_DONE };

void close_request_run_init(CloseRequestRun *r)
{
    r->phase = CRQ_START;
    r->ev = JS_UNDEFINED;
    close_watcher_run_init(&r->cw);
}

void close_request_run_visit(JSContext *ctx, CloseRequestRun *r, JSStepVisit *v)
{
    v->val(ctx, &r->ev);
    close_watcher_run_visit(ctx, &r->cw, v);
}

int close_request_run(JSContext *ctx, JSStepHdr *hdr, CloseRequestRun *r, lxb_dom_node_t *document,
                      JSValue in, bool *palternative, JSValue **out_cb, int *out_argc)
{
    JSContext *dctx;
    int rc;

    DCHECK(document != NULL && document->type == LXB_DOM_NODE_TYPE_DOCUMENT,
           "HTML §6.10.1 Close requests' close request steps were run for something that is not a Document — "
           "its preamble targets a potential close request AT a Document, and step 7 asks that document's "
           "relevant global object for the Window whose close watcher manager decides the answer");
    /* The document's relevant global object, never the caller's. */
    dctx = document_realm_of(document);
    DCHECK(dctx != NULL,
           "HTML §6.10.1 Close requests' close request steps were run for a Document with no realm — the "
           "(document -> realm) answer is minted with the document and these steps run in the Window it names");

    if (r->phase == CRQ_START) {
        JSValue fs;

        JS_FreeValue(ctx, in);
        in = JS_UNDEFINED;

        /* Step 1. */
        fs = fullscreen_element(dctx, document);
        if (!JS_IsNull(fs)) {
            /* Step 1.1, then 1.2's return, which must not fall through to step 7. Nothing sets a fullscreen
               element yet (core/fullscreen/fullscreen.h's residual), so no page reaches this. */
            DFAIL("HTML §6.10.1 Close requests' close request steps reached step 1 with a non-null fullscreen "
                  "element — FULLSCREEN §2 Model's fully exit fullscreen is not built, and core/fullscreen/"
                  "fullscreen.h's first named residual is what names it and its unfullscreen-an-element and "
                  "run-the-fullscreen-steps prerequisites; build those, call it here, and set *palternative "
                  "false for HTML §6.10.1 Close requests' step 1.2, which is a bare Return");
        }
        JS_FreeValue(dctx, fs);

        /* Step 2 is optional and not taken: its example is a user agent that detects user frustration. */

        /* Steps 3 and 4: no relevant event, so `event` is null. See the header's residual. */

        r->ev = JS_NULL;

        /* Step 5. */
        if (!JS_IsNull(r->ev) && event_canceled(dctx, r->ev)) {
            r->phase = CRQ_DONE;
            *palternative = false;
            return 0;
        }

        /* Step 6 (§7.3.3 Fully active documents). */
        if (!document_fully_active(dctx)) {
            r->phase = CRQ_DONE;
            *palternative = false;
            return 0;
        }
        r->phase = CRQ_WATCHERS;
    }

    if (r->phase == CRQ_WATCHERS) {
        bool closed_something = false;

        /* Step 7, which runs the page's cancel and close handlers and forks on history-action activation (§6.4.1). */
        rc = close_watcher_process_run(dctx, hdr, &r->cw, in, &closed_something, out_cb, out_argc);
        if (rc) return rc;

        r->phase = CRQ_DONE;
        /* Step 8, and step 9: the interaction is still the caller's to interpret. */
        *palternative = !closed_something;
        return 0;
    }

    JS_FreeValue(ctx, in);
    DFAIL("HTML §6.10.1 Close requests' close request steps were re-entered after they had answered — the "
          "cursor is reset by whoever starts a new run of them");
    *palternative = false;
    return 0;
}

/* The queued task. It is a flow, since step 7 runs page code and forks. Nothing here notifies user activation:
   a back button fires no event, and §6.4.2 excludes the Escape keydown. */

/* The task's one stage: the steps keep their own cursor in the CloseRequestRun. Its completion value is step
   9's fact, which the solver reads. */
#define CRQF_STAGES(X)                                                                                        \
    X(CRQF_TASK, "HTML §6.10.1 Close requests' preamble — the global task queued on the user interaction "     \
                 "task source given document's relevant global object that performs the close request steps")
enum { CRQF_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const CRQF_STEPS[] = { CRQF_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct JSCloseRequestFlow {
    JSStepHdr       hdr;      /* first: the driver writes the def and the operand bounds through it */
    uint8_t         started;
    bool            alternative;   /* step 9's fact, which fini answers */
    CloseRequestRun rq;       /* the close request steps */
} JSCloseRequestFlow;

static void js_close_request_flow_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    close_request_run_visit(ctx, &((JSCloseRequestFlow *)st)->rq, v);
}

static JSValue js_close_request_flow_fini(JSContext *ctx, void *st, bool take_result)
{
    JSCloseRequestFlow *s = st;

    /* A task torn down inside a cancel action set that watcher's flag in its own flow's delta, so nothing is
       undone here. */
    return take_result ? JS_NewBool(ctx, s->alternative) : JS_UNDEFINED;
}

static int js_close_request_flow_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb,
                                      int *out_argc)
{
    JSCloseRequestFlow *s = st;
    lxb_dom_node_t *document;
    int r;

    DCHECK(s->hdr.stage == CRQF_TASK,
           "HTML §6.10.1 Close requests' queued task resumed into a stage it does not have — this machine is "
           "ONE task and delegates the whole of the nine steps to the request it holds, which keeps its own "
           "cursor");
    if (!s->started) {
        /* Placed before anything can fail, since the teardown releases what the visit names. */
        close_request_run_init(&s->rq);
        s->started = 1;
    }
    /* The target Document is the frame's argument, a wrapper: a raw node in this state would survive neither a
       fork nor a park. */
    document = node_of(step_arg(&s->hdr, 0));
    DCHECK(document != NULL,
           "HTML §6.10.1 Close requests' queued task was built over an argument that is not a node — the frame "
           "is minted with the target Document's own wrapper and nothing else can be at that position");
    r = close_request_run(ctx, &s->hdr, &s->rq, document, cb_result, &s->alternative, out_cb, out_argc);
    if (r)
        return r;   /* parked in a cancel or close action, or at the activation's fork */
    return JS_STEP_DONE;
}

static const JSTrampStepDef js_close_request_flow_def = {
    sizeof(JSCloseRequestFlow), js_close_request_flow_step, js_close_request_flow_fini, 0,
    .visit = js_close_request_flow_visit,
    .algorithm = "HTML §6.10.1 Close requests — the close request steps, as the task its preamble queues",
    .steps = CRQF_STEPS
};

/* The machine's step id, given back by core/platform.c's `close_request` row. */
static int g_close_request_stepid = -1;

void close_request_init(JSContext *ctx)
{
    DCHECK(g_close_request_stepid < 0, "close_request_init ran twice in one agent");
    g_close_request_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &js_close_request_flow_def);
    CHECK(g_close_request_stepid >= 0,
          "HTML §6.10.1 Close requests' task machine could not be registered with this runtime");
    agent_state_id("close_request", &g_close_request_stepid, "HTML §6.10.1's close request task machine");
}

void close_request_free(void) { agent_state_undo("close_request"); }

JSValue *close_request_flow(JSContext *ctx, lxb_dom_node_t *document)
{
    JSContext *dctx;
    JSValue fn, arg;
    JSValue *base;

    DCHECK(document != NULL && document->type == LXB_DOM_NODE_TYPE_DOCUMENT,
           "HTML §6.10.1 Close requests' task was queued for something that is not a Document — its preamble "
           "targets a potential close request AT a Document, and the task is queued on that document's "
           "relevant global object");
    dctx = document_realm_of(document);
    DCHECK(dctx != NULL,
           "HTML §6.10.1 Close requests' task was queued for a Document with no realm — the (document -> realm) "
           "answer is minted with the document and this task runs in the Window it names");
    DCHECK(g_close_request_stepid >= 0, "a close request was queued before close_request_init registered it");
    /* A C function runs in the realm it was made in, so the callee is made in the document's. */
    fn = JS_NewCFunction2(dctx, NULL, "closeRequestSteps", 1, JS_CFUNC_step, g_close_request_stepid);
    CHECK(!JS_IsException(fn), "HTML §6.10.1 Close requests' task callee could not be allocated");
    arg = node_wrap(dctx, document);
    CHECK(!JS_IsException(arg), "HTML §6.10.1 Close requests' target Document could not be wrapped");
    /* The result is taken: step 9's fact is the completion, and without it the solver would ask the same close
       request again. */
    base = JS_FlowNewCall(dctx, fn, JS_UNDEFINED, 1, (JSValueConst *)&arg, true);
    JS_FreeValue(dctx, arg);   /* the frame holds its own references */
    JS_FreeValue(dctx, fn);
    CHECK(base != NULL, "HTML §6.10.1 Close requests' task frame could not be allocated");
    return base;
}

bool close_request_would_act(lxb_dom_node_t *document)
{
    JSContext *dctx;
    JSValue fs;
    bool acts;

    DCHECK(document != NULL && document->type == LXB_DOM_NODE_TYPE_DOCUMENT,
           "whether a close request would act was asked of something that is not a Document");
    dctx = document_realm_of(document);
    DCHECK(dctx != NULL, "whether a close request would act was asked of a Document with no realm");
    fs = fullscreen_element(dctx, document);
    acts = !JS_IsNull(fs) || close_watcher_manager_acts(dctx);
    JS_FreeValue(dctx, fs);
    return acts;
}
