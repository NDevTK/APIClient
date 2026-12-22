/* Pointer Events 4 §3.1 PointerEvent interface:

     [Exposed=Window]
     interface PointerEvent : MouseEvent {
       constructor(DOMString type, optional PointerEventInit eventInitDict = {});
       readonly attribute long pointerId;
       readonly attribute double width;            readonly attribute double height;
       readonly attribute float pressure;          readonly attribute float tangentialPressure;
       readonly attribute long tiltX;              readonly attribute long tiltY;
       readonly attribute long twist;
       readonly attribute double altitudeAngle;    readonly attribute double azimuthAngle;
       readonly attribute DOMString pointerType;   readonly attribute boolean isPrimary;
       readonly attribute long persistentDeviceId;
       [SecureContext] sequence<PointerEvent> getCoalescedEvents();
       sequence<PointerEvent> getPredictedEvents();
     }; */

/* The attributes and the two event lists are a slot record under a private Symbol, which is the brand and which
   the heap delta holds. The Event, UIEvent and MouseEvent halves are their own files'. Pointer Events is not in
   engine/specindex, so every section number here names the standard. */
#include <math.h>
#include <stdbool.h>
#include <stdint.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/events/input_device_capabilities.h"
#include "core/events/event.h"
#include "core/events/keyboard_event.h"
#include "core/events/mouse_event.h"
#include "core/events/pointer_event.h"
#include "core/events/ui_event.h"
#include "core/frame/window_proxy.h"
#include "core/idl_args.h"
#include "core/idl_slots.h"
#include "core/realm.h"

static JSValue   g_key = JS_UNDEFINED;   /* the private Symbol of the slot record */
static JSClassID g_pe_class;    /* carries each realm's prototype; no object has this class */
static int       g_ready;
static int       g_ctor_stepid = -1;
static int       g_coalesced_id = -1;
static int       g_predicted_id = -1;

JSValue pointer_event_proto(JSContext *ctx)
{
    JSValue proto = JS_GetClassProto(ctx, g_pe_class);

    DCHECK(!JS_IsNull(proto),
           "PointerEvent.prototype was asked for in a realm that never ran pointer_event_install_protos");
    return proto;   /* owned */
}

static JSValue pe_slots(JSContext *ctx, JSValueConst ev)
{
    JSAtom k;
    JSValue slots;

    DCHECK(g_ready, "a PointerEvent's slots were asked for before pointer_event_init ran");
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

bool pointer_event_is_value(JSContext *ctx, JSValueConst v)
{
    JSValue slots = pe_slots(ctx, v);
    bool ok = JS_IsObject(slots);

    JS_FreeValue(ctx, slots);
    return ok;
}

/* ---- Pointer Events 4 §3.1.5 Converting between tiltX / tiltY and altitudeAngle / azimuthAngle --------------- */

/* altitudeAngle's value where no tilt or angle is reported, which is also what a dictionary without it gives. */
#define PE_ALTITUDE_UNINITIALIZED (M_PI / 2.0)
#define PE_RAD_TO_DEG             (180.0 / M_PI)
#define PE_DEG_TO_RAD             (M_PI / 180.0)

/* ECMAScript's Math.round, which Pointer Events 4 §3.1.5 names. It rounds a half towards +∞ where C's round()
   goes away from zero. The operand is within [-90, 90], where this sum is exact. */
static double pe_math_round(double x)
{
    return floor(x + 0.5);
}

/* Pointer Events 4 §3.1.5's tilt2spherical, branch for branch. Degrees in, radians out. */
static void pe_tilt_to_spherical(double tilt_x_deg, double tilt_y_deg, double *altitude, double *azimuth)
{
    double tilt_x_rad = tilt_x_deg * PE_DEG_TO_RAD;
    double tilt_y_rad = tilt_y_deg * PE_DEG_TO_RAD;
    double az = 0.0, alt;

    if (tilt_x_deg == 0.0) {
        if (tilt_y_deg > 0.0)       az = M_PI / 2.0;
        else if (tilt_y_deg < 0.0)  az = 3.0 * M_PI / 2.0;
    } else if (tilt_y_deg == 0.0) {
        if (tilt_x_deg < 0.0)       az = M_PI;
    } else if (fabs(tilt_x_deg) == 90.0 || fabs(tilt_y_deg) == 90.0) {
        az = 0.0;   /* "not enough information to calculate azimuth" */
    } else {
        az = atan2(tan(tilt_y_rad), tan(tilt_x_rad));
        if (az < 0.0)
            az += 2.0 * M_PI;
    }

    if (fabs(tilt_x_deg) == 90.0 || fabs(tilt_y_deg) == 90.0)
        alt = 0.0;
    else if (tilt_x_deg == 0.0)
        alt = M_PI / 2.0 - fabs(tilt_y_rad);
    else if (tilt_y_deg == 0.0)
        alt = M_PI / 2.0 - fabs(tilt_x_rad);
    else
        alt = atan(1.0 / sqrt(pow(tan(tilt_x_rad), 2.0) + pow(tan(tilt_y_rad), 2.0)));

    *altitude = alt;
    *azimuth = az;
}

/* Pointer Events 4 §3.1.5's spherical2tilt. Radians in, rounded degrees out. */
static void pe_spherical_to_tilt(double altitude, double azimuth, double *tilt_x_deg, double *tilt_y_deg)
{
    double tilt_x_rad = 0.0, tilt_y_rad = 0.0;

    if (altitude == 0.0) {
        /* The pen lies in the X-Y plane: four axes and four quadrants. Any other azimuth leaves both at zero. */
        if (azimuth == 0.0 || azimuth == 2.0 * M_PI)  tilt_x_rad = M_PI / 2.0;
        if (azimuth == M_PI / 2.0)                    tilt_y_rad = M_PI / 2.0;
        if (azimuth == M_PI)                          tilt_x_rad = -M_PI / 2.0;
        if (azimuth == 3.0 * M_PI / 2.0)              tilt_y_rad = -M_PI / 2.0;
        if (azimuth > 0.0 && azimuth < M_PI / 2.0) {
            tilt_x_rad = M_PI / 2.0;  tilt_y_rad = M_PI / 2.0;
        }
        if (azimuth > M_PI / 2.0 && azimuth < M_PI) {
            tilt_x_rad = -M_PI / 2.0; tilt_y_rad = M_PI / 2.0;
        }
        if (azimuth > M_PI && azimuth < 3.0 * M_PI / 2.0) {
            tilt_x_rad = -M_PI / 2.0; tilt_y_rad = -M_PI / 2.0;
        }
        if (azimuth > 3.0 * M_PI / 2.0 && azimuth < 2.0 * M_PI) {
            tilt_x_rad = M_PI / 2.0;  tilt_y_rad = -M_PI / 2.0;
        }
    } else {
        double tan_alt = tan(altitude);

        tilt_x_rad = atan(cos(azimuth) / tan_alt);
        tilt_y_rad = atan(sin(azimuth) / tan_alt);
    }
    *tilt_x_deg = pe_math_round(tilt_x_rad * PE_RAD_TO_DEG);
    *tilt_y_deg = pe_math_round(tilt_y_rad * PE_RAD_TO_DEG);
}

/* ---- the slot record ------------------------------------------------------------------------------------- */

enum { PE_POINTER_ID = 0, PE_WIDTH, PE_HEIGHT, PE_PRESSURE, PE_TANGENTIAL_PRESSURE, PE_TILT_X, PE_TILT_Y,
       PE_TWIST, PE_ALTITUDE_ANGLE, PE_AZIMUTH_ANGLE, PE_POINTER_TYPE, PE_IS_PRIMARY,
       PE_PERSISTENT_DEVICE_ID };
static const char *const PE_SLOT[] = {
    "pointerId", "width", "height", "pressure", "tangentialPressure", "tiltX", "tiltY",
    "twist", "altitudeAngle", "azimuthAngle", "pointerType", "isPrimary",
    "persistentDeviceId",
};
/* The two event lists have no attribute, so they have no row above. */
static const char *const PE_COALESCED = "coalescedEvents";
static const char *const PE_PREDICTED = "predictedEvents";

/* Whether the page supplied a member with no IDL default (Web IDL §3.2.17 step 4.1.4). An explicit `undefined`
   is an absent member. */
static bool pe_dict_has(JSContext *ctx, JSValueConst init, const char *name)
{
    JSValue v = idl_dict_get(ctx, init, name);
    bool present = !JS_IsUndefined(v);

    JS_FreeValue(ctx, v);
    return present;
}

/* A numeric member whose attribute's un-initialized value is not zero: width and height are 1, altitudeAngle is
   π/2. An event built with no dictionary, or by the user agent, never had the dictionary's defaults placed. The
   first answers a caller that computes with the number, the second one that stores the value. */
static double pe_dict_f64_or(JSContext *ctx, JSValueConst init, const char *name, double uninitialized)
{
    return pe_dict_has(ctx, init, name) ? ui_event_dict_f64(ctx, init, name) : uninitialized;
}

static JSValue pe_dict_num_or(JSContext *ctx, JSValueConst init, const char *name, double uninitialized)
{
    return ui_event_dict_num(ctx, init, name, JS_NewFloat64(ctx, uninitialized));
}

/* Pointer Events 4 §3.1's event constructing steps: a copy of a `sequence<PointerEvent>` member. An absent one
   is the empty list, the IDL's `= []`, which no IdlDictDefault row can place. A new owned Array.

   Named residual. Not covered: unknown input for either list, which Web IDL §3.2.21's conversion passes on as
   itself; its length is refused below, and a release build goes on with that TypeError pending. Next diff
   builds: IDL_CONCOLIC_FORKS for this type (core/idl_args.h), as `sequence<object>` has. Absence shows as: `new
   PointerEvent("m", {coalescedEvents: unknown})` stopping a dev build. */
static JSValue pe_event_list_of(JSContext *ctx, JSValueConst init, const char *name)
{
    JSValue src = idl_dict_get(ctx, init, name), out = JS_NewArray(ctx);
    uint32_t i, n = 0;
    JSValue len;

    if (JS_IsException(out)) {
        JS_FreeValue(ctx, src);
        return out;
    }
    if (!JS_IsObject(src)) {
        JS_FreeValue(ctx, src);
        return out;
    }
    len = JS_GetPropertyStr(ctx, src, "length");
    if (JS_ToUint32(ctx, &n, len) < 0)
        n = 0;
    JS_FreeValue(ctx, len);
    for (i = 0; i < n; i++)
        JS_DefinePropertyValueUint32(ctx, out, i, JS_GetPropertyUint32(ctx, src, i), JS_PROP_C_W_E);
    JS_FreeValue(ctx, src);
    return out;
}

/* Pointer Events 4 §3.1.5 where a page supplies one of the two sets: the other is computed from it. With both
   sets, or neither, nothing is converted. The absent member of a supplied set takes its un-initialized value
   first, so `{azimuthAngle: 1}` answers a tilt of 0, 0. The standard does not say when the conversion runs;
   Chrome 159 runs it so.

   Named residual. Not covered: unknown input for one of these four members, which this arithmetic in C refuses.
   Next diff builds: the conversion as an operation over unknown operands (concolic_new_derived,
   solver/concolic.h), after which these reads store values as the others do. Absence shows as: `{tiltX:
   unknown}` stopping a dev build where `{pressure: unknown}` does not. */

/* Named residual. Not covered: a tilt or an angle outside its range, which Chrome 159 moves into the range
   before it converts. Next diff builds: the range transforms of Blink's core/events/pointer_event_util.cc, by
   remainder and not by its loops, applied to the operands and never to the attributes read back. Absence shows
   as: `new PointerEvent("m", {altitudeAngle: 5}).tiltX` answering other than 74. */
static void pe_orientation(JSContext *ctx, JSValueConst init, double *tilt_x, double *tilt_y,
                           double *altitude, double *azimuth)
{
    bool has_tilt = pe_dict_has(ctx, init, "tiltX") || pe_dict_has(ctx, init, "tiltY");
    bool has_angle = pe_dict_has(ctx, init, "altitudeAngle") || pe_dict_has(ctx, init, "azimuthAngle");

    /* The un-initialized values first, so a set given by one member has the other to convert from. */
    *tilt_x = (double)ui_event_dict_i32(ctx, init, "tiltX");
    *tilt_y = (double)ui_event_dict_i32(ctx, init, "tiltY");
    *altitude = pe_dict_f64_or(ctx, init, "altitudeAngle", PE_ALTITUDE_UNINITIALIZED);
    *azimuth = ui_event_dict_f64(ctx, init, "azimuthAngle");
    if (has_tilt && !has_angle)
        pe_tilt_to_spherical(*tilt_x, *tilt_y, altitude, azimuth);
    else if (has_angle && !has_tilt)
        pe_spherical_to_tilt(*altitude, *azimuth, tilt_x, tilt_y);
}

/* Writes the slots of an event whose Event, UIEvent and MouseEvent halves are built. Returns 0, or -1 with the
   throw live. */
static int pe_init_slots(JSContext *ctx, JSValueConst ev, JSValueConst init)
{
    JSValue slots, coalesced, predicted;
    JSAtom k;
    double tilt_x, tilt_y, altitude, azimuth;

    DCHECK(g_ready, "a PointerEvent was minted before pointer_event_init declared the interface — the slot key "
                    "it hangs its state off is made there");
    slots = idl_slots_new(ctx);
    k = JS_ValueToAtom(ctx, g_key);
    if (JS_IsException(slots) || k == JS_ATOM_NULL) {
        JS_FreeValue(ctx, slots);
        if (k != JS_ATOM_NULL) JS_FreeAtom(ctx, k);
        return -1;
    }
    coalesced = pe_event_list_of(ctx, init, PE_COALESCED);
    predicted = pe_event_list_of(ctx, init, PE_PREDICTED);
    if (JS_IsException(coalesced) || JS_IsException(predicted)) {
        JS_FreeValue(ctx, coalesced);
        JS_FreeValue(ctx, predicted);
        JS_FreeValue(ctx, slots);
        JS_FreeAtom(ctx, k);
        return -1;
    }
    pe_orientation(ctx, init, &tilt_x, &tilt_y, &altitude, &azimuth);
    JS_SetPropertyStr(ctx, slots, PE_SLOT[PE_POINTER_ID],
                      ui_event_dict_num(ctx, init, "pointerId", JS_NewInt32(ctx, 0)));
    JS_SetPropertyStr(ctx, slots, PE_SLOT[PE_WIDTH], pe_dict_num_or(ctx, init, "width", 1.0));
    JS_SetPropertyStr(ctx, slots, PE_SLOT[PE_HEIGHT], pe_dict_num_or(ctx, init, "height", 1.0));
    /* The two `float` members were rounded to single precision by their conversion. */
    JS_SetPropertyStr(ctx, slots, PE_SLOT[PE_PRESSURE],
                      ui_event_dict_num(ctx, init, "pressure", JS_NewFloat64(ctx, 0.0)));
    JS_SetPropertyStr(ctx, slots, PE_SLOT[PE_TANGENTIAL_PRESSURE],
                      ui_event_dict_num(ctx, init, "tangentialPressure", JS_NewFloat64(ctx, 0.0)));
    JS_SetPropertyStr(ctx, slots, PE_SLOT[PE_TILT_X], JS_NewInt32(ctx, (int32_t)tilt_x));
    JS_SetPropertyStr(ctx, slots, PE_SLOT[PE_TILT_Y], JS_NewInt32(ctx, (int32_t)tilt_y));
    JS_SetPropertyStr(ctx, slots, PE_SLOT[PE_TWIST],
                      ui_event_dict_num(ctx, init, "twist", JS_NewInt32(ctx, 0)));
    JS_SetPropertyStr(ctx, slots, PE_SLOT[PE_ALTITUDE_ANGLE], JS_NewFloat64(ctx, altitude));
    JS_SetPropertyStr(ctx, slots, PE_SLOT[PE_AZIMUTH_ANGLE], JS_NewFloat64(ctx, azimuth));
    /* The empty string is also the value for a device type that cannot be detected. */
    JS_SetPropertyStr(ctx, slots, PE_SLOT[PE_POINTER_TYPE],
                      pe_dict_has(ctx, init, "pointerType") ? idl_dict_get(ctx, init, "pointerType")
                                                            : JS_NewString(ctx, ""));
    JS_SetPropertyStr(ctx, slots, PE_SLOT[PE_IS_PRIMARY],
                      JS_NewBool(ctx, idl_dict_bool(ctx, init, "isPrimary")));
    JS_SetPropertyStr(ctx, slots, PE_SLOT[PE_PERSISTENT_DEVICE_ID],
                      ui_event_dict_num(ctx, init, "persistentDeviceId", JS_NewInt32(ctx, 0)));
    JS_SetPropertyStr(ctx, slots, PE_COALESCED, coalesced);
    JS_SetPropertyStr(ctx, slots, PE_PREDICTED, predicted);
    JS_SetProperty(ctx, (JSValue)ev, k, slots);
    JS_FreeAtom(ctx, k);
    return 0;
}

static JSValue pointer_event_new_derived(JSContext *ctx, JSValue proto, JSValueConst type, JSValueConst init,
                                         bool trusted)
{
    JSValue ev = mouse_event_new_derived(ctx, proto, type, init, trusted);

    if (JS_IsException(ev))
        return ev;
    if (pe_init_slots(ctx, ev, init) < 0) {
        JS_FreeValue(ctx, ev);
        return JS_EXCEPTION;
    }
    return ev;
}

/* `underlying` is the event whose detail and modifiers, and as a MouseEvent whose position, the event copies, or
   JS_UNDEFINED. */
static JSValue pe_new_synthetic(JSContext *ctx, const char *type, JSValueConst view, bool not_trusted,
                                JSValueConst underlying)
{
    JSValue init, t, ev;

    DCHECK(g_ready, "HTML §8.1.8.3 \"Event firing\"'s fire a synthetic pointer event ran before "
                    "pointer_event_init declared the interface — step 1 creates an event using PointerEvent "
                    "and its slot key is made there");
    DCHECK(type != NULL && *type,
           "HTML §8.1.8.3 \"Event firing\"'s fire a synthetic pointer event was given no event name — step 2 "
           "initializes the type attribute to the name the caller fires, and there is no unnamed one");
    DCHECK(JS_IsNull(view) || window_proxy_is_window(ctx, view),
           "HTML §8.1.8.3 \"Event firing\"'s fire a synthetic pointer event was given a `view` that is neither "
           "a Window nor null — step 7 initializes it to the TARGET's node document's Window object, and null "
           "is the spec's own answer when that document has none");
    /* The converted dictionary `new PointerEvent(type, init)` would arrive with, so this event and a page's are
       built one way. HTML §8.1.8.3's steps 6 and 8 ask for the state of the key input device, whose keys are
       all up: an absent member says so. No step sets pointerId, and Pointer Events 4 §3.1 reserves -1 for an
       event no pointing device generated. */
    init = idl_slots_new(ctx);
    if (JS_IsException(init))
        return init;
    JS_SetPropertyStr(ctx, init, "bubbles", JS_TRUE);              /* step 3 */
    JS_SetPropertyStr(ctx, init, "cancelable", JS_TRUE);           /* step 3 */
    JS_SetPropertyStr(ctx, init, "composed", JS_TRUE);             /* step 4 */
    JS_SetPropertyStr(ctx, init, "view", JS_DupValue(ctx, view));  /* step 7 */
    JS_SetPropertyStr(ctx, init, "pointerId", JS_NewInt32(ctx, -1));
    if (mouse_event_is(ctx, underlying)) mouse_event_state_to_init(ctx, underlying, init);
    else if (!JS_IsUndefined(underlying)) ui_event_state_to_init(ctx, underlying, init);
    t = JS_NewString(ctx, type);                                   /* step 2 */
    if (JS_IsException(t)) {
        JS_FreeValue(ctx, init);
        return t;
    }
    /* step 5 */
    ev = pointer_event_new_derived(ctx, pointer_event_proto(ctx), t, init, /*trusted*/ !not_trusted);
    JS_FreeValue(ctx, t);
    JS_FreeValue(ctx, init);
    return ev;
}

JSValue pointer_event_new_synthetic(JSContext *ctx, const char *type, JSValueConst view, bool not_trusted)
{
    return pe_new_synthetic(ctx, type, view, not_trusted, JS_UNDEFINED);
}

JSValue pointer_event_new_simulated_click(JSContext *ctx, JSValueConst view, JSValueConst underlying)
{
    DCHECK(mouse_event_is(ctx, underlying) || keyboard_event_is(ctx, underlying),
           "a simulated click copies the click or the key press that made it");
    return pe_new_synthetic(ctx, "click", view, !event_is_trusted(ctx, underlying), underlying);
}

JSValue pointer_event_new_trusted(JSContext *ctx, const char *type, JSValueConst init)
{
    JSValue t, ev;

    DCHECK(g_ready && type != NULL && *type && JS_IsObject(init),
           "a pointing device's PointerEvent was built before the interface was declared, with no name, or with "
           "no converted dictionary");
    t = JS_NewString(ctx, type);
    if (JS_IsException(t)) return t;
    ev = pointer_event_new_derived(ctx, pointer_event_proto(ctx), t, init, /*trusted*/ true);
    JS_FreeValue(ctx, t);
    return ev;
}

/* ---- the attributes -------------------------------------------------------------------------------------- */

static JSValue js_pe_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue slots = pe_slots(ctx, this_val), v;

    DCHECK(magic >= 0 && magic < (int)(sizeof(PE_SLOT) / sizeof(PE_SLOT[0])),
           "a PointerEvent attribute was declared with a magic the slot table does not name");
    if (!JS_IsObject(slots)) {
        JS_FreeValue(ctx, slots);
        return JS_ThrowTypeError(ctx, "a PointerEvent attribute was read on something that is not one");
    }
    v = JS_GetPropertyStr(ctx, slots, PE_SLOT[magic]);
    JS_FreeValue(ctx, slots);
    return v;
}

/* getCoalescedEvents() and getPredictedEvents(), whose magic names the list. A sequence is returned as a new
   Array on every call (Web IDL §3.2.21), holding the same events. */
static JSValue js_pe_get_events(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue slots = pe_slots(ctx, this_val), src, out;
    uint32_t i, n = 0;
    JSValue len;

    (void)argc; (void)argv;
    DCHECK(magic == 0 || magic == 1, "a PointerEvent event-list member was declared with a magic that names "
                                     "neither the coalesced list nor the predicted one");
    if (!JS_IsObject(slots)) {
        JS_FreeValue(ctx, slots);
        return JS_ThrowTypeError(ctx, "a PointerEvent method was called on something that is not one");
    }
    src = JS_GetPropertyStr(ctx, slots, magic == 0 ? PE_COALESCED : PE_PREDICTED);
    JS_FreeValue(ctx, slots);
    DCHECK(JS_IsObject(src), "a PointerEvent's event-list slot holds no list — Pointer Events 4 §3.1's event "
                             "constructing steps place both lists on every PointerEvent, an absent member's "
                             "being the empty one");
    out = JS_NewArray(ctx);
    if (JS_IsException(out)) {
        JS_FreeValue(ctx, src);
        return out;
    }
    len = JS_GetPropertyStr(ctx, src, "length");
    if (JS_ToUint32(ctx, &n, len) < 0)
        n = 0;
    JS_FreeValue(ctx, len);
    for (i = 0; i < n; i++)
        JS_DefinePropertyValueUint32(ctx, out, i, JS_GetPropertyUint32(ctx, src, i), JS_PROP_C_W_E);
    JS_FreeValue(ctx, src);
    return out;
}

/* ---- the constructor ---------------------------------------------------------------------------------------- */

/* In Web IDL §3.2.17's read order: the inherited dictionaries' members first, then this one's own, sorted, at
   level 4. The inherited levels are ui_event.h's and mouse_event.h's lists. */
static const IdlArgType PE_CTOR_ARGS[2] = { IDL_DOMSTRING, IDL_DICT };
static const IdlDictMember PE_INIT[] = {
    UI_EVENT_INIT_MEMBERS,
    EVENT_MODIFIER_INIT_MEMBERS,
    MOUSE_EVENT_INIT_MEMBERS,
    /* FOUR MEMBERS OF THIS LIST DECLARE NO DEFAULT AND THAT IS THE IDL — `altitudeAngle` and `azimuthAngle`
       here, `tiltX` and `tiltY` further down, split apart because Web IDL §3.2.17 orders a dictionary's own
       members LEXICOGRAPHICALLY and not by what they are about. Each is written `double altitudeAngle;` /
       `long tiltX;` with no `= …` where every other member of this dictionary has one, and that is what makes
       Pointer Events 4 §3.1.5's conversion expressible at all: a member with a default has no absent state, so
       a `tiltX = 0` would make "the page supplied no tilt" and "the page supplied a tilt of zero" the same
       dictionary and the conversion would have nothing to key on. */
    { "altitudeAngle", IDL_DOUBLE, false, NULL, 4 },
    { "azimuthAngle", IDL_DOUBLE, false, NULL, 4 },
    /* `sequence<PointerEvent> coalescedEvents = []`. Web IDL §3.2.15's `I` is this member's own PREDICATE and not a
       class, for a reason one step past the three idl_args.h enumerates: every Event subclass's class id is
       worn by NOTHING (it exists for the per-realm prototype slot, and every event is minted through
       JS_NewObjectProto), so a class comparison cannot tell a PointerEvent from a plain Event and no narrowing
       of one class can either. The declaration-wide brand is already spoken for by UIEventInit's
       `sourceCapabilities`, which is the other half of why: one class per declaration cannot serve two
       interfaces, and this is the spelling that does not need one. */
    { "coalescedEvents", IDL_SEQUENCE_INTERFACE, false, NULL, 4,
      .iface_is = pointer_event_is_value, .iface_name = "PointerEvent" },
    { "height", IDL_DOUBLE, false, NULL, 4, NULL, IDL_DEFAULT_ONE },
    { "isPrimary", IDL_BOOLEAN, false, NULL, 4, NULL, IDL_DEFAULT_FALSE },
    { "persistentDeviceId", IDL_LONG, false, NULL, 4, NULL, IDL_DEFAULT_ZERO },
    { "pointerId", IDL_LONG, false, NULL, 4, NULL, IDL_DEFAULT_ZERO },
    { "pointerType", IDL_DOMSTRING, false, NULL, 4, NULL, IDL_DEFAULT_STRING, "" },
    { "predictedEvents", IDL_SEQUENCE_INTERFACE, false, NULL, 4,
      .iface_is = pointer_event_is_value, .iface_name = "PointerEvent" },
    /* `float pressure` and `float tangentialPressure` — Web IDL §3.2.5 "float" and not Web IDL §3.2.7
       "double", which is a difference a page reads back: 0.1 answers 0.10000000149011612, and 1e40 is a
       TypeError where a `double` member would have taken it. */
    { "pressure", IDL_FLOAT, false, NULL, 4, NULL, IDL_DEFAULT_ZERO },
    { "tangentialPressure", IDL_FLOAT, false, NULL, 4, NULL, IDL_DEFAULT_ZERO },
    { "tiltX", IDL_LONG, false, NULL, 4 },
    { "tiltY", IDL_LONG, false, NULL, 4 },
    { "twist", IDL_LONG, false, NULL, 4, NULL, IDL_DEFAULT_ZERO },
    { "width", IDL_DOUBLE, false, NULL, 4, NULL, IDL_DEFAULT_ONE },
};

static JSValue js_pe_ctor(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    (void)magic;
    DCHECK(argc >= 1, "the PointerEvent constructor body ran with no type argument — Web IDL §3.6 step 5 is the "
                      "declaration's and throws before any body is entered");
    /* An event the page constructs is untrusted. */
    return pointer_event_new_derived(ctx, pointer_event_proto(ctx), argv[0],
                                     argc > 1 ? argv[1] : JS_UNDEFINED, /*trusted*/ false);
}

/* ---- install ---------------------------------------------------------------------------------------------- */

static const JSCFunctionListEntry js_pe_proto[] = {
    JS_CGETSET_MAGIC_DEF("pointerId", js_pe_get, NULL, PE_POINTER_ID),
    JS_CGETSET_MAGIC_DEF("width", js_pe_get, NULL, PE_WIDTH),
    JS_CGETSET_MAGIC_DEF("height", js_pe_get, NULL, PE_HEIGHT),
    JS_CGETSET_MAGIC_DEF("pressure", js_pe_get, NULL, PE_PRESSURE),
    JS_CGETSET_MAGIC_DEF("tangentialPressure", js_pe_get, NULL, PE_TANGENTIAL_PRESSURE),
    JS_CGETSET_MAGIC_DEF("tiltX", js_pe_get, NULL, PE_TILT_X),
    JS_CGETSET_MAGIC_DEF("tiltY", js_pe_get, NULL, PE_TILT_Y),
    JS_CGETSET_MAGIC_DEF("twist", js_pe_get, NULL, PE_TWIST),
    JS_CGETSET_MAGIC_DEF("altitudeAngle", js_pe_get, NULL, PE_ALTITUDE_ANGLE),
    JS_CGETSET_MAGIC_DEF("azimuthAngle", js_pe_get, NULL, PE_AZIMUTH_ANGLE),
    JS_CGETSET_MAGIC_DEF("pointerType", js_pe_get, NULL, PE_POINTER_TYPE),
    JS_CGETSET_MAGIC_DEF("isPrimary", js_pe_get, NULL, PE_IS_PRIMARY),
    JS_CGETSET_MAGIC_DEF("persistentDeviceId", js_pe_get, NULL, PE_PERSISTENT_DEVICE_ID),
};

void pointer_event_init(JSContext *ctx)
{
    JSClassDef d = { "PointerEvent" };

    DCHECK(!g_ready, "pointer_event_init ran twice — the interface is declared once per AGENT");
    g_key = JS_NewPrivateSymbol(ctx, "pointerEventSlots");
    CHECK(!JS_IsException(g_key), "the PointerEvent slot key allocation failed");
    JS_NewClassID(JS_GetRuntime(ctx), &g_pe_class);
    JS_NewClass(JS_GetRuntime(ctx), g_pe_class, &d);
    /* Declared with the agent: a member id minted by a realm's install would come after the pool is sealed. */
    g_coalesced_id = idl_method_id(ctx, NULL, 0, js_pe_get_events, 0);
    g_predicted_id = idl_method_id(ctx, NULL, 0, js_pe_get_events, 1);
    g_ctor_stepid = idl_method_id_dict(ctx, PE_CTOR_ARGS, 2, PE_INIT,
                                       (int)(sizeof(PE_INIT) / sizeof(PE_INIT[0])), js_pe_ctor, 0);
    idl_optional_from(1);   /* eventInitDict is optional */
    /* The class of `sourceCapabilities`; the other interface-typed members carry predicates of their own. */
    idl_iface_brand(input_device_capabilities_class());
    g_ready = 1;
    /* Released by core/platform.c's `event` row, through event_free. */
    agent_state_flag("event", &g_ready,
                     "Pointer Events 4 §3.1 PointerEvent interface's declaration latch");
    agent_state_class("event", &g_pe_class,
                      "Pointer Events 4 §3.1 PointerEvent interface's class, held for its per-realm prototype "
                      "slot");
    agent_state_value("event", &g_key,
                      "the private Symbol Pointer Events 4 §3.1 PointerEvent interface's slot record hangs off");
    agent_state_id("event", &g_ctor_stepid,
                   "Pointer Events 4 §3.1 PointerEvent interface's `constructor(DOMString type, optional "
                   "PointerEventInit eventInitDict = {})`");
    agent_state_id("event", &g_coalesced_id,
                   "Pointer Events 4 §3.1 PointerEvent interface's `[SecureContext] sequence<PointerEvent> "
                   "getCoalescedEvents()`");
    agent_state_id("event", &g_predicted_id,
                   "Pointer Events 4 §3.1 PointerEvent interface's `sequence<PointerEvent> "
                   "getPredictedEvents()`");
    realm_declare_intrinsic(pointer_event_install_protos);
}

void pointer_event_install_protos(JSContext *ctx)
{
    JSValue proto, prev, base, ctor, global;

    DCHECK(g_ready, "a realm asked for PointerEvent before pointer_event_init declared it");
    prev = JS_GetClassProto(ctx, g_pe_class);
    DCHECK(JS_IsNull(prev), "pointer_event_install_protos ran twice in one realm — Web IDL §3.7 gives a realm ONE "
                            "PointerEvent.prototype, and a second leaves every event already chained to the "
                            "first answering out of a discarded object");
    JS_FreeValue(ctx, prev);
    base = mouse_event_proto(ctx);
    proto = JS_NewObjectProto(ctx, base);
    JS_FreeValue(ctx, base);
    CHECK(!JS_IsException(proto), "PointerEvent.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "PointerEvent");
    idl_install_members(ctx, proto, js_pe_proto);
    /* Web IDL §3.3.13 leaves the member out of a realm that is no secure context, and a page tests for it
       before it calls it. */
    idl_install_method_exposed(ctx, proto, "getCoalescedEvents", g_coalesced_id, IDL_SECURE_CONTEXT);
    idl_install_method(ctx, proto, "getPredictedEvents", g_predicted_id);
    JS_SetClassProto(ctx, g_pe_class, JS_DupValue(ctx, proto));

    ctor = idl_step_constructor(ctx, "PointerEvent", g_ctor_stepid);
    CHECK(!JS_IsException(ctor), "the PointerEvent interface object could not be allocated");
    JS_SetConstructor(ctx, ctor, proto);
    JS_FreeValue(ctx, proto);
    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "PointerEvent", ctor);
    JS_FreeValue(ctx, global);
}

void pointer_event_free(JSRuntime *rt)
{
    DCHECK(g_ready, "Pointer Events 4 §3.1 PointerEvent interface was released in an agent that never declared "
                    "it — event_init declares every Event subclass on the one unconditional pass");
    JS_FreeValueRT(rt, g_key);   /* the prototypes go with their realms */
    g_key = JS_UNDEFINED;
    g_ready = 0;
    g_pe_class = 0;
    g_ctor_stepid = g_coalesced_id = g_predicted_id = -1;
}
