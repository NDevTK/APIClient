/* A person's primary-button click, as the trusted events Chrome 155 fires: Pointer Events' "handle native mouse
 * down" (pointerdown, mousedown, then HTML §6.6.4's focusing steps unless canceled), "handle native mouse up"
 * (pointerup, mouseup) and "send click event" (a PointerEvent click whose DOM §2.9 step 12 runs activation
 * behaviour). A canceled pointerdown sets PREVENT MOUSE EVENT ("Mapping for devices that support hover"), which
 * suppresses mousedown and mouseup; HTML §6.4.2 notifies activation before pointerdown and before mousedown.
 * Members as Chrome for Testing 155.0.8059.84 gave them for a CDP click: pointerId 1, pointerType "mouse", width
 * and height 1, isPrimary true except on click; button 0; buttons 1 on the presses, else 0; detail 1 on
 * mousedown, mouseup and click, else 0; all bubble, cancel and compose. pressure is Pointer Events' 0.5 while
 * a button is down, else 0 (CDP's force of 0 is the harness's, not a mouse's).
 * Named residual. Not covered: press and release as two tasks, the move onto the target and off it, a capture's
 * included (over, out, enter, leave and move events), a hit test per event, and a listener act's coordinates (all
 * 0). Next diff builds: press and release as acts at successive task boundaries, the move as the press's first
 * events, and a listener act's point from its target's layout box. Absence shows as: a coordinate or hover
 * listener reaching a value no person's click gives it, or a task a pointerdown listener queued running after the
 * click it precedes in Chrome. */
#include <stdbool.h>
#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/idl_slots.h"
#include "core/dom/document.h"
#include "core/dom/flat_tree.h"
#include "core/dom/node.h"
#include "core/events/event_target.h"
#include "core/events/mouse_event.h"
#include "core/events/pointer_capture.h"
#include "core/events/pointer_event.h"
#include "core/html/focus.h"
#include "core/html/popover_light_dismiss.h"
#include "core/html/user_activation.h"
#include "core/input/mouse_event_manager.h"
#include "core/input/mouse_pointer.h"
#include "core/frame/viewport.h"
#include "core/layout/hit_test.h"
#include "core/layout/layout_job.h"
#include "solver/act_record.h"
#include "solver/flow.h"
#include "solver/rest_unit.h"

#define CLICK_STAGES(X) \
    X(CLICK_HIT,         "the person's click's hit test at its point (CSSOM View §5's \"a box in the viewport " \
                         "that would be a target for hit testing\", one resting drive per activation)") \
    X(CLICK_POINTERDOWN, "Pointer Events handle native mouse down (maybe send pointerdown, after HTML §6.4.2's " \
                         "activation notification)") \
    X(CLICK_MOUSEDOWN,   "Pointer Events handle native mouse down (dispatch mousedown unless PREVENT MOUSE " \
                         "EVENT is set, after HTML §6.4.2's activation notification)") \
    X(CLICK_FOCUS,       "Pointer Events handle native mouse down (run HTML §6.6.4's focusing steps at a click " \
                         "focusable target, else at its document's viewport)") \
    X(CLICK_CAPTURE,     "Pointer Events process pending pointer capture before pointerup (fire " \
                         "gotpointercapture)") \
    X(CLICK_POINTERUP,   "Pointer Events handle native mouse up (maybe send pointerup)") \
    X(CLICK_MOUSEUP,     "Pointer Events handle native mouse up (dispatch mouseup unless PREVENT MOUSE EVENT is " \
                         "set)") \
    X(CLICK_UNCAPTURE,   "Pointer Events implicit release of pointer capture (clear the pending override, then " \
                         "process pending pointer capture: fire lostpointercapture)") \
    X(CLICK_DISMISS,     "HTML §6.12.2 light dismiss open popovers for the release (hide popovers until)") \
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
    bool        viewport;       /* they run for the target's document's viewport, no ancestor being an area */
    bool        started;        /* the state's values are initialized (the block starts zeroed) */
    JSValue     ev;             /* the event of the stage's dispatch (owned), JS_UNDEFINED before it is built */
    EventFireCb cb;             /* the request buffer, wide enough for a fire and for the focusing steps */
    JSValue     target, view;   /* the element the pointer is over and its node document's Window (owned) */
    JSValue     to;             /* the element of the stage's event, which a capture or a removal makes another (owned) */
    JSValue     captured;       /* the element that held the capture as mouseup ended, or null (owned) */
    PointerCaptureRun capture;
    double      client_x, client_y, screen_x, screen_y;   /* the point every event carries, in CSS pixels */
    LayoutJob  *job;            /* the hit test's, owned through layout_job_step_ops; NULL outside CLICK_HIT */
    PopoverHideUntilRun *dismiss;   /* the light dismiss in flight; NULL outside CLICK_DISMISS */
    HitTest     hit;            /* the hit test's walk; its nodes are the running flow's, shared by address */
} ClickState;

static int g_click_stepid = -1, g_person_click_stepid = -1;

const lxb_char_t *mouse_event_manager_intent(lxb_dom_element_t *target, size_t *len)
{
    lxb_dom_node_t *n;

    for (n = lxb_dom_interface_node(target); n != NULL; n = n->parent) {
        const lxb_char_t *v;

        if (n->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
        v = lxb_dom_element_get_attribute(lxb_dom_interface_element(n), (const lxb_char_t *)"data-intent", 11, len);
        if (v != NULL) return v;
    }
    *len = 0;
    return NULL;
}

static void click_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    ClickState *s = st;
    int k;

    v->val(ctx, &s->ev);
    v->val(ctx, &s->target);
    v->val(ctx, &s->view);
    v->val(ctx, &s->to);
    v->val(ctx, &s->captured);
    pointer_capture_run_visit(ctx, &s->capture, v);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
    v->tree(ctx, (void **)&s->job, NULL, 0, &layout_job_step_ops);
    popover_hide_popovers_until_visit(ctx, &s->dismiss, v);
}

/* The converted init dictionary every event of the click shares: bubbles, cancelable, composed, the view and the
   point. */
static JSValue click_init(JSContext *ctx, const ClickState *s, int buttons, int detail)
{
    JSValue init = idl_slots_new(ctx);
    JSValueConst view = s->view;

    CHECK(!JS_IsException(init), "mouse event manager: OOM building a click's event dictionary");
    JS_SetPropertyStr(ctx, init, "screenX", JS_NewFloat64(ctx, s->screen_x));
    JS_SetPropertyStr(ctx, init, "screenY", JS_NewFloat64(ctx, s->screen_y));
    JS_SetPropertyStr(ctx, init, "clientX", JS_NewFloat64(ctx, s->client_x));
    JS_SetPropertyStr(ctx, init, "clientY", JS_NewFloat64(ctx, s->client_y));
    JS_SetPropertyStr(ctx, init, "bubbles", JS_TRUE);
    JS_SetPropertyStr(ctx, init, "cancelable", JS_TRUE);
    JS_SetPropertyStr(ctx, init, "composed", JS_TRUE);
    JS_SetPropertyStr(ctx, init, "view", JS_DupValue(ctx, view));
    JS_SetPropertyStr(ctx, init, "detail", JS_NewInt32(ctx, detail));
    JS_SetPropertyStr(ctx, init, "button", JS_NewInt32(ctx, 0));
    JS_SetPropertyStr(ctx, init, "buttons", JS_NewInt32(ctx, buttons));
    return init;
}

static JSValue click_pointer_event(JSContext *ctx, const ClickState *s, const char *type, int buttons, int detail,
                                   bool primary, bool cancelable)
{
    JSValue init = click_init(ctx, s, buttons, detail), ev;
    JSValue pt = JS_NewString(ctx, "mouse");

    CHECK(!JS_IsException(pt), "mouse event manager: OOM naming a pointer type");
    JS_SetPropertyStr(ctx, init, "cancelable", JS_NewBool(ctx, cancelable));
    JS_SetPropertyStr(ctx, init, "pointerId", JS_NewInt32(ctx, MOUSE_POINTER_ID));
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

static JSValue click_mouse_event(JSContext *ctx, const ClickState *s, const char *type, int buttons)
{
    JSValue init = click_init(ctx, s, buttons, 1), t = JS_NewString(ctx, type), ev;

    CHECK(!JS_IsException(t), "mouse event manager: OOM naming a mouse event");
    ev = mouse_event_new_derived(ctx, mouse_event_proto(ctx), t, init, /*trusted*/ true);
    JS_FreeValue(ctx, t);
    JS_FreeValue(ctx, init);
    CHECK(!JS_IsException(ev), "mouse event manager: OOM building a click's mouse event");
    return ev;
}

/* The two capture events: pointerup's attributes, and not cancelable, as Chrome 159.0.8154.112 fires them. */
static JSValue click_capture_event(JSContext *ctx, void *arg, const char *type)
{
    return click_pointer_event(ctx, arg, type, 0, 0, true, false);
}

/* s->to is the element that the pointer is over now. */
static void click_to_over(JSContext *ctx, ClickState *s)
{
    JS_FreeValue(ctx, s->to);
    s->to = mouse_pointer_get(ctx, MOUSE_POINTER_OVER);
}

/* The click's target, given the element released on and s->captured: the capturing element, else the nearest common
   flat tree ancestor of the pressed element and the released one. NULL, and there is no click, where the pressed
   element has been removed since or the two have none (Blink's MouseEventManager::DispatchMouseClickIfNeeded). */
static lxb_dom_node_t *click_target(JSContext *ctx, const ClickState *s)
{
    JSValue pressed = mouse_pointer_get(ctx, MOUSE_POINTER_DOWN);
    lxb_dom_node_t *down = JS_IsNull(pressed) ? NULL : node_of(pressed), *a, *b;

    JS_FreeValue(ctx, pressed);
    if (down == NULL || JS_IsNull(s->to)) return NULL;
    if (!JS_IsNull(s->captured)) return node_of(s->captured);
    for (a = node_of(s->to); a; a = flat_tree_parent(a))
        for (b = down; b; b = flat_tree_parent(b))
            if (a == b && a->type == LXB_DOM_NODE_TYPE_ELEMENT) return a;
    return NULL;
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

/* CLICK_HIT: the hit test at the click's point, under a resting drive as core/dom/document_view.c's
   elementFromPoint asks it; 0 once the target and view are known, else the step code to return. The target is
   the frontmost box's element, else the root element (CSSOM View §5 elementFromPoint steps 2 and 3); a document
   with no root element is clicked at nothing, and the click ends (JS_STEP_DONE with `*none` set).
   Named residual. Not covered: a hit on an iframe whose child document this agent holds targets the iframe
   element, where Blink hands the event to the child frame at the point in its viewport (a child another instance
   holds is routed by the zone's hit test). Next diff builds: the hit test descending into a same-agent child's
   document at its content box's offset. Absence shows as: a click inside a same-origin frame firing on the
   embedder's iframe element. */
static int click_hit(JSContext *ctx, ClickState *s, bool *none)
{
    LayoutJobDrive d;
    lxb_dom_node_t *root = document_root_node(ctx);
    lxb_dom_element_t *hit;
    bool done;
    int rc;

    *none = false;
    if (s->job == NULL) {
        if (root == NULL) {
            *none = true;
            return JS_STEP_DONE;
        }
        s->job = layout_job_new();
        hit_test_begin(&s->hit, root, s->client_x, s->client_y);
    }
    rc = layout_job_fork(ctx, &s->hdr, s->job);
    if (rc) return rc;
    rest_unit_begin(REST_UNIT_LAYOUT_WORK);
    layout_job_enter(s->job);
    done = layout_job_drive_begin_resting(&d) && hit_test_ask(&s->hit, &d);
    layout_job_drive_end(&d);
    layout_job_leave(s->job);
    rest_unit_end();
    if (layout_job_declined(s->job)) {
        rc = layout_job_fork(ctx, &s->hdr, s->job);
        return rc ? rc : JS_STEP_YIELD;
    }
    if (!done) {
        layout_job_rested(s->job);
        return JS_STEP_YIELD;
    }
    hit = hit_test_target(&s->hit);
    layout_job_free(s->job);
    s->job = NULL;
    s->target = node_wrap(ctx, hit ? lxb_dom_interface_node(hit) : root);
    CHECK(!JS_IsException(s->target), "mouse event manager: OOM wrapping the person's click target");
    s->view = JS_DupValue(ctx, document_window_of(lxb_dom_interface_node(node_of(s->target)->owner_document)));
    return 0;
}

static const JSTrampStepDef person_click_def;

static int click_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    ClickState *s = st;
    JSValueConst target;
    lxb_dom_node_t *clicked;
    JSValue in = cb_result;
    bool none;
    int r;
    int k;

    /* Input reaches a navigable's active document only: a listener that navigated or detached the document ends
       the click there, as a browser routes the rest of the press to whatever document is active then. */
    if (!s->started) {
        s->started = true;
        s->ev = JS_UNDEFINED;
        s->to = s->captured = JS_NULL;
        s->job = NULL;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        if (s->hdr.def == &person_click_def) {
            /* The person's click: the point the zone hands, which a window presenting the instance places inside
               its viewport, and the hit test finds the target. */
            JS_ToFloat64(ctx, &s->client_x, step_arg(&s->hdr, 0));
            JS_ToFloat64(ctx, &s->client_y, step_arg(&s->hdr, 1));
            JS_ToFloat64(ctx, &s->screen_x, step_arg(&s->hdr, 2));
            JS_ToFloat64(ctx, &s->screen_y, step_arg(&s->hdr, 3));
            DCHECKF(viewport_exists(ctx) && s->client_x >= 0.0 && s->client_y >= 0.0 &&
                        s->client_x <= viewport_width(ctx) && s->client_y <= viewport_height(ctx),
                    "the person clicked at (%g, %g), outside the viewport the window presents — the zone routes a "
                    "point to the page only when it is over the page's area", s->client_x, s->client_y);
            s->target = JS_UNDEFINED;
            s->view = JS_UNDEFINED;
        } else {
            /* A listener act's click: its target and view are given and its point is 0. A recorded click's point
               follows them (mouse_event_manager_recorded_click_flow). */
            s->target = JS_DupValue(ctx, step_arg(&s->hdr, 0));
            s->view = JS_DupValue(ctx, step_arg(&s->hdr, 1));
            s->client_x = s->client_y = s->screen_x = s->screen_y = 0.0;
            if (s->hdr.argc == 6) {
                JS_ToFloat64(ctx, &s->client_x, step_arg(&s->hdr, 2));
                JS_ToFloat64(ctx, &s->client_y, step_arg(&s->hdr, 3));
                JS_ToFloat64(ctx, &s->screen_x, step_arg(&s->hdr, 4));
                JS_ToFloat64(ctx, &s->screen_y, step_arg(&s->hdr, 5));
            }
            s->hdr.stage = CLICK_POINTERDOWN;
        }
    }
    if (s->fphase == 0 && JS_IsUndefined(s->ev) && !document_fully_active(ctx)) {
        JS_FreeValue(ctx, in);
        return JS_STEP_DONE;
    }
    if (s->hdr.stage == CLICK_HIT) {
        r = click_hit(ctx, s, &none);
        if (r || none) {
            JS_FreeValue(ctx, in);
            return r;
        }
        {
            /* The person's act as its path records it: at the element the hit test found, its point the example
               a replay may click at. */
            char detail[160];

            snprintf(detail, sizeof detail, "{\"clientX\":%.17g,\"clientY\":%.17g,\"screenX\":%.17g,\"screenY\":%.17g}",
                     s->client_x, s->client_y, s->screen_x, s->screen_y);
            act_record(flow_running(), ctx, "person", "click", lxb_dom_interface_element(node_of(s->target)), NULL,
                       detail);
        }
        STEP_GOTO(s->hdr.stage, CLICK_POINTERDOWN, &s->fphase, NULL);
    }
    target = s->target;
    DCHECK(node_of(target) != NULL && node_of(target)->type == LXB_DOM_NODE_TYPE_ELEMENT &&
               (JS_IsNull(s->view) || JS_IsObject(s->view)),
           "a person's click was performed at no element, or with a view that is neither a Window nor null — a "
           "pointer lands on an element, the hit test answers one, and listener_act_target answers one whose "
           "path reaches the listener");
    if (s->hdr.stage == CLICK_POINTERDOWN) {
        if (JS_IsUndefined(s->ev)) {
            user_activation_notify(ctx);   /* pointerdown with pointerType "mouse" triggers activation */
            mouse_pointer_press(ctx, target);
            s->ev = click_pointer_event(ctx, s, "pointerdown", 1, 0, true, true);
        }
        if ((r = click_fire(ctx, s, target, &in, out_cb, out_argc))) return r;
        s->prevent_mouse = !s->not_canceled;
        if (document_fully_active(ctx)) popover_light_dismiss_press(ctx, target);
        click_to_over(ctx, s);
        STEP_GOTO(s->hdr.stage, CLICK_MOUSEDOWN, &s->fphase, NULL);
        if (!document_fully_active(ctx)) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
    }
    if (s->hdr.stage == CLICK_MOUSEDOWN) {
        if (s->prevent_mouse || JS_IsNull(s->to)) {
            s->focus = true;   /* no mousedown was dispatched, so none was canceled */
        } else {
            if (JS_IsUndefined(s->ev)) {
                user_activation_notify(ctx);   /* mousedown triggers activation */
                s->ev = click_mouse_event(ctx, s, "mousedown", 1);
            }
            if ((r = click_fire(ctx, s, s->to, &in, out_cb, out_argc))) return r;
            s->focus = s->not_canceled;
        }
        STEP_GOTO(s->hdr.stage, CLICK_FOCUS, &s->fphase, NULL);
        if (!document_fully_active(ctx)) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
    }
    if (s->hdr.stage == CLICK_FOCUS) {
        JSValue area = JS_UNDEFINED;

        if (s->focus && s->fphase == 0) {
            /* HTML §6.6 Focus: "User agents should consider focusable areas with non-null tabindex values to be
               click focusable"; Chrome 155 focused a button on the measured click, so every focusable area is.
               The area activated is the target's nearest flat-tree inclusive ancestor that is one, as
               MouseEventManager::HandleMouseFocus walks; with none it is the document's viewport, whose focusing
               clears the focused element as Chrome 155's did (a click on a plain div blurred a focused input, and
               one into a cross-origin frame fired its Window's `focus`). */
            LayoutJob *job = layout_job_new();
            lxb_dom_node_t *n;

            layout_job_enter(job);
            for (n = node_of(target); n && n->type == LXB_DOM_NODE_TYPE_ELEMENT; n = flat_tree_parent(n)) {
                area = node_wrap(ctx, n);
                if (focus_focusable_area_exists(ctx, area)) break;
                JS_FreeValue(ctx, area);
                area = JS_UNDEFINED;
            }
            layout_job_leave(job);
            layout_job_free(job);
            s->viewport = JS_IsUndefined(area);
        }
        if (s->focus) {
            JSValue v = in;

            in = JS_UNDEFINED;
            /* The element is read on the first leg only; a resume forwards the parked call's own copy. */
            r = s->viewport ? focus_viewport_run(ctx, &s->fphase, STEP_CB(s->cb), v, out_cb, out_argc)
                            : focus_element_run(ctx, JS_IsUndefined(area) ? target : area, &s->fphase,
                                                STEP_CB(s->cb), v, out_cb, out_argc);
            JS_FreeValue(ctx, area);
            if (r > 0) return r;
            DCHECK(r == 0, "HTML §6.6.4's focusing steps answered a click with neither a park nor a completion");
        }
        STEP_GOTO(s->hdr.stage, CLICK_CAPTURE, &s->fphase, NULL);
        if (!document_fully_active(ctx)) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
    }
    if (s->hdr.stage == CLICK_CAPTURE) {
        if (s->capture.stage == 0) {
            /* A pending capture stands for the release's hit test, so its element is the pointer's even where a listener
               of gotpointercapture removes it. The button is up before that listener runs. */
            mouse_pointer_release(ctx);
            JS_FreeValue(ctx, s->to);
            s->to = mouse_pointer_get(ctx, MOUSE_POINTER_PENDING);
            if (JS_IsNull(s->to)) click_to_over(ctx, s);
        }
        r = pointer_capture_run(ctx, &s->capture, click_capture_event, s, in, out_cb, out_argc);
        if (r) return r;
        in = JS_UNDEFINED;
        if (!JS_IsNull(s->to)) mouse_pointer_set(ctx, MOUSE_POINTER_OVER, s->to);
        STEP_GOTO(s->hdr.stage, CLICK_POINTERUP, &s->fphase, NULL);
        if (!document_fully_active(ctx)) return JS_STEP_DONE;
    }
    if (s->hdr.stage == CLICK_POINTERUP) {
        if (!JS_IsNull(s->to)) {
            if (JS_IsUndefined(s->ev)) s->ev = click_pointer_event(ctx, s, "pointerup", 0, 0, true, true);
            if ((r = click_fire(ctx, s, s->to, &in, out_cb, out_argc))) return r;
        }
        click_to_over(ctx, s);
        STEP_GOTO(s->hdr.stage, CLICK_MOUSEUP, &s->fphase, NULL);
        if (!document_fully_active(ctx)) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
    }
    if (s->hdr.stage == CLICK_MOUSEUP) {
        if (!s->prevent_mouse && !JS_IsNull(s->to)) {
            if (JS_IsUndefined(s->ev)) s->ev = click_mouse_event(ctx, s, "mouseup", 0);
            if ((r = click_fire(ctx, s, s->to, &in, out_cb, out_argc))) return r;
        }
        s->prevent_mouse = false;   /* pointerup clears the flag */
        JS_FreeValue(ctx, s->captured);
        s->captured = mouse_pointer_get(ctx, MOUSE_POINTER_CAPTURE);
        mouse_pointer_set(ctx, MOUSE_POINTER_PENDING, JS_NULL);
        STEP_GOTO(s->hdr.stage, CLICK_UNCAPTURE, &s->fphase, NULL);
        if (!document_fully_active(ctx)) { JS_FreeValue(ctx, in); return JS_STEP_DONE; }
    }
    /* Chrome releases after mouseup, where §8.5 is stated for pointerup. */
    if (s->hdr.stage == CLICK_UNCAPTURE) {
        r = pointer_capture_run(ctx, &s->capture, click_capture_event, s, in, out_cb, out_argc);
        if (r) return r;
        in = JS_UNDEFINED;
        STEP_GOTO(s->hdr.stage, CLICK_DISMISS, &s->fphase, NULL);
        if (!document_fully_active(ctx)) return JS_STEP_DONE;
    }
    /* Chrome 159.0.8154.112 hides the popovers after `mouseup`, where §6.12.2 is stated for `pointerup`. */
    if (s->hdr.stage == CLICK_DISMISS) {
        r = popover_light_dismiss_release_run(ctx, &s->dismiss, JS_IsNull(s->to) ? target : s->to, in, out_cb, out_argc);
        in = JS_UNDEFINED;
        if (r > 0) return r;
        DCHECK(r == 0, "a light dismiss threw, where a listener's exception is reported");
        STEP_GOTO(s->hdr.stage, CLICK_CLICK, &s->fphase, NULL);
        if (!document_fully_active(ctx)) return JS_STEP_DONE;
    }
    DCHECK(s->hdr.stage == CLICK_CLICK, "a person's click resumed at a stage CLICK_STAGES does not name");
    if (JS_IsUndefined(s->ev)) {
        clicked = click_target(ctx, s);
        mouse_pointer_end(ctx);
        if (clicked == NULL) {
            JS_FreeValue(ctx, in);
            return JS_STEP_DONE;
        }
        JS_FreeValue(ctx, s->to);
        s->to = node_wrap(ctx, clicked);
        s->ev = click_pointer_event(ctx, s, "click", 0, 1, false, true);
    }
    if ((r = click_fire(ctx, s, s->to, &in, out_cb, out_argc))) return r;
    JS_FreeValue(ctx, in);
    return JS_STEP_DONE;
}

static const JSTrampStepDef click_def = {
    sizeof(ClickState), click_step, NULL, 0, .visit = click_visit,   /* its completion is undefined */
    .algorithm = "Pointer Events handle native mouse down, handle native mouse up and handle native mouse click",
    .steps = CLICK_STEPS,
    .host_steps = 1   /* minted only by mouse_event_manager_click_new, never reachable from page code */
};

/* The person's own click at a point: the same machine from CLICK_HIT. */
static const JSTrampStepDef person_click_def = {
    sizeof(ClickState), click_step, NULL, 0, .visit = click_visit,   /* its completion is undefined */
    .algorithm = "the person's click at a point: the hit test, then Pointer Events handle native mouse down, "
                 "handle native mouse up and handle native mouse click",
    .steps = CLICK_STEPS,
    .host_steps = 1   /* minted only by mouse_event_manager_person_click_flow, never reachable from page code */
};

void mouse_event_manager_init(JSContext *ctx)
{
    DCHECK(g_click_stepid < 0, "mouse_event_manager_init ran twice in one agent");
    g_click_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &click_def);
    CHECK(g_click_stepid >= 0, "no step id for a person's click");
    agent_state_id("event", &g_click_stepid, "a person's click machine (core/input/mouse_event_manager.c)");
    DCHECK(g_person_click_stepid < 0, "mouse_event_manager_init ran twice in one agent");
    g_person_click_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &person_click_def);
    CHECK(g_person_click_stepid >= 0, "no step id for the person's click at a point");
    agent_state_id("event", &g_person_click_stepid,
                   "the person's click at a point machine (core/input/mouse_event_manager.c)");
}

void mouse_event_manager_free(void)
{
    DCHECK(g_click_stepid >= 0, "a person's click was released in an agent that never declared it");
    DCHECK(g_person_click_stepid >= 0, "the person's click was released in an agent that never declared it");
    g_click_stepid = -1;   /* the event row's release puts its slots back by hand, as event.c's own do */
    g_person_click_stepid = -1;
}

JSValue mouse_event_manager_click_new(JSContext *ctx)
{
    JSValue fn;

    DCHECK(g_click_stepid >= 0, "a person's click was performed before mouse_event_manager_init declared it");
    fn = JS_NewCFunction2(ctx, NULL, "click", 2, JS_CFUNC_step, g_click_stepid);
    CHECK(!JS_IsException(fn), "a person's click function could not be allocated");
    return fn;
}

JSValue *mouse_event_manager_person_click_flow(JSContext *ctx, double client_x, double client_y, double screen_x,
                                               double screen_y)
{
    JSValue fn, argv[4];
    JSValue *base;

    DCHECK(g_person_click_stepid >= 0, "the person clicked before mouse_event_manager_init declared the machine");
    fn = JS_NewCFunction2(ctx, NULL, "personClick", 4, JS_CFUNC_step, g_person_click_stepid);
    CHECK(!JS_IsException(fn), "the person's click function could not be allocated");
    argv[0] = JS_NewFloat64(ctx, client_x);
    argv[1] = JS_NewFloat64(ctx, client_y);
    argv[2] = JS_NewFloat64(ctx, screen_x);
    argv[3] = JS_NewFloat64(ctx, screen_y);
    base = JS_FlowNewCall(ctx, fn, JS_UNDEFINED, 4, (JSValueConst *)argv, false);
    JS_FreeValue(ctx, fn);
    CHECK(base != NULL, "the person's click frame could not be allocated");
    return base;
}

JSValue *mouse_event_manager_recorded_click_flow(JSContext *ctx, JSValueConst target, JSValueConst view,
                                                 double client_x, double client_y, double screen_x, double screen_y)
{
    JSValue fn = mouse_event_manager_click_new(ctx), argv[6];
    JSValue *base;

    argv[0] = JS_DupValue(ctx, target);
    argv[1] = JS_DupValue(ctx, view);
    argv[2] = JS_NewFloat64(ctx, client_x);
    argv[3] = JS_NewFloat64(ctx, client_y);
    argv[4] = JS_NewFloat64(ctx, screen_x);
    argv[5] = JS_NewFloat64(ctx, screen_y);
    base = JS_FlowNewCall(ctx, fn, JS_UNDEFINED, 6, (JSValueConst *)argv, false);
    JS_FreeValue(ctx, fn);
    JS_FreeValue(ctx, argv[0]);
    JS_FreeValue(ctx, argv[1]);
    CHECK(base != NULL, "a recorded click's frame could not be allocated");
    return base;
}
