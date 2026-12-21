/* See element_load_event.h. */
#include "core/html/element_load_event.h"

#include "check.h"
#include "quickjs-step.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/events/event.h"
#include "core/events/event_target.h"

/* The arguments are the element, the event's name and the load-event delay token. A task and not a call: the
   listeners are page code, which may not run inside the parse or the mutation that obtained the resource. */
#define LOAD_EVENT_ALGORITHM "HTML §4.2.4 \"The link element\" and §4.2.6 \"The style element\" — the queued fire of " \
                             "`load` or `error`"
#define LOAD_EVENT_STAGES(X) X(LET_FIRE, LOAD_EVENT_ALGORITHM)
enum { LOAD_EVENT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const load_event_task_steps[] = { LOAD_EVENT_STAGES(JS_STEP_STAGE_LABEL) NULL };
static int g_stepid = -1;

typedef struct {
    JSStepHdr   hdr;       /* first: the driver writes through it */
    uint8_t     fphase;    /* the dispatch's phase */
    uint8_t     started;
    JSValue     ev;        /* the event being dispatched (owned) */
    EventFireCb cb;        /* the dispatch's request */
} LoadEventTask;

static void load_event_task_visit(JSContext *ctx, void *stp, JSStepVisit *v)
{
    LoadEventTask *s = stp;
    int k;

    /* A new state is zeroed, and a zeroed JSValue is not JS_UNDEFINED, so nothing is owned before the first step. */
    if (!s->started) return;
    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
}

static int load_event_task_step(JSContext *ctx, void *stp, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    LoadEventTask *s = stp;
    JSValueConst element = step_arg(&s->hdr, 0);
    JSValueConst name = step_arg(&s->hdr, 1);
    int r;

    STEP_DISPATCH(LOAD_EVENT_STAGES, s->hdr.stage, s->hdr.def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(LET_FIRE);
        if (!s->started) {
            const char *type;
            int k;

            /* Every owned field is set before anything can fail or collect. */
            s->started = 1;
            s->fphase = 0;
            s->ev = JS_UNDEFINED;
            STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
            type = JS_ToCString(ctx, name);
            CHECK(type != NULL, "OOM reading a queued load event's name");
            s->ev = event_new(ctx, type, /*bubbles*/ false, /*cancelable*/ false);
            JS_FreeCString(ctx, type);
            if (JS_IsException(s->ev)) { s->ev = JS_UNDEFINED; return JS_STEP_ABRUPT; }
        }
        r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), element, s->ev, JS_UNDEFINED, cb_result,
                                  NULL, out_cb, out_argc);
        if (r > 0) return r;   /* parked in a listener */
        JS_FreeValue(ctx, s->ev);
        s->ev = JS_UNDEFINED;
        if (!JS_IsNull(step_arg(&s->hdr, 2)))
            document_load_event_delay_lower(ctx, JS_DupValue(ctx, step_arg(&s->hdr, 2)));
        if (r < 0) return JS_STEP_ABRUPT;
        return JS_STEP_DONE;
}

static const JSTrampStepDef load_event_task_def = {
    sizeof(LoadEventTask), load_event_task_step, NULL, 0,
    .visit = load_event_task_visit,
    .algorithm = LOAD_EVENT_ALGORITHM,
    .steps = load_event_task_steps,
    .host_steps = 1   /* only ever a queued task's callee */
};

void element_load_event_queue(JSContext *realm, JSValueConst el, const char *name, TaskSource src, bool delays)
{
    JSValue fn, argv[3];

    DCHECK(g_stepid >= 0 && node_of(el) != NULL, "a load event was queued for no element, or before its machine");
    /* Made in the realm of the element's document: a function runs in the realm that made it. */
    fn = JS_NewCFunction2(realm, NULL, "elementLoadEvent", 3, JS_CFUNC_step, g_stepid);
    argv[0] = JS_DupValue(realm, el);
    argv[1] = JS_NewString(realm, name);
    CHECK(!JS_IsException(fn) && !JS_IsException(argv[1]), "OOM queueing an element's load event");
    argv[2] = delays ? document_load_event_delay_raise(realm, node_of(el)) : JS_NULL;
    JS_EnqueueCallTask(realm, fn, 3, (JSValueConst *)argv, src);
    JS_FreeValue(realm, fn);
    for (int i = 0; i < 3; i++) JS_FreeValue(realm, argv[i]);
}

void element_load_event_init(JSContext *ctx)
{
    DCHECK(g_stepid < 0, "element_load_event_init ran twice — the machine is the agent's");
    g_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &load_event_task_def);
    CHECK(g_stepid >= 0, "an element's load event task could not be registered with this runtime");
}

void element_load_event_free(void) { g_stepid = -1; }
