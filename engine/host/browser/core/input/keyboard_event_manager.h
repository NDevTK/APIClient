/* A person's key press or release: the trusted keyboard and input events a user agent fires for it, in UI Events
   §3.5.5 Keyboard Event Order, and the default actions of the keys a text control and HTML §6.6.5 Sequential
   focus navigation give one. See keyboard_event_manager.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_INPUT_KEYBOARD_EVENT_MANAGER_H
#define ENGINE_HOST_BROWSER_CORE_INPUT_KEYBOARD_EVENT_MANAGER_H

#include "quickjs.h"
#include "solver/engine.h"

/* Declared once per agent, from core/events/event.c's subclass list, after the event interfaces it mints. */
void keyboard_event_manager_init(JSContext *ctx);
/* Its release, from core/events/event.c's, in reverse declaration order. */
void keyboard_event_manager_free(void);

/* The person's key `k` (borrowed; its strings are copied) in a window presenting this realm's document, as a call
   frame a flow installs at a task boundary (solver/engine.c's person act). Owned by the caller. */
JSValue *keyboard_event_manager_person_key_flow(JSContext *ctx, const EngineKey *k);

#endif
