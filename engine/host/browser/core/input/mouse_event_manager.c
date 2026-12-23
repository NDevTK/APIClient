/* The person's mouse over a page: a move, a press, a release and the pointer's leaving the document, each one task, as
 * Chrome 159.0.8154.112 performs them. An act finds its element by a hit test, or takes the capturing one; it moves
 * `:hover` and, for a press, `:active`; processes the pending pointer capture (Pointer Events 4 §3.1.3.2); fires the
 * boundary events of a change of element, the pointer's before the mouse's; then its pointer event and, unless
 * `pointerdown` was canceled (PREVENT MOUSE EVENT), its mouse event. A press runs HTML §6.6.4's focusing steps and, for
 * the secondary button, `contextmenu`. A release ends the capture and clicks the nearest common ancestor of the element
 * pressed and the one released on. A button pressed or released while another is down is a `pointermove` (§10 "Chorded
 * button interactions"). HTML §6.4.2 notifies activation before pointerdown and mousedown.
 * A listener act's click (solver/engine.c) is a press and a release at a given element.
 * Named residual. Not covered: the drags a browser itself performs beyond a selection and a
 * scroll bar (a native slider, drag and drop), the boundary events of a page that moves under a still pointer, `pointerrawupdate`
 * and coalesced events, and a listener act's move onto its target and coordinates (all 0). Next diff builds: the boundary
 * events at the rendering opportunity after a layout. Absence shows as: a menu opened under the pointer keeping its first
 * item unlit until the mouse moves. */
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
#include "core/editing/editor.h"
#include "core/editing/page_selection.h"
#include "core/editing/primary_selection.h"
#include "core/editing/selection_controller.h"
#include "core/events/boundary_event_dispatcher.h"
#include "core/events/event_target.h"
#include "core/events/mouse_event.h"
#include "core/events/pointer_capture.h"
#include "core/events/pointer_event.h"
#include "core/events/ui_event.h"
#include "core/html/focus.h"
#include "core/html/html_form.h"
#include "core/html/popover_light_dismiss.h"
#include "core/html/user_activation.h"
#include "core/input/input_hit_test.h"
#include "core/input/context_menu.h"
#include "core/input/element_resize.h"
#include "core/input/mouse_event_manager.h"
#include "core/input/mouse_pointer.h"
#include "core/input/pointer_cursor.h"
#include "core/input/scrollbar_press.h"
#include "core/frame/viewport.h"
#include "core/layout/layout_job.h"
#include "core/timing/event_loop.h"
#include "solver/act_record.h"
#include "solver/flow.h"
#include "solver/solve.h"

#define PTR_STAGES(X) \
    X(PTR_HIT,         "the act's hit test at its point (CSSOM View §5's \"a box in the viewport that would be a " \
                       "target for hit testing\", one resting drive per activation)") \
    X(PTR_DRAG,        "css-ui-4 §4.1's resizing, or a scroll bar's: a move of the corner or the thumb a press took") \
    X(PTR_CAPTURE,     "Pointer Events process pending pointer capture before the event (fire gotpointercapture)") \
    X(PTR_OVER,        "Pointer Events boundary events (pointerout, pointerleave, pointerover, pointerenter)") \
    X(PTR_MOUSE_OVER,  "UI Events boundary events (mouseout, mouseleave, mouseover, mouseenter)") \
    X(PTR_POINTER,     "Pointer Events pointermove, handle native mouse down or handle native mouse up (dispatch the " \
                       "pointer event)") \
    X(PTR_MOUSE,       "Pointer Events mapping for devices that support hover (dispatch the mouse event unless PREVENT " \
                       "MOUSE EVENT is set)") \
    X(PTR_BAR,         "a press on a scroll bar, which scrolls or takes its thumb") \
    X(PTR_RESIZE,      "css-ui-4 §4.1's resizing: a press on a box's corner takes it") \
    X(PTR_FOCUS,       "Pointer Events handle native mouse down (run HTML §6.6.4's focusing steps at a click " \
                       "focusable target, else at its document's viewport)") \
    X(PTR_SELECT,      "the selection a press or a drag makes in a text control, after its events") \
    X(PTR_CONTEXTMENU, "UI Events contextmenu, for a press of the secondary button") \
    X(PTR_SETTLE,      "the hit test of a release that ends a pointer capture") \
    X(PTR_UNCAPTURE,   "Pointer Events implicit release of pointer capture (process pending pointer capture: fire " \
                       "lostpointercapture)") \
    X(PTR_DISMISS,     "HTML §6.12.2 light dismiss open popovers for the release (hide popovers until)") \
    X(PTR_CLICK,       "Pointer Events handle native mouse click (dispatch click or auxclick; DOM §2.9 runs the " \
                       "activation behaviour)") \
    X(PTR_DBLCLICK,    "UI Events dblclick, after the second click") \
    X(PTR_SELECTED,    "the end of the selection, after the click") \
    X(PTR_PRIMARY,     "the selected text to PRIMARY, or the middle button's paste of it") \
    X(PTR_OUT,         "Pointer Events boundary events after a pointer capture ended or an element was removed") \
    X(PTR_MOUSE_OUT,   "UI Events boundary events after a pointer capture ended or an element was removed") \
    X(PTR_CURSOR,      "css-ui-4 §5.1.1's cursor where the act left the pointer, for the window that shows it")
enum { PTR_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const PTR_STEPS[] = { PTR_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* A person's act's arguments: an EnginePointer's members, and a recorded act's element. */
enum { ARG_KIND, ARG_CLIENT_X, ARG_CLIENT_Y, ARG_SCREEN_X, ARG_SCREEN_Y, ARG_MOVEMENT_X, ARG_MOVEMENT_Y, ARG_BUTTON,
       ARG_BUTTONS, ARG_MODIFIERS, ARG_CLICKS, ARG_ACT, ARG_TARGET, ARG_N };

typedef struct {
    JSStepHdr     hdr;            /* first: the driver writes the def and the operand bounds through it */
    uint8_t       fphase;         /* the outstanding fire or focus request's phase */
    bool          started;        /* the state's values are initialized (the block starts zeroed) */
    bool          listener;       /* a listener act's click, whose release follows its press */
    bool          recorded;       /* a recorded act, performed at the element its record names */
    bool          chorded;        /* a button of several: its pointer event is a pointermove */
    bool          not_canceled;   /* the last dispatch's answer */
    bool          focus;          /* mousedown's result: whether the focusing steps run */
    bool          viewport;       /* they run for the target's document's viewport, no ancestor being an area */
    EnginePointer act;
    JSValue       ev;             /* the event of the stage's dispatch (owned), JS_UNDEFINED before it is built */
    EventFireCb   cb;             /* the request buffer, wide enough for a fire and for the focusing steps */
    JSValue       target;         /* the element the act's events go to, JS_NULL for a leave (owned) */
    JSValue       to;             /* the element of the stage's event, which a removal makes another (owned) */
    JSValue       captured;       /* the element that held the capture as mouseup ended, or null (owned) */
    PointerCaptureRun    capture;
    BoundaryEventRun     over;
    PopoverHideUntilRun *dismiss; /* the light dismiss in flight; NULL outside PTR_DISMISS */
    InputHitTest  hit;            /* PTR_HIT's and PTR_SETTLE's */
    SelectionControllerRun select; /* PTR_SELECT's */
    PageSelectionRun page;        /* the same outside a text control */
    PrimarySelectionRun primary;
    EditorRun     editor;         /* the middle button's paste */
    JSValue       selected;       /* the control a release ends selecting in, JS_NULL for the page (owned) */
    bool          selects;        /* a release ends selecting */
    bool          pastes;         /* `editor` was begun */
    PointerCursorRun cursor;      /* PTR_CURSOR's */
    ElementResizeRun resize;      /* PTR_DRAG's and PTR_RESIZE's */
    ScrollbarPressRun bar;        /* the same */
    uint8_t       selecting;      /* 1 while `select` runs, 2 while `page` does */
} PointerState;

static int g_click_stepid = -1, g_pointer_stepid = -1;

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

static void ptr_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    PointerState *s = st;
    int k;

    v->val(ctx, &s->ev);
    v->val(ctx, &s->target);
    v->val(ctx, &s->to);
    v->val(ctx, &s->captured);
    pointer_capture_run_visit(ctx, &s->capture, v);
    boundary_event_run_visit(ctx, &s->over, v);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
    input_hit_test_visit(ctx, &s->hit, v);
    selection_controller_visit(ctx, &s->select, v);
    page_selection_visit(ctx, &s->page, v);
    primary_selection_visit(ctx, &s->primary, v);
    editor_run_visit(ctx, &s->editor, v);
    v->val(ctx, &s->selected);
    popover_hide_popovers_until_visit(ctx, &s->dismiss, v);
    pointer_cursor_visit(ctx, &s->cursor, v);
    element_resize_visit(ctx, &s->resize, v);
    scrollbar_press_visit(ctx, &s->bar, v);
}

/* ---- the events ---------------------------------------------------------------------------------------------------- */

/* The attributes in which the act's events differ. */
typedef struct {
    const char *type;
    bool        pointer;       /* a PointerEvent */
    bool        primary;       /* isPrimary: every pointer event but the three clicks' */
    bool        bubbles, cancelable, composed;
    bool        clicks;        /* detail is the click count */
    bool        moves;         /* a move's movementX and movementY */
} PtrEventRow;

static const PtrEventRow PTR_EVENTS[] = {
    { "pointerover",        true,  true,  true,  true,  true,  false, false },
    { "pointerenter",       true,  true,  false, false, false, false, false },
    { "pointerout",         true,  true,  true,  true,  true,  false, false },
    { "pointerleave",       true,  true,  false, false, false, false, false },
    { "gotpointercapture",  true,  true,  true,  false, true,  false, false },
    { "lostpointercapture", true,  true,  true,  false, true,  false, false },
    { "pointermove",        true,  true,  true,  true,  true,  false, true },
    { "pointerdown",        true,  true,  true,  true,  true,  false, false },
    { "pointerup",          true,  true,  true,  true,  true,  false, false },
    { "mouseover",          false, false, true,  true,  true,  false, false },
    { "mouseenter",         false, false, false, false, false, false, false },
    { "mouseout",           false, false, true,  true,  true,  false, false },
    { "mouseleave",         false, false, false, false, false, false, false },
    { "mousemove",          false, false, true,  true,  true,  false, true },
    { "mousedown",          false, false, true,  true,  true,  true,  false },
    { "mouseup",            false, false, true,  true,  true,  true,  false },
    { "contextmenu",        true,  false, true,  true,  true,  false, false },
    { "click",              true,  false, true,  true,  true,  true,  false },
    { "auxclick",           true,  false, true,  true,  true,  true,  false },
    { "dblclick",           false, false, true,  true,  true,  true,  false },
};

/* The trusted event `type` with the act's attributes: a PointerEventMaker over the state. */
static JSValue ptr_event(JSContext *ctx, void *arg, const char *type, JSValueConst related)
{
    const PointerState *s = arg;
    const EnginePointer *a = &s->act;
    bool move = a->kind == ENGINE_POINTER_MOVE || a->kind == ENGINE_POINTER_LEAVE;
    const PtrEventRow *e = NULL;
    JSValue init, name, ev;
    double pressure;
    size_t i;

    for (i = 0; i < sizeof PTR_EVENTS / sizeof PTR_EVENTS[0] && e == NULL; i++)
        if (!strcmp(PTR_EVENTS[i].type, type)) e = &PTR_EVENTS[i];
    CHECK(e != NULL, "mouse event manager: an event of no row was asked for");
    init = idl_slots_new(ctx);
    name = JS_NewString(ctx, e->pointer ? "mouse" : type);
    CHECK(!JS_IsException(init) && !JS_IsException(name), "mouse event manager: OOM building an event's dictionary");
    JS_SetPropertyStr(ctx, init, "bubbles", JS_NewBool(ctx, e->bubbles));
    JS_SetPropertyStr(ctx, init, "cancelable", JS_NewBool(ctx, e->cancelable));
    JS_SetPropertyStr(ctx, init, "composed", JS_NewBool(ctx, e->composed));
    JS_SetPropertyStr(ctx, init, "view", JS_DupValue(ctx, document_window_of(node_of(document_object(ctx)))));
    JS_SetPropertyStr(ctx, init, "detail",
                      JS_NewInt32(ctx, e->clicks ? mouse_pointer_fact(ctx, MOUSE_POINTER_CLICKS) : 0));
    JS_SetPropertyStr(ctx, init, "relatedTarget", JS_DupValue(ctx, related));
    JS_SetPropertyStr(ctx, init, "clientX", JS_NewFloat64(ctx, a->client_x));
    JS_SetPropertyStr(ctx, init, "clientY", JS_NewFloat64(ctx, a->client_y));
    JS_SetPropertyStr(ctx, init, "screenX", JS_NewFloat64(ctx, a->screen_x));
    JS_SetPropertyStr(ctx, init, "screenY", JS_NewFloat64(ctx, a->screen_y));
    JS_SetPropertyStr(ctx, init, "movementX", JS_NewFloat64(ctx, e->moves ? a->movement_x : 0));
    JS_SetPropertyStr(ctx, init, "movementY", JS_NewFloat64(ctx, e->moves ? a->movement_y : 0));
    /* Pointer Events 4 §5.1.1: no button changed is -1, which a mouse event spells 0. */
    /* -1 as the dictionary's conversion leaves it, the `unsigned short` mouse_event.c folds back. */
    JS_SetPropertyStr(ctx, init, "button", JS_NewInt32(ctx, !move ? a->button : e->pointer ? 0xFFFF : 0));
    JS_SetPropertyStr(ctx, init, "buttons", JS_NewInt32(ctx, (int32_t)a->buttons));
    ui_event_init_held(ctx, init, a->modifiers);
    if (!e->pointer) {
        ev = mouse_event_new_derived(ctx, mouse_event_proto(ctx), name, init, /*trusted*/ true);
        JS_FreeValue(ctx, name);
    } else {
        pressure = e->primary && a->buttons != 0 ? 0.5 : 0;
        JS_SetPropertyStr(ctx, init, "pointerId", JS_NewInt32(ctx, MOUSE_POINTER_ID));
        JS_SetPropertyStr(ctx, init, "width", JS_NewFloat64(ctx, 1));
        JS_SetPropertyStr(ctx, init, "height", JS_NewFloat64(ctx, 1));
        JS_SetPropertyStr(ctx, init, "pressure", JS_NewFloat64(ctx, pressure));
        JS_SetPropertyStr(ctx, init, "pointerType", name);
        JS_SetPropertyStr(ctx, init, "isPrimary", JS_NewBool(ctx, e->primary));
        ev = pointer_event_new_trusted(ctx, type, init);
    }
    JS_FreeValue(ctx, init);
    CHECK(!JS_IsException(ev), "mouse event manager: OOM building an event");
    return ev;
}

/* Dispatches the stage's event `type` at `target`: a request while the listeners run, then 0 with s->not_canceled set
   and the event released. `*in` is the answer the entry carried, handed to the first request only. */
static int ptr_fire(JSContext *ctx, PointerState *s, const char *type, JSValueConst target, JSValue *in, JSValue **out_cb,
                    int *out_argc)
{
    JSValue v = *in;
    int r;

    if (JS_IsUndefined(s->ev)) s->ev = ptr_event(ctx, s, type, JS_NULL);
    *in = JS_UNDEFINED;
    r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), target, s->ev, JS_UNDEFINED, v, &s->not_canceled,
                              out_cb, out_argc);
    if (r > 0) return r;
    JS_FreeValue(ctx, s->ev);
    s->ev = JS_UNDEFINED;
    return 0;
}

/* Whether `el` is or stands in a disabled form control, which keeps mousedown, mouseup, click and dblclick from itself and
   from everything around it.
   Named residual. Not covered: Chrome still fires them at the elements inside the control. Next diff builds: the dispatch's
   path cut at the control. Absence shows as: a listener on an icon in a disabled button that never hears its click. */
static bool ptr_is_disabled(JSContext *ctx, JSValueConst el)
{
    lxb_dom_node_t *n;
    bool kind;

    for (n = node_of(el); n != NULL; n = flat_tree_parent(n))
        if (n->type == LXB_DOM_NODE_TYPE_ELEMENT && html_element_actually_disabled(ctx, n, &kind)) return true;
    return false;
}

/* ---- the act ---------------------------------------------------------------------------------------------------------- */

static double ptr_arg(JSContext *ctx, PointerState *s, int i)
{
    double d = 0.0;

    CHECK(JS_ToFloat64(ctx, &d, step_arg(&s->hdr, i)) == 0, "mouse event manager: a pointer act's member is no number");
    return d;
}

/* Goes on to the act's last stage. */
#define PTR_LAST() do { \
        STEP_GOTO(s->hdr.stage, PTR_CURSOR, &s->fphase, NULL); \
        goto again; \
    } while (0)

static const JSTrampStepDef click_def;

static void ptr_start(JSContext *ctx, PointerState *s)
{
    int k;

    s->started = true;
    s->ev = JS_UNDEFINED;
    s->to = s->captured = JS_NULL;
    s->selected = JS_NULL;
    selection_controller_init(&s->select);
    page_selection_init(&s->page);
    primary_selection_init(&s->primary);
    editor_run_init(&s->editor);
    pointer_cursor_init(&s->cursor);
    STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
    if (s->hdr.def == &click_def) {
        s->listener = true;
        s->target = JS_DupValue(ctx, step_arg(&s->hdr, 0));
        s->act = (EnginePointer){ .kind = ENGINE_POINTER_PRESS, .buttons = 1, .clicks = 1 };
        /* Its pointer is over the target without having moved there (the file's residual). */
        mouse_pointer_set(ctx, MOUSE_POINTER_OVER, s->target);
        mouse_pointer_set(ctx, MOUSE_POINTER_MOUSE_OVER, s->target);
    } else {
        s->target = JS_DupValue(ctx, step_arg(&s->hdr, ARG_TARGET));
        s->recorded = !JS_IsUndefined(s->target);
        s->act = (EnginePointer){
            .kind = (EnginePointerKind)ptr_arg(ctx, s, ARG_KIND),
            .client_x = ptr_arg(ctx, s, ARG_CLIENT_X), .client_y = ptr_arg(ctx, s, ARG_CLIENT_Y),
            .screen_x = ptr_arg(ctx, s, ARG_SCREEN_X), .screen_y = ptr_arg(ctx, s, ARG_SCREEN_Y),
            .movement_x = ptr_arg(ctx, s, ARG_MOVEMENT_X), .movement_y = ptr_arg(ctx, s, ARG_MOVEMENT_Y),
            .button = (int32_t)ptr_arg(ctx, s, ARG_BUTTON), .buttons = (uint32_t)ptr_arg(ctx, s, ARG_BUTTONS),
            .modifiers = (uint32_t)ptr_arg(ctx, s, ARG_MODIFIERS), .clicks = (int32_t)ptr_arg(ctx, s, ARG_CLICKS),
            .act = (uint32_t)ptr_arg(ctx, s, ARG_ACT) };
    }
}

static bool ptr_same(JSValueConst a, JSValueConst b)
{
    return JS_IsNull(a) ? JS_IsNull(b) : !JS_IsNull(b) && node_of(a) == node_of(b);
}

static bool ptr_slot_is(JSContext *ctx, MousePointerSlot slot, JSValueConst el)
{
    JSValue v = mouse_pointer_get(ctx, slot);
    bool same = ptr_same(v, el);

    JS_FreeValue(ctx, v);
    return same;
}

/* Whether a move, or a leave, could be told apart from none by the page: it changes what a pseudo-class or a boundary
   event states, the capture it processes is pending, or a listener of its two events is on its element's path. */
static bool ptr_is_observable(JSContext *ctx, PointerState *s)
{
    JSValue pending, null = JS_NULL, ev;
    bool seen;

    if (boundary_event_due(ctx, MOUSE_POINTER_OVER, s->target) || boundary_event_due(ctx, MOUSE_POINTER_MOUSE_OVER, s->target) ||
        !ptr_slot_is(ctx, MOUSE_POINTER_HOVER, s->target) ||
        selection_controller_selecting(ctx) || element_resize_running(ctx) || scrollbar_press_holding(ctx) ||
        (s->act.buttons == 0 && (mouse_pointer_pressed(ctx) || mouse_pointer_fact(ctx, MOUSE_POINTER_PREVENTED))))
        return true;
    pending = mouse_pointer_get(ctx, MOUSE_POINTER_PENDING);
    seen = !ptr_slot_is(ctx, MOUSE_POINTER_CAPTURE, pending);
    JS_FreeValue(ctx, pending);
    if (seen || JS_IsNull(s->target)) return seen;
    ev = ptr_event(ctx, s, "pointermove", null);
    seen = event_target_path_listens(ctx, s->target, ev, "pointermove") ||
           event_target_path_listens(ctx, s->target, ev, "mousemove");
    JS_FreeValue(ctx, ev);
    return seen;
}

/* The act as its path records it, at the element its events go to, before any of it runs. */
static void ptr_record(JSContext *ctx, const PointerState *s)
{
    static const char *const KINDS[] = { "move", "press", "release", "pointer-leave" };
    const EnginePointer *a = &s->act;
    char detail[400];

    snprintf(detail, sizeof detail,
             "{\"clientX\":%.17g,\"clientY\":%.17g,\"screenX\":%.17g,\"screenY\":%.17g,\"movementX\":%.17g,"
             "\"movementY\":%.17g,\"button\":%d,\"buttons\":%u,\"modifiers\":%u,\"clicks\":%d,\"act\":%u}",
             a->client_x, a->client_y, a->screen_x, a->screen_y, a->movement_x, a->movement_y, (int)a->button,
             (unsigned)a->buttons, (unsigned)a->modifiers, (int)a->clicks, (unsigned)a->act);
    act_record(flow_running(), ctx, "person", KINDS[a->kind],
               JS_IsNull(s->target) ? NULL : lxb_dom_interface_element(node_of(s->target)),
               JS_IsNull(s->target) ? "document" : NULL, detail);
}

/* What the act changes before any of its events: the buttons, the designation, and the press in progress. */
static void ptr_apply(JSContext *ctx, PointerState *s)
{
    const EnginePointer *a = &s->act;
    bool was = mouse_pointer_pressed(ctx);

    s->chorded = a->kind == ENGINE_POINTER_PRESS ? was : a->kind == ENGINE_POINTER_RELEASE && a->buttons != 0;
    mouse_pointer_set_fact(ctx, MOUSE_POINTER_BUTTONS, (int32_t)a->buttons);
    switch (a->kind) {
    case ENGINE_POINTER_PRESS:
        mouse_pointer_set_fact(ctx, MOUSE_POINTER_CLICKS, a->clicks);
        mouse_pointer_set(ctx, MOUSE_POINTER_DOWN, s->target);
        if (ptr_slot_is(ctx, MOUSE_POINTER_ACTIVE, JS_NULL)) mouse_pointer_set(ctx, MOUSE_POINTER_ACTIVE, s->target);
        break;
    case ENGINE_POINTER_RELEASE:
        mouse_pointer_set(ctx, MOUSE_POINTER_ACTIVE, JS_NULL);
        break;
    default:
        /* A release outside the page is learnt of here. */
        if (a->buttons == 0) {
            mouse_pointer_set(ctx, MOUSE_POINTER_ACTIVE, JS_NULL);
            mouse_pointer_set(ctx, MOUSE_POINTER_PENDING, JS_NULL);
            mouse_pointer_set_fact(ctx, MOUSE_POINTER_PREVENTED, 0);
            element_resize_end(ctx);
            scrollbar_press_end(ctx);
        }
        break;
    }
    mouse_pointer_set(ctx, MOUSE_POINTER_HOVER, s->target);
}

/* s->to is the element of `slot` now. */
static void ptr_to(JSContext *ctx, PointerState *s, MousePointerSlot slot)
{
    JS_FreeValue(ctx, s->to);
    s->to = mouse_pointer_get(ctx, slot);
}

/* The element clicked, given the one released on (s->to) and s->captured: the capturing element, else the nearest common
   flat tree ancestor of the pressed element and the released one. NULL, and there is no click, where the pressed
   element has been removed since or the two have none (Blink's MouseEventManager::DispatchMouseClickIfNeeded). */
static lxb_dom_node_t *ptr_clicked(JSContext *ctx, const PointerState *s)
{
    JSValue pressed = mouse_pointer_get(ctx, MOUSE_POINTER_DOWN);
    lxb_dom_node_t *down = JS_IsNull(pressed) ? NULL : node_of(pressed), *a, *b;

    JS_FreeValue(ctx, pressed);
    if (down == NULL || JS_IsNull(s->to) || mouse_pointer_fact(ctx, MOUSE_POINTER_CLICKS) == 0) return NULL;
    if (!JS_IsNull(s->captured)) return node_of(s->captured);
    for (a = node_of(s->to); a; a = flat_tree_parent(a))
        for (b = down; b; b = flat_tree_parent(b))
            if (a == b && a->type == LXB_DOM_NODE_TYPE_ELEMENT) return a;
    return NULL;
}

/* The hit test at the act's point into s->target. */
static int ptr_hit(JSContext *ctx, PointerState *s)
{
    JSValue at = JS_UNDEFINED;
    int r = input_hit_test_run(ctx, &s->hdr, &s->hit, s->act.client_x, s->act.client_y, &at);

    if (r) return r;
    JS_FreeValue(ctx, s->target);
    s->target = at;
    return 0;
}

/* Whether `el` is, or is in, a hyperlink (HTML §4.6.2 Links created by a and area elements). */
static bool ptr_on_link(JSValueConst el)
{
    lxb_dom_node_t *n;

    for (n = JS_IsNull(el) ? NULL : node_of(el); n != NULL; n = flat_tree_parent(n))
        if (n->type == LXB_DOM_NODE_TYPE_ELEMENT && n->ns == LXB_NS_HTML &&
            (n->local_name == LXB_TAG_A || n->local_name == LXB_TAG_AREA) &&
            lxb_dom_element_has_attribute(lxb_dom_interface_element(n), (const lxb_char_t *)"href", 4))
            return true;
    return false;
}

/* What the act does to the selection of a text control, or of the document. A listener act's click has no point in either.
   `*in` is a re-entry's completion. */
static int ptr_select(JSContext *ctx, PointerState *s, JSValue *in, JSValue **out_cb, int *out_argc)
{
    JSValue v = *in;
    int r = 0;

    *in = JS_UNDEFINED;
    if (s->selecting == 0 && !s->listener)
        s->selecting = selection_controller_begin(ctx, &s->select, s->target, &s->act) ? 1
                       : page_selection_begin(ctx, &s->page, s->target, &s->act)       ? 2 : 0;
    if (s->selecting == 2) {
        r = page_selection_run(ctx, &s->hdr, &s->page, v, out_cb, out_argc);
    } else {
        JS_FreeValue(ctx, v);
        if (s->selecting == 1) r = selection_controller_run(ctx, &s->hdr, &s->select);
    }
    if (r == 0) s->selecting = 0;
    return r;
}

/* Ends the entry with the act done; `in` is released. */
static int ptr_done(JSContext *ctx, JSValue in)
{
    JS_FreeValue(ctx, in);
    return JS_STEP_DONE;
}

/* Goes on to `stage`, or ends the act where its document is no longer active: input reaches a navigable's active document
   only, and a browser routes the rest of a press to whatever document is active then. */
#define PTR_NEXT(stage_) do { \
        STEP_GOTO(s->hdr.stage, stage_, &s->fphase, NULL); \
        if (!document_fully_active(ctx)) return ptr_done(ctx, in); \
    } while (0)

static int ptr_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    PointerState *s = st;
    EnginePointerKind kind;
    lxb_dom_node_t *clicked;
    JSValue in = cb_result;
    int r;

    if (!s->started) {
        ptr_start(ctx, s);
        if (!document_fully_active(ctx)) return ptr_done(ctx, in);
    }
again:
    kind = s->act.kind;
    if (s->hdr.stage == PTR_HIT) {
        if (!s->listener && !s->recorded) {
            JSValue pending = kind == ENGINE_POINTER_LEAVE || (kind == ENGINE_POINTER_MOVE && s->act.buttons == 0)
                                  ? JS_NULL : mouse_pointer_get(ctx, MOUSE_POINTER_PENDING);

            if ((kind == ENGINE_POINTER_RELEASE || (kind == ENGINE_POINTER_MOVE && s->act.buttons != 0)) &&
                scrollbar_press_holding(ctx)) {
                JS_FreeValue(ctx, pending);
                pending = scrollbar_press_target(ctx);
            }
            /* A pending capture stands for the hit test, and a held scroll bar. */
            if (kind == ENGINE_POINTER_LEAVE || !JS_IsNull(pending)) {
                JS_FreeValue(ctx, s->target);
                s->target = pending;
            } else if ((r = ptr_hit(ctx, s)) != 0) {
                JS_FreeValue(ctx, in);
                return r;
            }
            /* A document with no root element is pointed at nowhere. */
            if (JS_IsNull(s->target) && kind != ENGINE_POINTER_LEAVE) return ptr_done(ctx, in);
            if ((kind == ENGINE_POINTER_MOVE || kind == ENGINE_POINTER_LEAVE) && !ptr_is_observable(ctx, s)) PTR_LAST();
            ptr_record(ctx, s);
        } else if (s->listener && kind == ENGINE_POINTER_PRESS && solve_click_proves()) {
            /* A proof's click is one a person can perform. An exploring path clicks an element that has no box yet, since
               what its handler reaches is the app's whatever would show it. */
            bool reachable = false;

            if ((r = input_hit_test_reaches_run(ctx, &s->hdr, &s->hit, s->target, &reachable)) != 0) {
                JS_FreeValue(ctx, in);
                return r;
            }
            if (!reachable) {
                solve_click_unreachable();
                return ptr_done(ctx, in);
            }
        }
        DCHECK(JS_IsNull(s->target) ? kind == ENGINE_POINTER_LEAVE
                                    : node_of(s->target) != NULL && node_of(s->target)->type == LXB_DOM_NODE_TYPE_ELEMENT,
               "a pointer act is performed at no element: the hit test answers one, a record names one, and "
               "listener_act_target answers one whose path reaches the listener");
        ptr_apply(ctx, s);
        STEP_GOTO(s->hdr.stage, PTR_DRAG, &s->fphase, NULL);
    }
    if (s->hdr.stage == PTR_DRAG) {
        if (kind == ENGINE_POINTER_MOVE && element_resize_running(ctx) &&
            (r = element_resize_move_run(ctx, &s->hdr, &s->resize, s->act.client_x, s->act.client_y)) != 0) {
            JS_FreeValue(ctx, in);
            return r;
        }
        if (kind == ENGINE_POINTER_MOVE && scrollbar_press_holding(ctx)) {
            JS_FreeValue(ctx, in);
            r = scrollbar_press_move_run(ctx, &s->hdr, &s->bar, &s->act);
            return r ? r : JS_STEP_DONE;
        }
        STEP_GOTO(s->hdr.stage, PTR_CAPTURE, &s->fphase, NULL);
    }
    if (s->hdr.stage == PTR_CAPTURE) {
        r = pointer_capture_run(ctx, &s->capture, ptr_event, s, in, out_cb, out_argc);
        if (r) return r;
        in = JS_UNDEFINED;
        PTR_NEXT(PTR_OVER);
    }
    if (s->hdr.stage == PTR_OVER) {
        if (!s->over.running) {
            /* The capture its listeners left, else the act's own element. */
            ptr_to(ctx, s, MOUSE_POINTER_CAPTURE);
            if (JS_IsNull(s->to)) {
                bool gone = !JS_IsNull(s->target) && !node_is_connected(node_of(s->target));

                if (gone) ptr_to(ctx, s, MOUSE_POINTER_HOVER);
                else s->to = JS_DupValue(ctx, s->target);
            }
        }
        r = boundary_event_run(ctx, &s->over, MOUSE_POINTER_OVER, s->to, ptr_event, s, in, out_cb, out_argc);
        if (r) return r;
        in = JS_UNDEFINED;
        PTR_NEXT(PTR_MOUSE_OVER);
    }
    if (s->hdr.stage == PTR_MOUSE_OVER) {
        if (!s->over.running) ptr_to(ctx, s, MOUSE_POINTER_OVER);
        r = boundary_event_run(ctx, &s->over, MOUSE_POINTER_MOUSE_OVER, s->to, ptr_event, s, in, out_cb, out_argc);
        if (r) return r;
        in = JS_UNDEFINED;
        PTR_NEXT(PTR_POINTER);
        if (kind == ENGINE_POINTER_LEAVE) PTR_LAST();
    }
    if (s->hdr.stage == PTR_POINTER) {
        const char *type = s->chorded || kind == ENGINE_POINTER_MOVE ? "pointermove"
                           : kind == ENGINE_POINTER_PRESS            ? "pointerdown" : "pointerup";

        if (JS_IsUndefined(s->ev)) {
            ptr_to(ctx, s, MOUSE_POINTER_OVER);
            if (kind == ENGINE_POINTER_PRESS && !s->chorded) user_activation_notify(ctx);
        }
        if (!JS_IsNull(s->to) && (r = ptr_fire(ctx, s, type, s->to, &in, out_cb, out_argc))) return r;
        if (kind == ENGINE_POINTER_PRESS && !s->chorded) {
            if (!JS_IsNull(s->to) && !s->not_canceled) mouse_pointer_set_fact(ctx, MOUSE_POINTER_PREVENTED, 1);
            if (document_fully_active(ctx)) popover_light_dismiss_press(ctx, s->target);
        }
        PTR_NEXT(PTR_MOUSE);
    }
    if (s->hdr.stage == PTR_MOUSE) {
        const char *type = kind == ENGINE_POINTER_MOVE ? "mousemove" : kind == ENGINE_POINTER_PRESS ? "mousedown" : "mouseup";
        bool sent;

        if (JS_IsUndefined(s->ev)) ptr_to(ctx, s, MOUSE_POINTER_MOUSE_OVER);
        sent = !mouse_pointer_fact(ctx, MOUSE_POINTER_PREVENTED) && !JS_IsNull(s->to) &&
               (!JS_IsUndefined(s->ev) || kind == ENGINE_POINTER_MOVE || !ptr_is_disabled(ctx, s->to));
        s->focus = true;   /* where no mousedown is dispatched, none is canceled */
        if (sent) {
            if (JS_IsUndefined(s->ev) && kind == ENGINE_POINTER_PRESS) user_activation_notify(ctx);
            if ((r = ptr_fire(ctx, s, type, s->to, &in, out_cb, out_argc))) return r;
            s->focus = s->not_canceled;
        }
        if (kind == ENGINE_POINTER_MOVE) {
            PTR_NEXT(PTR_SELECT);
        } else if (kind == ENGINE_POINTER_RELEASE) {
            /* Chrome releases the capture after mouseup, where §8.5 is stated for pointerup. */
            JS_FreeValue(ctx, s->captured);
            s->captured = mouse_pointer_get(ctx, MOUSE_POINTER_PENDING);
            if (!s->chorded) {
                element_resize_end(ctx);
                scrollbar_press_end(ctx);
                mouse_pointer_set(ctx, MOUSE_POINTER_PENDING, JS_NULL);
                mouse_pointer_set_fact(ctx, MOUSE_POINTER_PREVENTED, 0);
            }
            PTR_NEXT(PTR_SETTLE);
        } else {
            PTR_NEXT(PTR_BAR);
        }
    }
    if (s->hdr.stage == PTR_BAR) {
        if (!s->chorded && !s->listener && !JS_IsNull(s->target) &&
            (r = scrollbar_press_run(ctx, &s->hdr, &s->bar, s->target, &s->act)) != 0) {
            JS_FreeValue(ctx, in);
            return r;
        }
        if (s->bar.on_bar) {
            mouse_pointer_set_fact(ctx, MOUSE_POINTER_CLICKS, 0);
            PTR_NEXT(PTR_CONTEXTMENU);
        } else {
            PTR_NEXT(PTR_RESIZE);
        }
    }
    if (s->hdr.stage == PTR_RESIZE) {
        if (s->focus && !s->chorded && !s->listener && s->act.button == 0 && !JS_IsNull(s->target) &&
            (r = element_resize_press_run(ctx, &s->hdr, &s->resize, s->target, s->act.client_x, s->act.client_y)) != 0) {
            JS_FreeValue(ctx, in);
            return r;
        }
        /* The press that took a corner focuses and selects nothing. */
        if (element_resize_running(ctx)) PTR_NEXT(PTR_CONTEXTMENU);
        else PTR_NEXT(PTR_FOCUS);
    }
    if (s->hdr.stage == PTR_FOCUS) {
        JSValue area = JS_UNDEFINED;

        if (s->focus && s->fphase == 0) {
            /* HTML §6.6 Focus: "User agents should consider focusable areas with non-null tabindex values to be
               click focusable"; Chrome 155 focused a button on the measured click, so every focusable area is.
               The area activated is the target's nearest flat-tree inclusive ancestor that is one, as
               MouseEventManager::HandleMouseFocus walks; with none it is the document's viewport, whose focusing
               clears the focused element as Chrome 155's did (a click on a plain div blurred a focused input, and
               one into a cross-origin frame fired its Window's `focus`). */
            LayoutJob *job = layout_job_take();
            lxb_dom_node_t *n;

            layout_job_enter(job);
            for (n = node_of(s->target); n && n->type == LXB_DOM_NODE_TYPE_ELEMENT; n = flat_tree_parent(n)) {
                area = node_wrap(ctx, n);
                if (focus_focusable_area_exists(ctx, area)) break;
                JS_FreeValue(ctx, area);
                area = JS_UNDEFINED;
            }
            layout_job_leave(job);
            layout_job_release(job);
            s->viewport = JS_IsUndefined(area);
            focus_moves_by_pointer(ctx, s->viewport ? JS_NULL : (JSValueConst)area);
        }
        if (s->focus) {
            JSValue v = in;

            in = JS_UNDEFINED;
            /* The element is read on the first leg only; a resume forwards the parked call's own copy. */
            r = s->viewport ? focus_viewport_run(ctx, &s->fphase, STEP_CB(s->cb), v, out_cb, out_argc)
                            : focus_element_run(ctx, JS_IsUndefined(area) ? (JSValueConst)s->target : (JSValueConst)area, &s->fphase,
                                                STEP_CB(s->cb), v, out_cb, out_argc);
            JS_FreeValue(ctx, area);
            if (r > 0) return r;
            DCHECK(r == 0, "HTML §6.6.4's focusing steps answered a click with neither a park nor a completion");
        }
        PTR_NEXT(PTR_SELECT);
    }
    if (s->hdr.stage == PTR_SELECT) {
        /* A canceled mousedown selects nothing. */
        if ((kind != ENGINE_POINTER_PRESS || (s->focus && !s->chorded)) && (r = ptr_select(ctx, s, &in, out_cb, out_argc)))
            return r;
        if (kind == ENGINE_POINTER_MOVE) PTR_LAST();
        PTR_NEXT(PTR_CONTEXTMENU);
    }
    if (s->hdr.stage == PTR_CONTEXTMENU) {
        if (s->act.button == 2) {
            if (JS_IsUndefined(s->ev)) ptr_to(ctx, s, MOUSE_POINTER_MOUSE_OVER);
            if (!JS_IsNull(s->to)) {
                if ((r = ptr_fire(ctx, s, "contextmenu", s->to, &in, out_cb, out_argc))) return r;
                if (s->not_canceled) context_menu_open(ctx, s->to, s->act.client_x, s->act.client_y);
            }
        }
        if (!s->listener) PTR_LAST();
        /* The listener act's release, at the element its press left the pointer over. */
        s->act.kind = ENGINE_POINTER_RELEASE;
        s->act.buttons = 0;
        JS_FreeValue(ctx, s->target);
        s->target = mouse_pointer_get(ctx, MOUSE_POINTER_PENDING);
        if (JS_IsNull(s->target)) s->target = mouse_pointer_get(ctx, MOUSE_POINTER_HOVER);
        STEP_GOTO(s->hdr.stage, PTR_HIT, &s->fphase, NULL);
        if (!document_fully_active(ctx) || JS_IsNull(s->target)) return ptr_done(ctx, in);
        goto again;
    }
    if (s->hdr.stage == PTR_SETTLE) {
        /* The capture's end shows the element the pointer is over; without one it is the act's, or what stands in for it. */
        if (!s->chorded && !JS_IsNull(s->captured) && !s->listener) {
            if ((r = ptr_hit(ctx, s)) != 0) {
                JS_FreeValue(ctx, in);
                return r;
            }
            mouse_pointer_set(ctx, MOUSE_POINTER_HOVER, s->target);
        } else if (!s->chorded) {
            if (!JS_IsNull(s->captured) && node_is_connected(node_of(step_arg(&s->hdr, 0))))
                mouse_pointer_set(ctx, MOUSE_POINTER_HOVER, step_arg(&s->hdr, 0));   /* a listener act's */
            JS_FreeValue(ctx, s->target);
            s->target = mouse_pointer_get(ctx, MOUSE_POINTER_HOVER);
        }
        PTR_NEXT(PTR_UNCAPTURE);
    }
    if (s->hdr.stage == PTR_UNCAPTURE) {
        r = pointer_capture_run(ctx, &s->capture, ptr_event, s, in, out_cb, out_argc);
        if (r) return r;
        in = JS_UNDEFINED;
        PTR_NEXT(PTR_DISMISS);
    }
    /* Chrome hides the popovers after `mouseup`, where §6.12.2 is stated for `pointerup`. */
    if (s->hdr.stage == PTR_DISMISS) {
        if (!s->chorded && !JS_IsNull(s->target)) {
            r = popover_light_dismiss_release_run(ctx, &s->dismiss, JS_IsNull(s->to) ? s->target : s->to, in, out_cb,
                                                  out_argc);
            in = JS_UNDEFINED;
            if (r > 0) return r;
            DCHECK(r == 0, "a light dismiss threw, where a listener's exception is reported");
        }
        PTR_NEXT(PTR_CLICK);
    }
    if (s->hdr.stage == PTR_CLICK) {
        if (JS_IsUndefined(s->ev)) {
            clicked = ptr_clicked(ctx, s);
            JS_FreeValue(ctx, s->to);
            s->to = clicked != NULL ? node_wrap(ctx, clicked) : JS_NULL;
        }
        if (!JS_IsNull(s->to) && (!JS_IsUndefined(s->ev) || s->act.button != 0 || !ptr_is_disabled(ctx, s->to)) &&
            (r = ptr_fire(ctx, s, s->act.button == 0 ? "click" : "auxclick", s->to, &in, out_cb, out_argc)))
            return r;
        PTR_NEXT(PTR_DBLCLICK);
    }
    if (s->hdr.stage == PTR_DBLCLICK) {
        if (s->act.button == 0 && !JS_IsNull(s->to) && mouse_pointer_fact(ctx, MOUSE_POINTER_CLICKS) == 2 &&
            (!JS_IsUndefined(s->ev) || !ptr_is_disabled(ctx, s->to)) &&
            (r = ptr_fire(ctx, s, "dblclick", s->to, &in, out_cb, out_argc)))
            return r;
        /* The click is over, whatever button it was: another's release still to come has none. */
        mouse_pointer_set(ctx, MOUSE_POINTER_DOWN, JS_NULL);
        mouse_pointer_set_fact(ctx, MOUSE_POINTER_CLICKS, 0);
        if (s->chorded) PTR_LAST();
        /* The element released on may have gone since; the designation followed it. */
        if (!JS_IsNull(s->target) && !node_is_connected(node_of(s->target))) {
            JS_FreeValue(ctx, s->target);
            s->target = mouse_pointer_get(ctx, MOUSE_POINTER_HOVER);
        }
        PTR_NEXT(PTR_SELECTED);
    }
    if (s->hdr.stage == PTR_SELECTED) {
        if (s->selecting == 0 && !s->listener && s->act.button == 0 && mouse_pointer_fact(ctx, MOUSE_POINTER_SELECT_UNIT) != 0) {
            s->selects = true;
            JS_FreeValue(ctx, s->selected);
            s->selected = mouse_pointer_get(ctx, MOUSE_POINTER_SELECTING);
        }
        if ((r = ptr_select(ctx, s, &in, out_cb, out_argc))) return r;
        PTR_NEXT(PTR_PRIMARY);
    }
    if (s->hdr.stage == PTR_PRIMARY) {
        if (s->selects) {
            JS_FreeValue(ctx, in);
            in = JS_UNDEFINED;
            if ((r = primary_selection_run(ctx, &s->hdr, &s->primary, s->selected))) return r;
        }
        /* Blink's HandlePasteGlobalSelection. The middle button opens a link elsewhere. */
        if (s->act.button == 1 && s->focus && !s->listener && !s->pastes && !ptr_on_link(s->to)) {
            JSValue at = focus_key_event_target(ctx);

            if (!JS_IsNull(at) && editor_takes(ctx, at, EDITOR_PASTE_GLOBAL_SELECTION)) {
                editor_begin(ctx, &s->editor, at, EDITOR_PASTE_GLOBAL_SELECTION, JS_UNDEFINED);
                s->pastes = true;
            }
            JS_FreeValue(ctx, at);
        }
        if (s->pastes) {
            JSValue v = in;

            in = JS_UNDEFINED;
            if ((r = editor_run(ctx, &s->hdr, &s->editor, v, out_cb, out_argc))) return r;
        }
        PTR_NEXT(PTR_OUT);
    }
    if (s->hdr.stage == PTR_OUT) {
        r = boundary_event_run(ctx, &s->over, MOUSE_POINTER_OVER, s->target, ptr_event, s, in, out_cb, out_argc);
        if (r) return r;
        in = JS_UNDEFINED;
        PTR_NEXT(PTR_MOUSE_OUT);
    }
    if (s->hdr.stage == PTR_MOUSE_OUT) {
        r = boundary_event_run(ctx, &s->over, MOUSE_POINTER_MOUSE_OVER, s->target, ptr_event, s, in, out_cb, out_argc);
        if (r) return r;
        in = JS_UNDEFINED;
        PTR_LAST();
    }
    DCHECK(s->hdr.stage == PTR_CURSOR, "a pointer act resumed at a stage PTR_STAGES does not name");
    JS_FreeValue(ctx, in);
    if (kind == ENGINE_POINTER_LEAVE) scrollbar_press_over(ctx, JS_NULL, 0);
    /* A corner being dragged keeps the cursor it was taken with. */
    if (s->listener || s->recorded || kind == ENGINE_POINTER_LEAVE || element_resize_running(ctx) || scrollbar_press_holding(ctx))
        return JS_STEP_DONE;
    r = pointer_cursor_run(ctx, &s->hdr, &s->cursor, s->target, s->act.client_x, s->act.client_y,
                           s->act.buttons != 0 && selection_controller_selecting(ctx));
    return r ? r : JS_STEP_DONE;
}

/* A listener act's click: a press and a release at a given element. */
static const JSTrampStepDef click_def = {
    sizeof(PointerState), ptr_step, NULL, 0, .visit = ptr_visit,   /* its completion is undefined */
    .algorithm = "Pointer Events handle native mouse down, handle native mouse up and handle native mouse click",
    .steps = PTR_STEPS,
    .host_steps = 1   /* minted only by mouse_event_manager_click_new, never reachable from page code */
};

static int person_pointer_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    PointerState *s = st;
    const int r = ptr_step(ctx, st, cb_result, out_cb, out_argc);

    if (r == JS_STEP_DONE)
        event_loop_input_turn(ctx, s->act.kind == ENGINE_POINTER_PRESS || s->act.kind == ENGINE_POINTER_RELEASE);
    return r;
}

static const JSTrampStepDef pointer_def = {
    sizeof(PointerState), person_pointer_step, NULL, 0, .visit = ptr_visit,   /* its completion is undefined */
    .algorithm = "the person's pointer act: the hit test, the boundary events, then Pointer Events' native mouse move, "
                 "down or up",
    .steps = PTR_STEPS,
    .host_steps = 1   /* minted only by mouse_event_manager_pointer_flow, never reachable from page code */
};

void mouse_event_manager_init(JSContext *ctx)
{
    DCHECK(g_click_stepid < 0 && g_pointer_stepid < 0, "mouse_event_manager_init ran twice in one agent");
    g_click_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &click_def);
    CHECK(g_click_stepid >= 0, "no step id for a listener act's click");
    agent_state_id("event", &g_click_stepid, "a listener act's click machine (core/input/mouse_event_manager.c)");
    g_pointer_stepid = JS_RegisterStepDef(JS_GetRuntime(ctx), &pointer_def);
    CHECK(g_pointer_stepid >= 0, "no step id for the person's pointer act");
    agent_state_id("event", &g_pointer_stepid, "the person's pointer act machine (core/input/mouse_event_manager.c)");
}

void mouse_event_manager_free(void)
{
    DCHECK(g_click_stepid >= 0 && g_pointer_stepid >= 0,
           "the pointer's machines were released in an agent that never declared them");
    g_click_stepid = -1;   /* the event row's release puts its slots back by hand, as event.c's own do */
    g_pointer_stepid = -1;
}

JSValue mouse_event_manager_click_new(JSContext *ctx)
{
    JSValue fn;

    DCHECK(g_click_stepid >= 0, "a listener act's click was performed before mouse_event_manager_init declared it");
    fn = JS_NewCFunction2(ctx, NULL, "click", 1, JS_CFUNC_step, g_click_stepid);
    CHECK(!JS_IsException(fn), "a listener act's click function could not be allocated");
    return fn;
}

JSValue *mouse_event_manager_pointer_flow(JSContext *ctx, const EnginePointer *a, JSValueConst target)
{
    const double members[ARG_TARGET] = {
        [ARG_KIND] = a->kind, [ARG_CLIENT_X] = a->client_x, [ARG_CLIENT_Y] = a->client_y, [ARG_SCREEN_X] = a->screen_x,
        [ARG_SCREEN_Y] = a->screen_y, [ARG_MOVEMENT_X] = a->movement_x, [ARG_MOVEMENT_Y] = a->movement_y,
        [ARG_BUTTON] = a->button, [ARG_BUTTONS] = a->buttons, [ARG_MODIFIERS] = a->modifiers, [ARG_CLICKS] = a->clicks,
        [ARG_ACT] = a->act };
    JSValue fn, argv[ARG_N];
    JSValue *base;
    int i;

    DCHECK(g_pointer_stepid >= 0, "the person's pointer acted before mouse_event_manager_init declared the machine");
    DCHECK(a->act != 0, "the person's pointer act has no number, which the zone gives each from 1");
    DCHECK(viewport_exists(ctx) || !JS_IsUndefined(target), "the person pointed into a document no window presents");
    fn = JS_NewCFunction2(ctx, NULL, "personPointer", ARG_N, JS_CFUNC_step, g_pointer_stepid);
    CHECK(!JS_IsException(fn), "the person's pointer function could not be allocated");
    for (i = 0; i < ARG_TARGET; i++) argv[i] = JS_NewFloat64(ctx, members[i]);
    argv[ARG_TARGET] = JS_DupValue(ctx, target);
    base = JS_FlowNewCall(ctx, fn, JS_UNDEFINED, ARG_N, (JSValueConst *)argv, false);
    JS_FreeValue(ctx, fn);
    for (i = 0; i < ARG_N; i++) JS_FreeValue(ctx, argv[i]);
    CHECK(base != NULL, "the person's pointer frame could not be allocated");
    return base;
}
