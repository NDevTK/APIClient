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

#endif
