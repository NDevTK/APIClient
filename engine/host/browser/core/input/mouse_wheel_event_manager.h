/* A person's turn of a mouse wheel: Pointer Events 4 §12.3's `wheel` event and the scroll it begins. Blink's
   MouseWheelEventManager. See mouse_wheel_event_manager.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_INPUT_MOUSE_WHEEL_EVENT_MANAGER_H
#define ENGINE_HOST_BROWSER_CORE_INPUT_MOUSE_WHEEL_EVENT_MANAGER_H

#include "quickjs.h"
#include "solver/engine.h"   /* EngineWheel */

/* Declared once per agent, from core/events/event.c's subclass list, and released there. */
void mouse_wheel_event_manager_init(JSContext *ctx);
void mouse_wheel_event_manager_free(void);

/* The wheel `w` over this realm's active document, as a call frame a flow installs at a task boundary
   (solver/engine.c's person act). With `target` JS_UNDEFINED the hit test at the wheel's point finds it and records
   the act; a recorded wheel is performed at `target`, the element its record names. Owned by the caller. */
JSValue *mouse_wheel_event_manager_flow(JSContext *ctx, const EngineWheel *w, JSValueConst target);

#endif
