/* MouseEvent (Pointer Events 4 §11.1). See mouse_event.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_EVENTS_MOUSE_EVENT_H
#define ENGINE_HOST_BROWSER_CORE_EVENTS_MOUSE_EVENT_H
#include <stdbool.h>

#include "quickjs.h"
#include "core/idl_args.h"
/* event_target_is_value, which MOUSE_EVENT_INIT_MEMBERS names */
#include "core/events/event_target.h"

void mouse_event_init(JSContext *ctx);             /* the slot key and the declarations, once per agent */
void mouse_event_install_protos(JSContext *ctx);   /* the prototype and interface object of one realm */
/* Gives back the agent's state, through core/platform.c's `event` row. The prototypes go with their realms. */
void mouse_event_free(JSRuntime *rt);
/* `MouseEvent.prototype` of this realm, which PointerEvent, WheelEvent and DragEvent inherit. Owned. */
JSValue mouse_event_proto(JSContext *ctx);

/* DOM §2.5 create an event with MouseEvent, for createEvent (§4.5). Owned. */
JSValue mouse_event_new(JSContext *ctx);

/* Whether `v` is a MouseEvent or of an interface that inherits it: the brand of the members, and what DOM §2.9
   step 6.4 asks of an activation event. */
bool mouse_event_is(JSContext *ctx, JSValueConst v);
/* Writes `ev`'s position, `detail` and key modifier state onto `init`, a converted MouseEventInit (idl_slots_new),
   as the members that initialize them. */
void mouse_event_state_to_init(JSContext *ctx, JSValueConst ev, JSValueConst init);

/* The Event, UIEvent and MouseEvent halves of an event of an interface that inherits this one (DOM §2.5).
   `init` is the converted dictionary, or JS_UNDEFINED for un-initialized values, and `proto` is consumed.
   Owned; JS_EXCEPTION with the throw live. */
JSValue mouse_event_new_derived(JSContext *ctx, JSValue proto, JSValueConst type, JSValueConst init,
                                bool trusted);

/* MouseEventInit's own members with Pointer Lock 2.0 §7's two, for this dictionary's list and each that
   inherits it. They are at level 3 of the read order (Web IDL §3.2.17), after EventInit, UIEventInit and
   EventModifierInit, so an inheriting dictionary puts its own at level 4. */

/* Named residual. Not covered: Chrome 159's types. Its screen and client coordinates are double, as CSSOM View
   §10 has them: a non-finite one throws a TypeError, MouseEvent floors them and PointerEvent keeps the
   fraction. Its movementX and movementY are long. Next diff builds: these six rows with Chrome's types, and the
   floor in js_md_get for an event that is no PointerEvent. Absence shows as: `new PointerEvent("m", {clientX:
   1.5}).clientX` answering 1. */

/* Named residual. Not covered: Chrome 159's `button`, which is 0 on a MouseEvent for -1 and for mousemove,
   mouseover, mouseout, mouseenter and mouseleave. Next diff builds: that read in the `button` getter. Absence
   shows as: `new MouseEvent("mousemove", {button: 2}).button` answering 2. */
#define MOUSE_EVENT_INIT_MEMBERS                                                                          \
    { "button", IDL_UNSIGNED_SHORT, false, NULL, 3 }, { "buttons", IDL_UNSIGNED_SHORT, false, NULL, 3 },  \
    { "clientX", IDL_LONG, false, NULL, 3 }, { "clientY", IDL_LONG, false, NULL, 3 },                     \
    /* members of a partial dictionary sort among its own */                                                 \
    { "movementX", IDL_DOUBLE, false, NULL, 3 }, { "movementY", IDL_DOUBLE, false, NULL, 3 },             \
    /* EventTarget is no class: a node, a Window and an XMLHttpRequest implement it, so the member           \
       names a predicate. */                                                                                 \
    { "relatedTarget", IDL_INTERFACE_NULLABLE, false, NULL, 3, NULL, IDL_DEFAULT_NULL,                    \
      .iface_is = event_target_is_value, .iface_name = "EventTarget" },                                   \
    { "screenX", IDL_LONG, false, NULL, 3 }, { "screenY", IDL_LONG, false, NULL, 3 }

#endif
