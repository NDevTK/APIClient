/* A person's click with a mouse's primary button: the trusted input events a user agent fires for it, in the
   order Pointer Events' "handle native mouse down", "handle native mouse up" and "handle native mouse click"
   and its "Mapping for devices that support hover" give, with HTML §6.4.2 Processing model's activation
   notification before each activation triggering input event and DOM §2.9's activation behaviour run by the
   click's dispatch. See mouse_event_manager.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_INPUT_MOUSE_EVENT_MANAGER_H
#define ENGINE_HOST_BROWSER_CORE_INPUT_MOUSE_EVENT_MANAGER_H

#include "quickjs.h"

/* Declared once per agent, from core/events/event.c's subclass list, after the event interfaces it mints. */
void mouse_event_manager_init(JSContext *ctx);
/* Its release, from core/events/event.c's, in reverse declaration order: gives the step id back. */
void mouse_event_manager_free(void);

/* This realm's function performing a person's click, called as `click(target, view)`: `target` an element of
   this realm's active document, `view` its node document's Window (HTML §8.1.8.3's step 7 value). A flow runs it
   as a call (solver/engine.c's listener act); it answers undefined. A new reference. */
JSValue mouse_event_manager_click_new(JSContext *ctx);
/* The person's own click in a window presenting this realm's document, as a call frame a flow installs at a task
   boundary (solver/engine.c's person act): the hit test at client point (`client_x`, `client_y`), CSS pixels from
   the viewport's origin and inside it, then the click at its target with that point and the screen point
   (`screen_x`, `screen_y`) as every event's coordinates. Owned by the caller. */
JSValue *mouse_event_manager_person_click_flow(JSContext *ctx, double client_x, double client_y, double screen_x,
                                               double screen_y);
/* A click the person's world recorded, performed again (solver/act_replay.h): the same machine at `target`, an
   element of this realm's active document, with `view` its node document's Window and the recorded client and
   screen point as every event's coordinates; no hit test runs, since the record names the target. Owned by the
   caller. */
JSValue *mouse_event_manager_recorded_click_flow(JSContext *ctx, JSValueConst target, JSValueConst view,
                                                 double client_x, double client_y, double screen_x, double screen_y);
/* The `data-intent` of the person's last click's hit target or its nearest ancestor element that has one; "" when
   none has one or before the first. Borrowed until the next person's click. */
const char *mouse_event_manager_person_hit_intent(void);

#endif
