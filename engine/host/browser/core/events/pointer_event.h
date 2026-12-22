/* PointerEvent (Pointer Events 4 §3.1 PointerEvent interface). See pointer_event.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_EVENTS_POINTER_EVENT_H
#define ENGINE_HOST_BROWSER_CORE_EVENTS_POINTER_EVENT_H
#include <stdbool.h>

#include "quickjs.h"

void pointer_event_init(JSContext *ctx);             /* the slot key and the declarations, once per agent */
/* Web IDL §3.7: this realm's prototype and interface object. */
void pointer_event_install_protos(JSContext *ctx);
/* Gives back what the agent holds; the prototypes go with their realms. Called by event_free. */
void pointer_event_free(JSRuntime *rt);
/* `PointerEvent.prototype` of this realm. Owned. */
JSValue pointer_event_proto(JSContext *ctx);

/* Whether `v` is a PointerEvent or of an interface that inherits it. The dictionaries' `sequence<PointerEvent>`
   members name this as their predicate, because no class id can answer it: every event is an ordinary object. */
bool pointer_event_is_value(JSContext *ctx, JSValueConst v);

/* HTML §8.1.8.3 Event firing: the event that fire a synthetic pointer event creates, its steps 1 to 8. The
   caller dispatches it. `view` is step 7's Window, or null where the target's document has none. `not_trusted`
   is the algorithm's flag, which `click()` sets (HTML §6.5). Its pointerId is -1 and its pointerType empty, as
   in Chrome 159. A person's click is pointer_event_new_trusted's. Owned; JS_EXCEPTION with the throw live. */
JSValue pointer_event_new_synthetic(JSContext *ctx, const char *type, JSValueConst view, bool not_trusted);
/* The click one event makes at another element, or a key press at its own: HTML §4.10.4's label's on its labeled control
   from the MouseEvent `underlying`, a key's or an implicit submission's from its KeyboardEvent. It has the position,
   `detail`, key modifier state and isTrusted of `underlying`, as Chrome 159.0.8154.112 copies them. */
JSValue pointer_event_new_simulated_click(JSContext *ctx, JSValueConst view, JSValueConst underlying);

/* A trusted event of a pointing device, named `type`. `init` is a converted PointerEventInit (idl_slots_new)
   filled from the device's state, borrowed. core/input/mouse_event_manager.c is the caller. Owned; JS_EXCEPTION
   with the throw live. */
JSValue pointer_event_new_trusted(JSContext *ctx, const char *type, JSValueConst init);

#endif
