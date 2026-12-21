/* The queued `toggle` event. See toggle_event_task.h. The task fires an event, whose listeners are the page's code,
   so it is a call-root flow. */
#include "check.h"
#include "core/html/toggle_event_task.h"

#include "core/agent_state.h"
#include "core/dom/node.h"
#include "core/events/event_target.h"
#include "core/html/toggle_event.h"
#include "quickjs-step.h"

/* The toggle task tracker's two fields, as internal slots written and cleared together: the old state of the pending
   event, and its task (a JSTaskHandle in a BigInt, which keeps all 64 bits). */
static const struct { const char *old_state, *task; } TRACKER_SLOT[TOGGLE_TASK_N] = {
    { "detailsToggleTaskTracker", "detailsToggleTaskTrackerTask" },
    { "popoverToggleTaskTracker", "popoverToggleTaskTrackerTask" },
};

static int g_task_stepid = -1;

typedef struct {
    JSStepHdr   hdr;
    uint8_t     fphase;   /* the fire request's phase */
    JSValue     ev;       /* owned */
    EventFireCb cb;
} ToggleTask;

#define TOGGLE_TASK_STAGES(X) \
    X(TT_ENTER, "HTML §4.11.1 details notification task steps / §6.12 queue a popover toggle event task step 2 " \
                "(the element task begins: set the tracker to null, create the ToggleEvent)") \
    X(TT_FIRE,  "HTML §4.11.1 / §6.12 step 2 (fire an event named toggle at the element)")
enum { TOGGLE_TASK_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const TOGGLE_TASK_STEPS[] = { TOGGLE_TASK_STAGES(JS_STEP_STAGE_LABEL) NULL };

static void tracker_clear(JSContext *ctx, lxb_dom_node_t *n, ToggleTaskTracker tracker)
{
    node_internal_slot_clear(ctx, n, TRACKER_SLOT[tracker].old_state);
    node_internal_slot_clear(ctx, n, TRACKER_SLOT[tracker].task);
}

/* Arguments: the element, the old state, the new state, the source, the tracker. */
static int toggle_task_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    ToggleTask *s = st;
    JSValueConst element = step_arg(&s->hdr, 0);

    if (s->hdr.stage == TT_ENTER) {
        const char *old_state, *new_state;
        int k;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->ev = JS_UNDEFINED;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        /* HTML sets the tracker to null after the fire. Chrome 159.0.8154.112 does it before, so a `toggle` listener
           that changes the state again gets a second event from the state this one reports ("open" to "closed"). */
        tracker_clear(ctx, node_of(element), (ToggleTaskTracker)JS_VALUE_GET_INT(step_arg(&s->hdr, 4)));
        old_state = JS_ToCString(ctx, step_arg(&s->hdr, 1));
        new_state = JS_ToCString(ctx, step_arg(&s->hdr, 2));
        CHECK(old_state && new_state, "a toggle task's states could not be read");
        s->ev = toggle_event_new(ctx, "toggle", old_state, new_state, step_arg(&s->hdr, 3), /*bubbles*/ false,
                                 /*cancelable*/ false);
        JS_FreeCString(ctx, old_state);
        JS_FreeCString(ctx, new_state);
        if (JS_IsException(s->ev)) {
            s->ev = JS_UNDEFINED;
            return JS_STEP_ABRUPT;
        }
        STEP_GOTO(s->hdr.stage, TT_FIRE, &s->fphase, NULL);
    }
    return event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), element, s->ev, JS_UNDEFINED, cb_result, NULL,
                                 out_cb, out_argc);
}

static void toggle_task_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    ToggleTask *s = st;
    int k;

    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
}

static const JSTrampStepDef toggle_task_def = {
    sizeof(ToggleTask), toggle_task_step, NULL, 0, .visit = toggle_task_visit,
    .algorithm = "HTML §4.11.1 the details toggle event task / §6.12 the popover toggle event task",
    .steps = TOGGLE_TASK_STEPS,
    .host_steps = 1   /* only a queued task's callee */
};

void toggle_event_task_queue(JSContext *ctx, JSValueConst element, ToggleTaskTracker tracker, const char *old_state,
                             const char *new_state, JSValueConst source)
{
    lxb_dom_node_t *n = node_of(element);
    JSValueConst argv[5];
    JSValue fn, ov, nv, task;
    JSTaskHandle handle;

    DCHECK(n != NULL && g_task_stepid >= 0, "a toggle task was queued at no element, or before its declaration");
    /* Step 1: a pending tracker's old state is kept, its task leaves the queue, and the tracker becomes null. A task
       that has run already cleared the tracker, so the removal finds the task. */
    ov = node_internal_slot(n, TRACKER_SLOT[tracker].old_state);
    if (JS_IsUninitialized(ov)) {
        ov = JS_NewString(ctx, old_state);
        CHECK(!JS_IsException(ov), "a toggle task's old state could not be allocated");
    } else {
        uint64_t h = 0;

        task = node_internal_slot(n, TRACKER_SLOT[tracker].task);
        DCHECK(JS_IsString(ov) && !JS_IsUninitialized(task), "a toggle task tracker held one of its two fields");
        JS_ToBigUint64(ctx, &h, task);
        JS_FreeValue(ctx, task);
        JS_RemoveQueuedTask(JS_GetRuntime(ctx), (JSTaskHandle)h);
        tracker_clear(ctx, n, tracker);
    }
    /* Step 2: "queue an element task given the DOM manipulation task source and element". The callee is made in this
       realm, whose document holds the element. */
    fn = JS_NewCFunction2(ctx, NULL, "toggleEventTask", 5, JS_CFUNC_step, g_task_stepid);
    nv = JS_NewString(ctx, new_state);
    CHECK(!JS_IsException(fn) && !JS_IsException(nv), "a toggle task could not be allocated");
    argv[0] = element;
    argv[1] = ov;
    argv[2] = nv;
    argv[3] = source;
    argv[4] = JS_NewInt32(ctx, tracker);
    handle = JS_EnqueueCallTask(ctx, fn, 5, argv, TASK_SOURCE_DOM_MANIPULATION);
    /* Step 3: the tracker's struct. */
    node_internal_slot_set(ctx, n, TRACKER_SLOT[tracker].old_state, ov);
    task = JS_NewBigUint64(ctx, (uint64_t)handle);
    node_internal_slot_set(ctx, n, TRACKER_SLOT[tracker].task, task);
    JS_FreeValue(ctx, task);
    JS_FreeValue(ctx, nv);
    JS_FreeValue(ctx, ov);
    JS_FreeValue(ctx, fn);
}

void toggle_event_task_declare(JSContext *ctx)
{
    DCHECK(g_task_stepid < 0, "the toggle event task was declared twice in one agent");
    g_task_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &toggle_task_def);
    CHECK(g_task_stepid >= 0, "the toggle event task's machine could not be registered with this runtime");
    agent_state_id("element", &g_task_stepid, "the toggle event task's machine (core/html/toggle_event_task.c)");
}

void toggle_event_task_free(void)
{
    agent_state_reached("element");
}
