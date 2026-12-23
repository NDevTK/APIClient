/* Pointer Events 4 §11.1 MouseEvent interface (UI Events no longer defines it):

     [Exposed=Window]
     interface MouseEvent : UIEvent {
       constructor(DOMString type, optional MouseEventInit eventInitDict = {});
       readonly attribute long screenX;  readonly attribute long screenY;
       readonly attribute long clientX;  readonly attribute long clientY;
       readonly attribute long layerX;   readonly attribute long layerY;
       readonly attribute boolean ctrlKey, shiftKey, altKey, metaKey;
       readonly attribute short button;  readonly attribute unsigned short buttons;
       readonly attribute EventTarget? relatedTarget;
       boolean getModifierState(DOMString keyArg);
     }; */

/* CSSOM View §10 adds pageX, pageY, x, y, offsetX and offsetY, which are derived, and Pointer Lock 2.0 §6 movementX
   and movementY, which are stored.

   Three facts are held elsewhere: relatedTarget by the Event, whose dispatch retargets it (DOM §2.2, §2.9); the key
   modifier state by ui_event.c, since KeyboardEvent reads the same; the Event and UIEvent attributes by their own
   files. The rest is a slot record under a private Symbol, which is the brand and which the heap delta holds. */
#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/css/css_length.h"
#include "core/dom/element_view.h"
#include "core/dom/node.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/events/input_device_capabilities.h"
#include "core/events/mouse_event.h"
#include "core/events/pointer_event.h"
#include "core/events/ui_event.h"
#include "core/frame/viewport.h"
#include "core/idl_lang_types.h"
#include "core/frame/window_proxy.h"
#include "core/idl_args.h"
#include "core/idl_slots.h"
#include "core/layout/flow_position.h"
#include "core/layout/layout_job.h"
#include "core/realm.h"
#include "solver/metrics.h"
#include "solver/rest_unit.h"

static JSValue   g_key = JS_UNDEFINED;   /* the private Symbol of the slot record */
static JSClassID g_me_class;    /* carries each realm's prototype; no object has this class */
static int       g_ready;
static int       g_ctor_stepid = -1;
static int       g_modifier_state_id = -1;
static int       g_init_mouse_id = -1;
static int       g_offset_id[2] = { -1, -1 };   /* offsetX, offsetY */

JSValue mouse_event_proto(JSContext *ctx)
{
    JSValue proto = JS_GetClassProto(ctx, g_me_class);

    DCHECK(!JS_IsNull(proto),
           "MouseEvent.prototype was asked for in a realm that never ran mouse_event_install_protos");
    return proto;   /* owned */
}

static JSValue md_slots(JSContext *ctx, JSValueConst ev)
{
    JSAtom k;
    JSValue slots;

    DCHECK(g_ready, "a MouseEvent's slots were asked for before mouse_event_init ran");
    if (!JS_IsObject(ev))
        return JS_UNDEFINED;
    k = JS_ValueToAtom(ctx, g_key);
    if (k == JS_ATOM_NULL)
        return JS_UNDEFINED;
    if (JS_GetOwnSlot(ctx, &slots, ev, k) <= 0)   /* an own slot, never a lookup */
        slots = JS_UNDEFINED;
    JS_FreeAtom(ctx, k);
    return slots;
}

bool mouse_event_is(JSContext *ctx, JSValueConst v)
{
    JSValue slots = md_slots(ctx, v);
    bool ok = JS_IsObject(slots);

    JS_FreeValue(ctx, slots);
    return ok;
}

/* The signed half of Web IDL §3.2.4.3's `short`. The declaration, which has no such type, has performed the
   modulo as `unsigned short`. */
static int32_t md_button_fold(uint32_t u)
{
    DCHECK(u <= 0xFFFFu, "`button` reached its fold outside the 16-bit range the declared type produces — the "
                         "modulo is the declaration's half of Web IDL §3.2.4.3 and this is the signed fold that completes "
                         "it");
    return u >= 0x8000u ? (int32_t)u - 0x10000 : (int32_t)u;
}

static int32_t md_button_of(JSContext *ctx, JSValueConst init)
{
    return md_button_fold(ui_event_dict_u32(ctx, init, "button"));
}

/* Writes `button` on the slot record of `ev`, and the `which` that follows from it. */
static void md_set_button(JSContext *ctx, JSValueConst ev, JSValueConst slots, int32_t button)
{
    JS_SetPropertyStr(ctx, (JSValue)slots, "button", JS_NewInt32(ctx, button));
    ui_event_set_which(ctx, ev, JS_NewUint32(ctx, (uint32_t)button + 1));
}

/* An argument the declaration has converted. An absent one is the IDL's default of 0. An unknown one is what
   the page passed, and JS_ToInt32 refuses it.

   Named residual. Not covered: unknown input for an integer of initMouseEvent. Next diff builds: these
   arguments placed on the slots as values, as ui_event_dict_num does for the constructor. Absence shows as:
   `e.initMouseEvent("click", true, true, window, 0, unknown, …)` stopping a dev build. */
static int32_t md_arg_i32(JSContext *ctx, int argc, JSValueConst *argv, int i)
{
    int32_t n = 0;

    if (i < argc && !JS_IsUndefined(argv[i]))
        JS_ToInt32(ctx, &n, argv[i]);
    return n;
}

static uint32_t md_arg_u32(JSContext *ctx, int argc, JSValueConst *argv, int i)
{
    uint32_t n = 0;

    if (i < argc && !JS_IsUndefined(argv[i]))
        JS_ToUint32(ctx, &n, argv[i]);
    return n;
}

static bool md_arg_bool(JSContext *ctx, int argc, JSValueConst *argv, int i)
{
    return i < argc && JS_ToBool(ctx, argv[i]);
}

/* Writes the slots of an event whose Event and UIEvent halves are built, and the event's relatedTarget. Returns
   0, or -1 with the throw live. */
static int md_init_slots(JSContext *ctx, JSValueConst ev, JSValueConst init)
{
    JSValue slots, related;
    JSAtom k;

    DCHECK(g_ready, "a MouseEvent was minted before mouse_event_init declared the interface — the slot key it "
                    "hangs its state off is made there");
    slots = idl_slots_new(ctx);
    k = JS_ValueToAtom(ctx, g_key);
    if (JS_IsException(slots) || k == JS_ATOM_NULL) {
        JS_FreeValue(ctx, slots);
        if (k != JS_ATOM_NULL) JS_FreeAtom(ctx, k);
        return -1;
    }
    /* Branded by the dictionary's conversion, so this read cannot throw. */
    related = event_target_nullable_of_dict(ctx, init, "relatedTarget");
    JS_SetPropertyStr(ctx, slots, "screenX",
                      ui_event_dict_num(ctx, init, "screenX", JS_NewInt32(ctx, 0)));
    JS_SetPropertyStr(ctx, slots, "screenY",
                      ui_event_dict_num(ctx, init, "screenY", JS_NewInt32(ctx, 0)));
    /* Named residual. Not covered: unknown input for clientX or clientY, which these reads refuse, where the
       other members carry it to the slot. md_page_coord adds the scroll offset to these two in C. Next diff
       builds: that sum over an unknown (core/frame/viewport.h), then ui_event_dict_num here. Absence shows as:
       `new MouseEvent("m", {clientX: unknown})` stopping a dev build where screenX does not. */
    JS_SetPropertyStr(ctx, slots, "clientX", JS_NewFloat64(ctx, ui_event_dict_f64(ctx, init, "clientX")));
    JS_SetPropertyStr(ctx, slots, "clientY", JS_NewFloat64(ctx, ui_event_dict_f64(ctx, init, "clientY")));
    /* No dictionary member sets these two. */
    JS_SetPropertyStr(ctx, slots, "layerX", JS_NewInt32(ctx, 0));
    JS_SetPropertyStr(ctx, slots, "layerY", JS_NewInt32(ctx, 0));
    /* Pointer Lock 2.0 §7, with §6's un-initialized 0. */
    JS_SetPropertyStr(ctx, slots, "movementX",
                      ui_event_dict_num(ctx, init, "movementX", JS_NewInt32(ctx, 0)));
    JS_SetPropertyStr(ctx, slots, "movementY",
                      ui_event_dict_num(ctx, init, "movementY", JS_NewInt32(ctx, 0)));
    /* Read as a number, since the fold computes with it. */
    md_set_button(ctx, ev, slots, md_button_of(ctx, init));
    JS_SetPropertyStr(ctx, slots, "buttons",
                      ui_event_dict_num(ctx, init, "buttons", JS_NewUint32(ctx, 0)));
    JS_SetProperty(ctx, (JSValue)ev, k, slots);
    JS_FreeAtom(ctx, k);
    event_set_related_target(ctx, ev, related);
    JS_FreeValue(ctx, related);
    return 0;
}

JSValue mouse_event_new_derived(JSContext *ctx, JSValue proto, JSValueConst type, JSValueConst init,
                                bool trusted)
{
    JSValue ev = ui_event_new_derived(ctx, proto, type, init, trusted);

    if (JS_IsException(ev))
        return ev;
    if (md_init_slots(ctx, ev, init) < 0) {
        JS_FreeValue(ctx, ev);
        return JS_EXCEPTION;
    }
    return ev;
}

JSValue mouse_event_new(JSContext *ctx)
{
    JSValue type = JS_NewString(ctx, ""), ev;

    if (JS_IsException(type))
        return type;
    /* DOM §2.5 create an event: every attribute at its un-initialized value, which an absent dictionary gives. */
    ev = mouse_event_new_derived(ctx, mouse_event_proto(ctx), type, JS_UNDEFINED, /*trusted*/ true);
    JS_FreeValue(ctx, type);
    return ev;
}

enum { MD_SCREEN_X = 0, MD_SCREEN_Y, MD_CLIENT_X, MD_CLIENT_Y, MD_LAYER_X, MD_LAYER_Y, MD_BUTTON, MD_BUTTONS,
       MD_MOVEMENT_X, MD_MOVEMENT_Y };
static const char *const MD_SLOT[] = {
    "screenX", "screenY", "clientX", "clientY", "layerX", "layerY", "button", "buttons",
    "movementX", "movementY",
};

/* Whether the coordinates of `ev` are read as whole pixels, as Chrome 159.0.8154.112 reads those of every event but a
   PointerEvent that is no `click`, `auxclick` or `contextmenu`: the position floored, and offsetX and offsetY rounded.
   Its type is the one it has at the read. */
static bool md_whole_pixels(JSContext *ctx, JSValueConst ev)
{
    return !pointer_event_is_value(ctx, ev) || event_type_is(ctx, ev, "click") || event_type_is(ctx, ev, "auxclick") ||
           event_type_is(ctx, ev, "contextmenu");
}

/* `v`, a coordinate slot's value, floored. Consumed. */
static JSValue md_floor(JSContext *ctx, JSValue v)
{
    JSValue ex = JS_UNDEFINED, r;
    double x = 0.0;

    if (!concolic_is(v)) {
        JS_ToFloat64(ctx, &x, v);
        JS_FreeValue(ctx, v);
        return JS_NewFloat64(ctx, floor(x));
    }
    if (idl_number_of(ctx, IDL_DOUBLE, v, &x)) ex = JS_NewFloat64(ctx, floor(x));
    r = concolic_builtin_hook(ctx, v, "floor", ex);
    JS_FreeValue(ctx, v);
    return r;
}

static JSValue js_md_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue slots = md_slots(ctx, this_val), v;

    DCHECK(magic >= 0 && magic < (int)(sizeof(MD_SLOT) / sizeof(MD_SLOT[0])),
           "a MouseEvent attribute was declared with a magic the slot table does not name");
    if (!JS_IsObject(slots)) {
        JS_FreeValue(ctx, slots);
        return JS_ThrowTypeError(ctx, "a MouseEvent attribute was read on something that is not one");
    }
    v = JS_GetPropertyStr(ctx, slots, MD_SLOT[magic]);
    JS_FreeValue(ctx, slots);
    return magic <= MD_CLIENT_Y && md_whole_pixels(ctx, this_val) ? md_floor(ctx, v) : v;
}

void mouse_event_state_to_init(JSContext *ctx, JSValueConst ev, JSValueConst init)
{
    static const int POSITION[] = { MD_SCREEN_X, MD_SCREEN_Y, MD_CLIENT_X, MD_CLIENT_Y };
    JSValue slots = md_slots(ctx, ev);
    size_t i;

    DCHECK(JS_IsObject(slots), "a MouseEvent's state was read from something that is not one");
    for (i = 0; i < sizeof POSITION / sizeof POSITION[0]; i++)
        JS_SetPropertyStr(ctx, (JSValue)init, MD_SLOT[POSITION[i]],
                          JS_GetPropertyStr(ctx, slots, MD_SLOT[POSITION[i]]));
    JS_FreeValue(ctx, slots);
    ui_event_state_to_init(ctx, ev, init);
}

/* The client coordinate `which` (MD_CLIENT_X or MD_CLIENT_Y) of a MouseEvent. The sums over it run in C, on a number the
   declaration converted; see the residual in md_init_slots. */
static double md_client_px(JSContext *ctx, JSValueConst ev, int which)
{
    JSValue slots = md_slots(ctx, ev), v = JS_GetPropertyStr(ctx, slots, MD_SLOT[which]);
    double client = 0.0;

    JS_FreeValue(ctx, slots);
    DCHECK(JS_IsNumber(v),
           "a MouseEvent's client coordinate slot holds something that is not a number — a value carrying a domain "
           "would be collapsed to its example by the C sum");
    JS_ToFloat64(ctx, &client, v);
    JS_FreeValue(ctx, v);
    return client;
}

/* CSSOM View §10's pageX and pageY: the client coordinate plus the scroll offset of the event's Window. The
   branch on the dispatch flag states the same number, since clientX is relative to the viewport and scrollX is
   the viewport's place in the initial containing block. `magic` is the client coordinate of the axis. offsetX
   calls this and never the attribute, which a page may replace. Answers false for what is no MouseEvent.

   Named residual. Not covered: the offset as it is when the event is made, which Chrome 159 adds then; this
   reads it at each call. Next diff builds: the page coordinates as slots, written with the client ones. Absence
   shows as: a listener that scrolls by 200 and then reads a pageY 200 larger. */
static bool md_page_coord(JSContext *ctx, JSValueConst this_val, int magic, double *out)
{
    JSContext *view;
    double offset;

    DCHECK(magic == MD_CLIENT_X || magic == MD_CLIENT_Y,
           "a §10 page coordinate was declared over a slot that is not one of the two client coordinates its "
           "steps add the scroll offset to");
    if (!mouse_event_is(ctx, this_val)) return false;
    /* "if there is one, or zero otherwise": the event's `view`. A Window whose document is no longer presented
       is a different absence, which viewport_window_scroll answers. */
    view = ui_event_view_realm(ctx, this_val);
    offset = view ? viewport_window_scroll(view, /*vertical*/ magic == MD_CLIENT_Y) : 0.0;
    *out = offset + md_client_px(ctx, this_val, magic);
    return true;
}

static JSValue js_md_get_page(JSContext *ctx, JSValueConst this_val, int magic)
{
    double page;

    if (!md_page_coord(ctx, this_val, magic, &page))
        return JS_ThrowTypeError(ctx, "a MouseEvent attribute was read on something that is not one");
    return JS_NewFloat64(ctx, md_whole_pixels(ctx, this_val) ? floor(page) : page);
}

/* offsetX or offsetY where it is the page coordinate `page`. */
static JSValue md_offset_of_page(JSContext *ctx, JSValueConst ev, double page)
{
    return JS_NewFloat64(ctx, md_whole_pixels(ctx, ev) ? round(page) : page);
}

/* CSSOM View §10's offsetX and offsetY. While the event is dispatched, the coordinate is relative to the
   padding edge of the target, not the current target; otherwise it is pageX. As in Chrome 159.0.8154.112 the point is
   the client one, mapped into the target through the scroll positions and the transforms over it, which §10 ignores.
   The layout question rests between activations on the state's own job.

   A target with no box (a Window, a Document, a Text node, `display: none`) has no padding edge and §10 says
   nothing for it; pageX is the answer, as in Chrome 159. */

/* Named residual. Not covered: an inline target as Chrome 159 measures it, from the border box of the block
   that contains it, less the inline's own border. This takes the inline's first fragment. Next diff builds:
   that box's origin for a target that is a non-replaced inline. Absence shows as: `offsetX` of a click on a
   `<span>` counting from the span and not from its paragraph. */
#define MD_OFFSET_STAGES(X) \
    X(MD_OFFSET_MEASURE, "CSSOM VIEW §10 \"Extensions to the MouseEvent Interface\" offsetX / offsetY " \
                         "(step 1's padding edge, one resting drive per activation)")
enum { IDL_STEP_STAGE_BASE(MD_OFFSET_STAGES) MD_OFFSET_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const MD_OFFSET_STEPS[] = { MD_OFFSET_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    LayoutJob *job;   /* owned; NULL before the first activation */
} MdOffsetState;

static void md_offset_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    MdOffsetState *s = st;

    v->tree(ctx, (void **)&s->job, NULL, 0, &layout_job_step_ops);
}

static int js_md_offset_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv,
                             JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    MdOffsetState *s = st;
    int magic = idl_step_magic(hdr), rc;
    bool matched, boxed = false, done = false;
    lxb_dom_node_t *n;
    LayoutJobDrive d;
    FlowPoint origin;
    JSValue target;
    CssPx off, at[2];
    double page;

    (void)argc; (void)argv; (void)cb_result; (void)out_cb; (void)out_argc;
    STEP_DISPATCH(MD_OFFSET_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(MD_OFFSET_MEASURE);
    if (!md_page_coord(ctx, hdr->this_val, magic, &page)) {
        JS_ThrowTypeError(ctx, "a MouseEvent attribute was read on something that is not one");
        return JS_STEP_ABRUPT;
    }
    /* Step 2, which is also what step 1 subtracts from. */
    if (!event_dispatch_flag(ctx, hdr->this_val)) {
        *presult = md_offset_of_page(ctx, hdr->this_val, page);
        return JS_STEP_DONE;
    }
    target = event_target(ctx, hdr->this_val);
    n = node_of(target);
    JS_FreeValue(ctx, target);
    /* The box test below is asked of elements only. */
    if (n == NULL || n->type != LXB_DOM_NODE_TYPE_ELEMENT) {
        *presult = md_offset_of_page(ctx, hdr->this_val, page);
        return JS_STEP_DONE;
    }
    if (s->job == NULL) {
        s->job = layout_job_take();
        METRIC_ADD(mouse_offset_asks, 1);
    }
    /* A fork the job asked delivers here: its arm is recorded before the drive runs again. */
    rc = layout_job_fork(ctx, hdr, s->job);
    if (rc) return rc;
    rest_unit_begin(REST_UNIT_LAYOUT_WORK);
    layout_job_enter(s->job);
    matched = layout_job_drive_begin_resting(&d) && element_view_box_tests_ask(n);
    if (matched && !element_view_has_box(n)) {
        done = true;
    } else if (matched) {
        boxed = true;
        if (element_view_layout_point_ask(lxb_dom_interface_element(n)) &&
            flow_padding_box_origin_ask(lxb_dom_interface_element(n), &origin)) {
            done = true;
            element_view_layout_point_px(lxb_dom_interface_element(n),
                                         css_px(md_client_px(ctx, hdr->this_val, MD_CLIENT_X)),
                                         css_px(md_client_px(ctx, hdr->this_val, MD_CLIENT_Y)), at);
        } else
            DCHECK(layout_job_drive_spent(&d) || layout_job_drive_pending(&d),
                   "CSSOM VIEW §10's offset coordinate answered \"not yet\" with no question suspended and no "
                   "allowance spent, so its next activation would ask the same thing over the same state for ever");
    }
    layout_job_drive_end(&d);
    layout_job_leave(s->job);
    rest_unit_end();
    if (layout_job_declined(s->job)) {
        rc = layout_job_fork(ctx, hdr, s->job);
        return rc ? rc : JS_STEP_YIELD;
    }
    if (!done) {
        layout_job_rested(s->job);
        METRIC_ADD(mouse_offset_rests, 1);
        return JS_STEP_YIELD;
    }
    if (!boxed) {
        *presult = md_offset_of_page(ctx, hdr->this_val, page);
        return JS_STEP_DONE;
    }
    /* In CssPx, so that a padding edge which depends on the viewport's size makes offsetX a function of it too.
       The client coordinate carries no such fact. */
    off = magic == MD_CLIENT_Y ? css_px_sub(at[1], origin.y) : css_px_sub(at[0], origin.x);
    *presult = md_whole_pixels(ctx, hdr->this_val)
                   ? viewport_env_derived_long(off, JS_NewFloat64(ctx, off.env == CSS_ENV_NONE ? round(off.px)
                                                                                               : floor(off.px + 0.5)))
                   : viewport_env_derived(off, VIEWPORT_LENGTH_NUMBER, idl_member_types("MouseEvent", "offsetX"),
                                          JS_NewFloat64(ctx, off.px));
    return JS_STEP_DONE;
}

static const IdlStepDecl MD_OFFSET_STEP = {
    js_md_offset_step, sizeof(MdOffsetState), md_offset_visit, NULL,
    "CSSOM VIEW §10 \"Extensions to the MouseEvent Interface\" offsetX / offsetY",
    MD_OFFSET_STEPS
};

/* The event's relatedTarget, which dispatch retargets. */
static JSValue js_md_get_related_target(JSContext *ctx, JSValueConst this_val, int magic)
{
    (void)magic;
    if (!mouse_event_is(ctx, this_val))
        return JS_ThrowTypeError(ctx, "MouseEvent.relatedTarget was read on something that is not one");
    return event_related_target(ctx, this_val);
}

/* The four modifier attributes. `magic` indexes the key modifier names. */
enum { MD_CTRL = 0, MD_SHIFT, MD_ALT, MD_META };
static const char *const MD_MODIFIER[] = { "Control", "Shift", "Alt", "Meta" };

static JSValue js_md_get_modifier(JSContext *ctx, JSValueConst this_val, int magic)
{
    DCHECK(magic >= 0 && magic < (int)(sizeof(MD_MODIFIER) / sizeof(MD_MODIFIER[0])),
           "a MouseEvent modifier attribute was declared with a magic the modifier table does not name");
    if (!mouse_event_is(ctx, this_val))
        return JS_ThrowTypeError(ctx, "a MouseEvent modifier attribute was read on something that is not one");
    return JS_NewBool(ctx, ui_event_modifier_state(ctx, this_val, MD_MODIFIER[magic]));
}

static JSValue js_md_get_modifier_state(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                        int magic)
{
    (void)magic;
    if (!mouse_event_is(ctx, this_val))
        return JS_ThrowTypeError(ctx, "MouseEvent.getModifierState called on something that is not one");
    /* Web IDL §3.6's arity check is the declaration's. */
    DCHECK(argc >= 1, "getModifierState's body ran with no keyArg");
    return ui_event_get_modifier_state(ctx, this_val, argv[0]);
}

/* Pointer Events 4 §16.1 Initializers for interface MouseEvent:

     undefined initMouseEvent(DOMString typeArg,
       optional boolean bubblesArg = false,   optional boolean cancelableArg = false,
       optional Window? viewArg = null,       optional long detailArg = 0,
       optional long screenXArg = 0,          optional long screenYArg = 0,
       optional long clientXArg = 0,          optional long clientYArg = 0,
       optional boolean ctrlKeyArg = false,   optional boolean altKeyArg = false,
       optional boolean shiftKeyArg = false,  optional boolean metaKeyArg = false,
       optional short buttonArg = 0,          optional EventTarget? relatedTargetArg = null); */
/* `Window?` and `EventTarget?` are two interfaces that no class id names, so the declaration gives each
   position its own predicate. `short` is declared by its width and folded in the body. */
static const IdlArgType MD_INIT_MOUSE_ARGS[15] = {
    IDL_DOMSTRING, IDL_BOOLEAN, IDL_BOOLEAN, IDL_INTERFACE_NULLABLE /* Window? */, IDL_LONG,
    IDL_LONG, IDL_LONG, IDL_LONG, IDL_LONG,
    IDL_BOOLEAN, IDL_BOOLEAN, IDL_BOOLEAN, IDL_BOOLEAN,
    IDL_UNSIGNED_SHORT /* `short`, folded below */, IDL_INTERFACE_NULLABLE /* EventTarget? */,
};

/* Which argument sets which key modifier: the order is ctrl, alt, shift, meta. */
static const struct { int arg; int modifier; } MD_INIT_MOUSE_MODIFIERS[] = {
    { 9, MD_CTRL }, { 10, MD_ALT }, { 11, MD_SHIFT }, { 12, MD_META },
};

static JSValue js_md_init_mouse_event(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                      int magic)
{
    JSValue view, related, slots;
    unsigned i;

    (void)magic;
    if (!mouse_event_is(ctx, this_val))
        return JS_ThrowTypeError(ctx, "initMouseEvent called on something that is not a MouseEvent");
    DCHECK(argc >= 1, "initMouseEvent's body ran with no typeArg");
    /* The conversions, which include both interface positions, ran before this body, so they throw even for an
       event being dispatched. Both values are consumed below. */
    DCHECK(argc > 14, "initMouseEvent's `viewArg` and `relatedTargetArg` both declare Pointer Events 4 §16.1's "
                      "own `= null`, so §3.6 step 16.1 extends the conversion to the last of them and the body "
                      "is handed every position for every call");
    view = JS_DupValue(ctx, argv[3]);
    related = JS_DupValue(ctx, argv[14]);
    /* As initUIEvent(), whose early return leaves an event being dispatched as it is. */
    if (!ui_event_reinit(ctx, this_val, argv[0], md_arg_bool(ctx, argc, argv, 1),
                         md_arg_bool(ctx, argc, argv, 2), view)) {
        JS_FreeValue(ctx, related);
        return JS_UNDEFINED;
    }
    ui_event_set_detail(ctx, this_val, md_arg_i32(ctx, argc, argv, 4));
    slots = md_slots(ctx, this_val);
    DCHECK(JS_IsObject(slots), "initMouseEvent passed its brand check and then found no MouseEvent slot record");
    JS_SetPropertyStr(ctx, slots, "screenX", JS_NewInt32(ctx, md_arg_i32(ctx, argc, argv, 5)));
    JS_SetPropertyStr(ctx, slots, "screenY", JS_NewInt32(ctx, md_arg_i32(ctx, argc, argv, 6)));
    JS_SetPropertyStr(ctx, slots, "clientX", JS_NewInt32(ctx, md_arg_i32(ctx, argc, argv, 7)));
    JS_SetPropertyStr(ctx, slots, "clientY", JS_NewInt32(ctx, md_arg_i32(ctx, argc, argv, 8)));
    md_set_button(ctx, this_val, slots, md_button_fold(md_arg_u32(ctx, argc, argv, 13)));
    JS_SetPropertyStr(ctx, slots, "buttons", JS_NewUint32(ctx, 0));   /* as Chrome 159.0.8154.112 */
    JS_FreeValue(ctx, slots);
    for (i = 0; i < sizeof(MD_INIT_MOUSE_MODIFIERS) / sizeof(MD_INIT_MOUSE_MODIFIERS[0]); i++)
        ui_event_set_modifier_state(ctx, this_val, MD_MODIFIER[MD_INIT_MOUSE_MODIFIERS[i].modifier],
                                    md_arg_bool(ctx, argc, argv, MD_INIT_MOUSE_MODIFIERS[i].arg));
    /* The members no argument names (layerX, layerY, movementX, movementY) keep their values. */
    event_set_related_target(ctx, this_val, related);
    JS_FreeValue(ctx, related);
    return JS_UNDEFINED;
}

/* The constructor's dictionary, in Web IDL §3.2.17's read order: each inherited level first, and each level's
   members by name. The levels are spliced from the headers of the interfaces that declare them. */
static const IdlArgType MD_CTOR_ARGS[2] = { IDL_DOMSTRING, IDL_DICT };
static const IdlDictMember MD_INIT[] = {
    UI_EVENT_INIT_MEMBERS,
    EVENT_MODIFIER_INIT_MEMBERS,
    MOUSE_EVENT_INIT_MEMBERS,
};

static JSValue js_md_ctor(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    (void)magic;
    DCHECK(argc >= 1, "the MouseEvent constructor body ran with no type argument — §3.6 step 5 is the "
                      "declaration's and throws before any body is entered");
    /* an event the page constructs is untrusted */
    return mouse_event_new_derived(ctx, mouse_event_proto(ctx), argv[0], argc > 1 ? argv[1] : JS_UNDEFINED,
                                   /*trusted*/ false);
}

/* MouseEvent.prototype's attributes.

   Named residual. Not covered: `fromElement` and `toElement`, which Chrome 159 has on MouseEvent, and a value of
   layerX and layerY, which it computes from the target's nearest self-painting layer and which are 0 here. Next
   diff builds: the two element getters over relatedTarget and target, then the layer's origin. Absence shows as:
   `e.toElement || e.relatedTarget` reading undefined first, and a canvas that draws at `e.layerX` drawing at 0. */
static const JSCFunctionListEntry js_md_proto[] = {
    JS_CGETSET_MAGIC_DEF("screenX", js_md_get, NULL, MD_SCREEN_X),
    JS_CGETSET_MAGIC_DEF("screenY", js_md_get, NULL, MD_SCREEN_Y),
    JS_CGETSET_MAGIC_DEF("clientX", js_md_get, NULL, MD_CLIENT_X),
    JS_CGETSET_MAGIC_DEF("clientY", js_md_get, NULL, MD_CLIENT_Y),
    /* CSSOM View §10: x and y return clientX and clientY. */
    JS_CGETSET_MAGIC_DEF("x", js_md_get, NULL, MD_CLIENT_X),
    JS_CGETSET_MAGIC_DEF("y", js_md_get, NULL, MD_CLIENT_Y),
    /* `magic` is the client coordinate of the axis. */
    JS_CGETSET_MAGIC_DEF("pageX", js_md_get_page, NULL, MD_CLIENT_X),
    JS_CGETSET_MAGIC_DEF("pageY", js_md_get_page, NULL, MD_CLIENT_Y),
    /* offsetX and offsetY are step machines, installed by mouse_event_install_protos. */
    JS_CGETSET_MAGIC_DEF("movementX", js_md_get, NULL, MD_MOVEMENT_X),
    JS_CGETSET_MAGIC_DEF("movementY", js_md_get, NULL, MD_MOVEMENT_Y),
    JS_CGETSET_MAGIC_DEF("layerX", js_md_get, NULL, MD_LAYER_X),
    JS_CGETSET_MAGIC_DEF("layerY", js_md_get, NULL, MD_LAYER_Y),
    JS_CGETSET_MAGIC_DEF("button", js_md_get, NULL, MD_BUTTON),
    JS_CGETSET_MAGIC_DEF("buttons", js_md_get, NULL, MD_BUTTONS),
    JS_CGETSET_MAGIC_DEF("ctrlKey", js_md_get_modifier, NULL, MD_CTRL),
    JS_CGETSET_MAGIC_DEF("shiftKey", js_md_get_modifier, NULL, MD_SHIFT),
    JS_CGETSET_MAGIC_DEF("altKey", js_md_get_modifier, NULL, MD_ALT),
    JS_CGETSET_MAGIC_DEF("metaKey", js_md_get_modifier, NULL, MD_META),
    JS_CGETSET_MAGIC_DEF("relatedTarget", js_md_get_related_target, NULL, 0),
};

void mouse_event_init(JSContext *ctx)
{
    JSClassDef d = { "MouseEvent" };
    static const IdlArgType MODIFIER_STATE_ARGS[1] = { IDL_DOMSTRING };

    DCHECK(!g_ready, "mouse_event_init ran twice — the interface is declared once per AGENT");
    g_key = JS_NewPrivateSymbol(ctx, "mouseEventSlots");
    CHECK(!JS_IsException(g_key), "the MouseEvent slot key allocation failed");
    JS_NewClassID(JS_GetRuntime(ctx), &g_me_class);
    JS_NewClass(JS_GetRuntime(ctx), g_me_class, &d);
    /* Declared with the agent: a member id minted by a realm's install would come after the pool is sealed. */
    g_modifier_state_id = idl_method_id(ctx, MODIFIER_STATE_ARGS, 1, js_md_get_modifier_state, 0);
    g_offset_id[0] = idl_getter_id_step(ctx, &MD_OFFSET_STEP, MD_CLIENT_X);
    g_offset_id[1] = idl_getter_id_step(ctx, &MD_OFFSET_STEP, MD_CLIENT_Y);
    g_init_mouse_id = idl_method_id(ctx, MD_INIT_MOUSE_ARGS, 15, js_md_init_mouse_event, 0);
    idl_optional_from(1);   /* every argument but typeArg */
    idl_arg_iface(3, window_proxy_is_window, "Window");
    idl_arg_default(3, IDL_DEFAULT_NULL, NULL);
    idl_arg_iface(14, event_target_is_value, "EventTarget");
    idl_arg_default(14, IDL_DEFAULT_NULL, NULL);
    g_ctor_stepid = idl_method_id_dict(ctx, MD_CTOR_ARGS, 2, MD_INIT,
                                       (int)(sizeof(MD_INIT) / sizeof(MD_INIT[0])), js_md_ctor, 0);
    idl_optional_from(1);   /* eventInitDict is optional */
    /* The class of `sourceCapabilities`; `view` and `relatedTarget` carry predicates of their own. */
    idl_iface_brand(input_device_capabilities_class());
    g_ready = 1;
    /* Released by core/platform.c's `event` row, through event_free. */
    agent_state_flag("event", &g_ready,
                     "Pointer Events 4 §11.1 MouseEvent interface's declaration latch");
    agent_state_class("event", &g_me_class,
                      "Pointer Events 4 §11.1 MouseEvent interface's class, held for its per-realm prototype slot");
    agent_state_value("event", &g_key,
                      "the private Symbol Pointer Events 4 §11.1 MouseEvent interface's slot record hangs off");
    agent_state_id("event", &g_ctor_stepid,
                   "Pointer Events 4 §11.1 MouseEvent interface's `constructor(DOMString type, optional "
                   "MouseEventInit eventInitDict = {})`");
    agent_state_id("event", &g_modifier_state_id,
                   "Pointer Events 4 §11.1 MouseEvent interface's `getModifierState(DOMString keyArg)` — this "
                   "interface's OWN declaration of it, which is what makes calling KeyboardEvent's on a MouseEvent "
                   "a TypeError");
    agent_state_id("event", &g_offset_id[0], "CSSOM VIEW §10's MouseEvent `offsetX` getter");
    agent_state_id("event", &g_offset_id[1], "CSSOM VIEW §10's MouseEvent `offsetY` getter");
    agent_state_id("event", &g_init_mouse_id,
                   "Pointer Events 4 §16.1 Initializers for interface MouseEvent's `initMouseEvent(...)`");
    realm_declare_intrinsic(mouse_event_install_protos);
}

void mouse_event_install_protos(JSContext *ctx)
{
    JSValue proto, prev, base, ctor, global;

    DCHECK(g_ready, "a realm asked for MouseEvent before mouse_event_init declared it");
    prev = JS_GetClassProto(ctx, g_me_class);
    DCHECK(JS_IsNull(prev), "mouse_event_install_protos ran twice in one realm");
    JS_FreeValue(ctx, prev);
    base = ui_event_proto(ctx);
    proto = JS_NewObjectProto(ctx, base);
    JS_FreeValue(ctx, base);
    CHECK(!JS_IsException(proto), "MouseEvent.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "MouseEvent");
    idl_install_members(ctx, proto, js_md_proto);
    idl_install_method(ctx, proto, "getModifierState", g_modifier_state_id);
    idl_install_method(ctx, proto, "initMouseEvent", g_init_mouse_id);
    idl_install_accessor_step(ctx, proto, "offsetX", g_offset_id[0], -1);
    idl_install_accessor_step(ctx, proto, "offsetY", g_offset_id[1], -1);
    JS_SetClassProto(ctx, g_me_class, JS_DupValue(ctx, proto));

    ctor = idl_step_constructor(ctx, "MouseEvent", g_ctor_stepid);
    CHECK(!JS_IsException(ctor), "the MouseEvent interface object could not be allocated");
    JS_SetConstructor(ctx, ctor, proto);
    JS_FreeValue(ctx, proto);
    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "MouseEvent", ctor);
    JS_FreeValue(ctx, global);
}

void mouse_event_free(JSRuntime *rt)
{
    DCHECK(g_ready, "Pointer Events 4 §11.1 MouseEvent interface was released in an agent that never declared it — "
                    "event_init declares every Event subclass on the one unconditional pass");
    JS_FreeValueRT(rt, g_key);   /* the prototypes go with their realms */
    g_key = JS_UNDEFINED;
    g_ready = 0;
    g_me_class = 0;
    g_ctor_stepid = g_modifier_state_id = g_init_mouse_id = g_offset_id[0] = g_offset_id[1] = -1;
}
