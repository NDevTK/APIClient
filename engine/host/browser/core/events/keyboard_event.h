/* KeyboardEvent (UI Events §3.5.1 Interface KeyboardEvent). See keyboard_event.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_EVENTS_KEYBOARD_EVENT_H
#define ENGINE_HOST_BROWSER_CORE_EVENTS_KEYBOARD_EVENT_H
#include <stdbool.h>

#include "quickjs.h"

void keyboard_event_init(JSContext *ctx);            /* the slot key and the declarations, once per agent */
void keyboard_event_install_protos(JSContext *ctx);  /* Web IDL §3.7: this realm's prototype and interface object */
/* Gives back what the agent holds; the prototypes go with their realms. Called by event_free. */
void keyboard_event_free(JSRuntime *rt);
/* `KeyboardEvent.prototype` of this realm. Owned. */
JSValue keyboard_event_proto(JSContext *ctx);

/* DOM §2.5 create an event, using KeyboardEvent: every attribute at its un-initialized value. For DOM §4.5's
   createEvent. Owned. */
JSValue keyboard_event_new(JSContext *ctx);

/* A trusted event of the user agent, named `type`. `init` is a converted KeyboardEventInit (idl_slots_new) with
   the members the event states, borrowed. Owned; JS_EXCEPTION with the throw live. */
JSValue keyboard_event_new_trusted(JSContext *ctx, const char *type, JSValueConst init);

/* Whether `v` is a KeyboardEvent: the brand of the members. */
bool keyboard_event_is(JSContext *ctx, JSValueConst v);

#endif
