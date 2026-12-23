/* A person's turn of a mouse wheel over a page, as Chrome 159.0.8154.112 performs it: the hit test at the point, a
 * trusted `wheel` event at its target, cancelable only where a listener on its path is not passive, then the scroll by
 * its delta unless a listener canceled it. A wheel turned with Shift held states its vertical delta in the event and
 * scrolls horizontally; one with Control held zooms in Chrome and scrolls nothing.
 * Named residual. Not covered: Control's zoom, and Blink's latching of a sequence of wheels to the box the first one
 * scrolled. Next diff builds: the latched box, held per flow and let go by a pointer move or 500 ms without a wheel.
 * Absence shows as: a wheel turned quickly over a list that reaches its end carrying on into the page. */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/idl_slots.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/events/event_target.h"
#include "core/events/wheel_event.h"
#include "core/events/ui_event.h"
#include "core/frame/viewport.h"
#include "core/input/input_hit_test.h"
#include "core/input/mouse_wheel_event_manager.h"
#include "core/input/person_scroll.h"
#include "core/input/scroll_manager.h"
#include "core/timing/event_loop.h"
#include "solver/act_record.h"
#include "solver/flow.h"

#define WHEEL_STAGES(X) \
    X(WHEEL_HIT,    "the wheel's hit test at its point (CSSOM View §5's \"a box in the viewport that would be a " \
                    "target for hit testing\")") \
    X(WHEEL_FIRE,   "Pointer Events 4 §12.3 wheel (dispatch at the element the pointer is over)") \
    X(WHEEL_SCROLL, "Pointer Events 4 §12.3 wheel, the default action (scroll the document)")
enum { WHEEL_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const WHEEL_STEPS[] = { WHEEL_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* The call's arguments: the wheel's point and deltas, the modifier bits, and a recorded wheel's target. */
enum { ARG_CLIENT_X, ARG_CLIENT_Y, ARG_SCREEN_X, ARG_SCREEN_Y, ARG_DELTA_X, ARG_DELTA_Y, ARG_MODIFIERS, ARG_TARGET,
       ARG_N };

typedef struct {
    JSStepHdr        hdr;            /* first: the driver writes the def and the operand bounds through it */
    uint8_t          fphase;         /* the outstanding fire's phase */
    bool             not_canceled;   /* the dispatch's answer */
    bool             started;        /* the state's values are initialized (the block starts zeroed) */
    JSValue          ev;             /* the event (owned), JS_UNDEFINED before it is built */
    EventFireCb      cb;
    JSValue          target;         /* the element the pointer is over (owned) */
    InputHitTest     hit;
    ScrollManagerRun scroll;
} WheelState;

static int g_wheel_stepid = -1;

static void wheel_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    WheelState *s = st;
    int k;

    v->val(ctx, &s->ev);
    v->val(ctx, &s->target);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
    input_hit_test_visit(ctx, &s->hit, v);
    scroll_manager_visit(ctx, &s->scroll, v);
}

static double wheel_arg(JSContext *ctx, WheelState *s, int i)
{
    double d = 0.0;

    CHECK(JS_ToFloat64(ctx, &d, step_arg(&s->hdr, i)) == 0, "mouse wheel event manager: a wheel's member is no number");
    return d;
}

static JSValue wheel_event(JSContext *ctx, WheelState *s, bool cancelable)
{
    JSContext *realm = document_active_realm_of(lxb_dom_interface_node(node_of(s->target)->owner_document));
    uint32_t modifiers = (uint32_t)wheel_arg(ctx, s, ARG_MODIFIERS);
    double dx = wheel_arg(ctx, s, ARG_DELTA_X), dy = wheel_arg(ctx, s, ARG_DELTA_Y);
    JSValue init, ev;

    DCHECK(realm != NULL, "a wheel's target is in a document that is no realm's active document");
    init = idl_slots_new(realm);
    CHECK(!JS_IsException(init), "mouse wheel event manager: OOM building a wheel's event dictionary");
    JS_SetPropertyStr(realm, init, "bubbles", JS_TRUE);
    JS_SetPropertyStr(realm, init, "cancelable", JS_NewBool(realm, cancelable));
    JS_SetPropertyStr(realm, init, "composed", JS_TRUE);
    JS_SetPropertyStr(realm, init, "view", JS_DupValue(realm, document_window_of(node_of(s->target))));
    JS_SetPropertyStr(realm, init, "detail", JS_NewInt32(realm, 0));
    JS_SetPropertyStr(realm, init, "clientX", JS_NewFloat64(realm, wheel_arg(ctx, s, ARG_CLIENT_X)));
    JS_SetPropertyStr(realm, init, "clientY", JS_NewFloat64(realm, wheel_arg(ctx, s, ARG_CLIENT_Y)));
    JS_SetPropertyStr(realm, init, "screenX", JS_NewFloat64(realm, wheel_arg(ctx, s, ARG_SCREEN_X)));
    JS_SetPropertyStr(realm, init, "screenY", JS_NewFloat64(realm, wheel_arg(ctx, s, ARG_SCREEN_Y)));
    JS_SetPropertyStr(realm, init, "button", JS_NewInt32(realm, 0));
    JS_SetPropertyStr(realm, init, "buttons", JS_NewInt32(realm, 0));
    ui_event_init_held(realm, init, modifiers);
    JS_SetPropertyStr(realm, init, "deltaX", JS_NewFloat64(realm, dx));
    JS_SetPropertyStr(realm, init, "deltaY", JS_NewFloat64(realm, dy));
    JS_SetPropertyStr(realm, init, "deltaMode", JS_NewUint32(realm, 0));   /* WheelEvent.DOM_DELTA_PIXEL */
    JS_SetPropertyStr(realm, init, "wheelDeltaX", JS_NewInt32(realm, (int32_t)-dx));
    JS_SetPropertyStr(realm, init, "wheelDeltaY", JS_NewInt32(realm, (int32_t)-dy));
    ev = wheel_event_new_trusted(realm, init);
    JS_FreeValue(realm, init);
    CHECK(!JS_IsException(ev), "mouse wheel event manager: OOM building a wheel event");
    return ev;
}

/* The person's act as its path records it, at the element the hit test found. */
static void wheel_record(JSContext *ctx, WheelState *s)
{
    char detail[256];

    snprintf(detail, sizeof detail,
             "{\"clientX\":%.17g,\"clientY\":%.17g,\"screenX\":%.17g,\"screenY\":%.17g,\"deltaX\":%.17g,"
             "\"deltaY\":%.17g,\"modifiers\":%u}",
             wheel_arg(ctx, s, ARG_CLIENT_X), wheel_arg(ctx, s, ARG_CLIENT_Y), wheel_arg(ctx, s, ARG_SCREEN_X),
             wheel_arg(ctx, s, ARG_SCREEN_Y), wheel_arg(ctx, s, ARG_DELTA_X), wheel_arg(ctx, s, ARG_DELTA_Y),
             (unsigned)wheel_arg(ctx, s, ARG_MODIFIERS));
    act_record(flow_running(), ctx, "person", "wheel", lxb_dom_interface_element(node_of(s->target)), NULL, detail);
}

static int wheel_run(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    WheelState *s = st;
    JSValue in = cb_result;
    int r, k;

    if (!s->started) {
        s->started = true;
        s->ev = JS_UNDEFINED;
        s->target = JS_DupValue(ctx, step_arg(&s->hdr, ARG_TARGET));
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        if (!JS_IsUndefined(s->target)) s->hdr.stage = WHEEL_FIRE;
    }
    /* Input reaches a navigable's active document only. */
    if (s->fphase == 0 && JS_IsUndefined(s->ev) && s->scroll.job == NULL && !document_fully_active(ctx)) {
        JS_FreeValue(ctx, in);
        return JS_STEP_DONE;
    }
    if (s->hdr.stage == WHEEL_HIT) {
        r = input_hit_test_run(ctx, &s->hdr, &s->hit, wheel_arg(ctx, s, ARG_CLIENT_X), wheel_arg(ctx, s, ARG_CLIENT_Y),
                               &s->target);
        if (r || JS_IsNull(s->target)) {
            JS_FreeValue(ctx, in);
            return r ? r : JS_STEP_DONE;   /* a document with no root element is scrolled nowhere */
        }
        wheel_record(ctx, s);
        STEP_GOTO(s->hdr.stage, WHEEL_FIRE, &s->fphase, NULL);
    }
    if (s->hdr.stage == WHEEL_FIRE) {
        JSValue v = in;
        uint32_t modifiers = (uint32_t)wheel_arg(ctx, s, ARG_MODIFIERS);
        double dx = wheel_arg(ctx, s, ARG_DELTA_X), dy = wheel_arg(ctx, s, ARG_DELTA_Y);

        if (JS_IsUndefined(s->ev)) {
            s->ev = wheel_event(ctx, s, true);
            if (!event_target_path_blocks(ctx, s->target, s->ev, "wheel") &&
                !event_target_path_blocks(ctx, s->target, s->ev, "mousewheel")) {
                JS_FreeValue(ctx, s->ev);
                s->ev = wheel_event(ctx, s, false);
            }
        }
        in = JS_UNDEFINED;
        r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), s->target, s->ev, JS_UNDEFINED, v,
                                  &s->not_canceled, out_cb, out_argc);
        if (r > 0) return r;
        JS_FreeValue(ctx, s->ev);
        s->ev = JS_UNDEFINED;
        if (!s->not_canceled || (modifiers & ENGINE_KEY_CONTROL) || !document_fully_active(ctx)) return JS_STEP_DONE;
        if ((modifiers & ENGINE_KEY_SHIFT) && dx == 0.0) {
            dx = dy;
            dy = 0.0;
        }
        scroll_manager_begin(&s->scroll, lxb_dom_interface_element(node_of(s->target)), SCROLL_BY_PIXEL, dx, dy);
        STEP_GOTO(s->hdr.stage, WHEEL_SCROLL, &s->fphase, NULL);
    }
    DCHECK(s->hdr.stage == WHEEL_SCROLL, "a person's wheel resumed at a stage WHEEL_STAGES does not name");
    JS_FreeValue(ctx, in);
    r = scroll_manager_run(ctx, &s->hdr, &s->scroll);
    return r ? r : JS_STEP_DONE;
}

/* A wheel re-executed from its record is none the window handed over, so it is not counted among those. */
static int wheel_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    WheelState *s = st;
    int r = wheel_run(ctx, st, cb_result, out_cb, out_argc);

    if (r != JS_STEP_DONE) return r;
    event_loop_input_turn(ctx, false);
    if (JS_IsUndefined(step_arg(&s->hdr, ARG_TARGET))) person_scroll_wheel_done(ctx);
    return r;
}

static const JSTrampStepDef wheel_def = {
    sizeof(WheelState), wheel_step, NULL, 0, .visit = wheel_visit,   /* its completion is undefined */
    .algorithm = "the person's wheel: Pointer Events 4 §12.3 wheel and its scroll",
    .steps = WHEEL_STEPS,
    .host_steps = 1   /* minted only by mouse_wheel_event_manager_flow, never reachable from page code */
};

void mouse_wheel_event_manager_init(JSContext *ctx)
{
    DCHECK(g_wheel_stepid < 0, "mouse_wheel_event_manager_init ran twice in one agent");
    g_wheel_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &wheel_def);
    CHECK(g_wheel_stepid >= 0, "no step id for the person's wheel");
    agent_state_id("event", &g_wheel_stepid, "the person's wheel machine (core/input/mouse_wheel_event_manager.c)");
}

void mouse_wheel_event_manager_free(void)
{
    DCHECK(g_wheel_stepid >= 0, "the person's wheel was released in an agent that never declared it");
    g_wheel_stepid = -1;
}

JSValue *mouse_wheel_event_manager_flow(JSContext *ctx, const EngineWheel *w, JSValueConst target)
{
    JSValue fn, argv[ARG_N];
    JSValue *base;
    int i;

    DCHECK(g_wheel_stepid >= 0, "the person turned a wheel before mouse_wheel_event_manager_init declared the machine");
    DCHECKF(!JS_IsUndefined(target) || (viewport_exists(ctx) && w->client_x >= 0.0 && w->client_y >= 0.0 &&
                                        w->client_x <= viewport_width(ctx) && w->client_y <= viewport_height(ctx)),
            "the person turned a wheel at (%g, %g), outside the viewport the window presents", w->client_x, w->client_y);
    fn = JS_NewCFunction2(ctx, NULL, "personWheel", ARG_N, JS_CFUNC_step, g_wheel_stepid);
    CHECK(!JS_IsException(fn), "the person's wheel function could not be allocated");
    argv[ARG_CLIENT_X] = JS_NewFloat64(ctx, w->client_x);
    argv[ARG_CLIENT_Y] = JS_NewFloat64(ctx, w->client_y);
    argv[ARG_SCREEN_X] = JS_NewFloat64(ctx, w->screen_x);
    argv[ARG_SCREEN_Y] = JS_NewFloat64(ctx, w->screen_y);
    argv[ARG_DELTA_X] = JS_NewFloat64(ctx, w->delta_x);
    argv[ARG_DELTA_Y] = JS_NewFloat64(ctx, w->delta_y);
    argv[ARG_MODIFIERS] = JS_NewUint32(ctx, w->modifiers);
    argv[ARG_TARGET] = JS_DupValue(ctx, target);
    base = JS_FlowNewCall(ctx, fn, JS_UNDEFINED, ARG_N, (JSValueConst *)argv, false);
    JS_FreeValue(ctx, fn);
    for (i = 0; i < ARG_N; i++) JS_FreeValue(ctx, argv[i]);
    CHECK(base != NULL, "the person's wheel frame could not be allocated");
    return base;
}
