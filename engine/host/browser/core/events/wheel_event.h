/* WheelEvent, Pointer Events 4 §12.1 "WheelEvent interface". See wheel_event.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_EVENTS_WHEEL_EVENT_H
#define ENGINE_HOST_BROWSER_CORE_EVENTS_WHEEL_EVENT_H

#include "quickjs.h"

void wheel_event_init(JSContext *ctx);             /* the slot key and the declarations, once per agent */
/* The realm's prototype and interface object. */
void wheel_event_install_protos(JSContext *ctx);
/* What the agent holds; the prototypes are the realms'. Called by event_free. */
void wheel_event_free(JSRuntime *rt);

#endif
