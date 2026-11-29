/* A person's click with a mouse's primary button, as the trusted input events Chrome 155 fires for it.
 *
 * Pointer Events (Editor's Draft) "handle native mouse down": maybe send pointerdown, dispatch mousedown, and run
 * the focusing steps (HTML §6.6.4 Processing model) at a click focusable target when the dispatch was not
 * canceled; "handle native mouse up": maybe send pointerup, dispatch mouseup; "handle native mouse click" right
 * after it: "send click event", a PointerEvent named click whose dispatch runs the target's activation behaviour
 * (DOM §2.9 Dispatching events step 12). "Mapping for devices that support hover" decides the compatibility mouse
 * events: a canceled pointerdown sets the PREVENT MOUSE EVENT flag, which suppresses mousedown and mouseup, and
 * pointerup clears it. HTML §6.4.2 Processing model performs the activation notification steps before
 * dispatching each activation triggering input event, which for a mouse are pointerdown and mousedown.
 * The members are what Chrome for Testing 155.0.8059.84 gave for a CDP Input.dispatchMouseEvent click
 * (mouseMoved, mousePressed, mouseReleased, left button, clickCount 1): pointerId 1, pointerType "mouse",
 * width and height 1, isPrimary true except on click (false); button 0; buttons 1 on pointerdown and mousedown
 * and 0 after; detail 0 on pointerdown and pointerup and 1 on mousedown, mouseup and click; every event bubbles,
 * is cancelable and composed. pressure is Pointer Events' own value for hardware without pressure (0.5 in the
 * active buttons state, else 0), since CDP's default force of 0 is the harness's input, not a mouse's.
 * Named residual. Not covered: the press and the release as two tasks with other tasks between them, the
 * pointer's move onto the target before the press (pointerover, pointerenter, mouseover, mouseenter, pointermove,
 * mousemove), a hit test at each event, and coordinates (clientX and the rest are 0, where a click reports the
 * point in the target's box). Next diff builds: the press and the release as two acts at successive task
 * boundaries, the move as the press's first events, and the point from the target's layout box. Absence shows
 * as: a listener reading a click's coordinates, or a hover listener's effect, reaching a value no person's click
 * gives it, or a task queued by a pointerdown listener running after the click it precedes in Chrome. */
#include <stdbool.h>
#include <stdint.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/idl_slots.h"
#include "core/dom/document.h"
#include "core/events/event_target.h"
#include "core/events/mouse_event.h"
#include "core/events/pointer_event.h"
#include "core/html/focus.h"
#include "core/html/user_activation.h"
#include "core/input/mouse_event_manager.h"
#include "core/layout/layout_job.h"

#define CLICK_STAGES(X) \
    X(CLICK_POINTERDOWN, "Pointer Events handle native mouse down (maybe send pointerdown, after HTML §6.4.2's " \
                         "activation notification)") \
    X(CLICK_MOUSEDOWN,   "Pointer Events handle native mouse down (dispatch mousedown unless PREVENT MOUSE " \
                         "EVENT is set, after HTML §6.4.2's activation notification)") \
    X(CLICK_FOCUS,       "Pointer Events handle native mouse down (run HTML §6.6.4's focusing steps at a click " \
                         "focusable target)") \
    X(CLICK_POINTERUP,   "Pointer Events handle native mouse up (maybe send pointerup)") \
    X(CLICK_MOUSEUP,     "Pointer Events handle native mouse up (dispatch mouseup unless PREVENT MOUSE EVENT is " \
                         "set)") \
    X(CLICK_CLICK,       "Pointer Events handle native mouse click (send click event; DOM §2.9 runs the " \
                         "activation behaviour)")
enum { CLICK_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const CLICK_STEPS[] = { CLICK_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr   hdr;            /* first: the driver writes the def and the operand bounds through it */
    uint8_t     fphase;         /* the outstanding fire or focus request's phase */
    bool        not_canceled;   /* the last dispatch's answer */
    bool        prevent_mouse;  /* Pointer Events' PREVENT MOUSE EVENT flag for the "mouse" pointerType */
    bool        focus;          /* mousedown's result: whether the focusing steps run */
    bool        started;        /* the state's values are initialized (the block starts zeroed) */
    JSValue     ev;             /* the event of the stage's dispatch (owned), JS_UNDEFINED before it is built */
    EventFireCb cb;             /* the request buffer, wide enough for a fire and for the focusing steps */
} ClickState;

static int g_click_stepid = -1;

static void click_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    ClickState *s = st;
    int k;

    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
}

/* The converted init dictionary every event of the click shares: bubbles, cancelable, composed and the view. */
static JSValue click_init(JSContext *ctx, JSValueConst view, int buttons, int detail)
{
    JSValue init = idl_slots_new(ctx);

    CHECK(!JS_IsException(init), "mouse event manager: OOM building a click's event dictionary");
    JS_SetPropertyStr(ctx, init, "bubbles", JS_TRUE);
    JS_SetPropertyStr(ctx, init, "cancelable", JS_TRUE);
    JS_SetPropertyStr(ctx, init, "composed", JS_TRUE);
    JS_SetPropertyStr(ctx, init, "view", JS_DupValue(ctx, view));
    JS_SetPropertyStr(ctx, init, "detail", JS_NewInt32(ctx, detail));
    JS_SetPropertyStr(ctx, init, "button", JS_NewInt32(ctx, 0));
    JS_SetPropertyStr(ctx, init, "buttons", JS_NewInt32(ctx, buttons));
    return init;
}

static JSValue click_pointer_event(JSContext *ctx, const char *type, JSValueConst view, int buttons, int detail,
                                   bool primary)
{
    JSValue init = click_init(ctx, view, buttons, detail), ev;
    JSValue pt = JS_NewString(ctx, "mouse");

    CHECK(!JS_IsException(pt), "mouse event manager: OOM naming a pointer type");
    JS_SetPropertyStr(ctx, init, "pointerId", JS_NewInt32(ctx, 1));
    JS_SetPropertyStr(ctx, init, "width", JS_NewFloat64(ctx, 1));
    JS_SetPropertyStr(ctx, init, "height", JS_NewFloat64(ctx, 1));
    JS_SetPropertyStr(ctx, init, "pressure", JS_NewFloat64(ctx, buttons ? 0.5 : 0));
    JS_SetPropertyStr(ctx, init, "pointerType", pt);
    JS_SetPropertyStr(ctx, init, "isPrimary", JS_NewBool(ctx, primary));
    ev = pointer_event_new_trusted(ctx, type, init);
    JS_FreeValue(ctx, init);
    CHECK(!JS_IsException(ev), "mouse event manager: OOM building a click's pointer event");
    return ev;
}

static JSValue click_mouse_event(JSContext *ctx, const char *type, JSValueConst view, int buttons)
{
    JSValue init = click_init(ctx, view, buttons, 1), t = JS_NewString(ctx, type), ev;

    CHECK(!JS_IsException(t), "mouse event manager: OOM naming a mouse event");
    ev = mouse_event_new_derived(ctx, mouse_event_proto(ctx), t, init, /*trusted*/ true);
    JS_FreeValue(ctx, t);
    JS_FreeValue(ctx, init);
    CHECK(!JS_IsException(ev), "mouse event manager: OOM building a click's mouse event");
    return ev;
}

/* Dispatches the stage's event at `target`: a request while the listeners run, then 0 with s->not_canceled set
   and the event released. `*in` is the answer the entry carried, handed to the first request only. */
static int click_fire(JSContext *ctx, ClickState *s, JSValueConst target, JSValue *in, JSValue **out_cb,
                      int *out_argc)
{
    JSValue v = *in;
    int r;

    *in = JS_UNDEFINED;
    r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), target, s->ev, JS_UNDEFINED, v, &s->not_canceled,
                              out_cb, out_argc);
    if (r > 0) return r;
    JS_FreeValue(ctx, s->ev);
    s->ev = JS_UNDEFINED;
    return 0;
}

static int click_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    ClickState *s = st;
    JSValueConst target = step_arg(&s->hdr, 0), view = step_arg(&s->hdr, 1);
    JSValue in = cb_result;
    int r;
    int k;

    DCHECK(JS_IsObject(target) && (JS_IsNull(view) || JS_IsObject(view)),
           "a person's click was performed at no element, or with a view that is neither a Window nor null");
    /* Input reaches a navigable's active document only: a listener that navigated or detached the document ends
       the click there, as a browser routes the rest of the press to whatever document is active then. */
    if (!s->started) {
        s->started = true;
        s->ev = JS_UNDEFINED;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
    }
    if (s->fphase == 0 && JS_IsUndefined(s->ev) && !document_fully_active(ctx)) {
        JS_FreeValue(ctx, in);
        return JS_STEP_DONE;
    }
    if (s->hdr.stage == CLICK_POINTERDOWN) {
        if (JS_IsUndefined(s->ev)) {
            user_activation_notify(ctx);   /* pointerdown with pointerType "mouse" triggers activation */
            s->ev = click_pointer_event(ctx, "pointerdown", view, 1, 0, true);
        }
        if ((r = click_fire(ctx, s, target, &in, out_cb, out_argc))) return r;
        s->prevent_mouse = !s->not_canceled;
        STEP_GOTO(s->hdr.stage, CLICK_MOUSEDOWN, &s->fphase, NULL);
        if (!document_fully_active(ctx)) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
    }
    if (s->hdr.stage == CLICK_MOUSEDOWN) {
        if (s->prevent_mouse) {
            s->focus = true;   /* no mousedown was dispatched, so none was canceled */
        } else {
            if (JS_IsUndefined(s->ev)) {
                user_activation_notify(ctx);   /* mousedown triggers activation */
                s->ev = click_mouse_event(ctx, "mousedown", view, 1);
            }
            if ((r = click_fire(ctx, s, target, &in, out_cb, out_argc))) return r;
            s->focus = s->not_canceled;
        }
        STEP_GOTO(s->hdr.stage, CLICK_FOCUS, &s->fphase, NULL);
        if (!document_fully_active(ctx)) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
    }
    if (s->hdr.stage == CLICK_FOCUS) {
        if (s->focus && s->fphase == 0) {
            /* HTML §6.6 Focus: "User agents should consider focusable areas with non-null tabindex values to be
               click focusable"; Chrome 155 focused a button on the measured click, so every focusable area is. */
            LayoutJob *job = layout_job_new();
            bool focusable;

            layout_job_enter(job);
            focusable = focus_focusable_area_exists(ctx, target);
            layout_job_leave(job);
            layout_job_free(job);
            s->focus = focusable;
        }
        if (s->focus) {
            JSValue v = in;

            in = JS_UNDEFINED;
            r = focus_element_run(ctx, target, &s->fphase, STEP_CB(s->cb), v, out_cb, out_argc);
            if (r > 0) return r;
            DCHECK(r == 0, "HTML §6.6.4's focusing steps answered a click with neither a park nor a completion");
        }
        STEP_GOTO(s->hdr.stage, CLICK_POINTERUP, &s->fphase, NULL);
        if (!document_fully_active(ctx)) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
    }
    if (s->hdr.stage == CLICK_POINTERUP) {
        if (JS_IsUndefined(s->ev)) s->ev = click_pointer_event(ctx, "pointerup", view, 0, 0, true);
        if ((r = click_fire(ctx, s, target, &in, out_cb, out_argc))) return r;
        STEP_GOTO(s->hdr.stage, CLICK_MOUSEUP, &s->fphase, NULL);
        if (!document_fully_active(ctx)) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
    }
    if (s->hdr.stage == CLICK_MOUSEUP) {
        if (!s->prevent_mouse) {
            if (JS_IsUndefined(s->ev)) s->ev = click_mouse_event(ctx, "mouseup", view, 0);
            if ((r = click_fire(ctx, s, target, &in, out_cb, out_argc))) return r;
        }
        s->prevent_mouse = false;   /* pointerup clears the flag */
        STEP_GOTO(s->hdr.stage, CLICK_CLICK, &s->fphase, NULL);
        if (!document_fully_active(ctx)) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
    }
    DCHECK(s->hdr.stage == CLICK_CLICK, "a person's click resumed at a stage CLICK_STAGES does not name");
    if (JS_IsUndefined(s->ev)) s->ev = click_pointer_event(ctx, "click", view, 0, 1, false);
    if ((r = click_fire(ctx, s, target, &in, out_cb, out_argc))) return r;
    JS_FreeValue(ctx, in);
    return JS_STEP_DONE;
}

static const JSTrampStepDef click_def = {
    sizeof(ClickState), click_step, NULL, 0, .visit = click_visit,   /* its completion is undefined */
    .algorithm = "Pointer Events handle native mouse down, handle native mouse up and handle native mouse click",
    .steps = CLICK_STEPS,
    .host_steps = 1   /* minted only by mouse_event_manager_click_new, never reachable from page code */
};

void mouse_event_manager_init(JSContext *ctx)
{
    DCHECK(g_click_stepid < 0, "mouse_event_manager_init ran twice in one agent");
    g_click_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &click_def);
    CHECK(g_click_stepid >= 0, "no step id for a person's click");
    agent_state_id("event", &g_click_stepid, "a person's click machine (core/input/mouse_event_manager.c)");
}

void mouse_event_manager_free(void)
{
    DCHECK(g_click_stepid >= 0, "a person's click was released in an agent that never declared it");
    g_click_stepid = -1;   /* the event row's release puts its slots back by hand, as event.c's own do */
}

JSValue mouse_event_manager_click_new(JSContext *ctx)
{
    JSValue fn;

    DCHECK(g_click_stepid >= 0, "a person's click was performed before mouse_event_manager_init declared it");
    fn = JS_NewCFunction2(ctx, NULL, "click", 2, JS_CFUNC_step, g_click_stepid);
    CHECK(!JS_IsException(fn), "a person's click function could not be allocated");
    return fn;
}
