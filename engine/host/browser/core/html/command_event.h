/* The CommandEvent interface, HTML §6.5.2 "The CommandEvent interface". See command_event.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_COMMAND_EVENT_H
#define ENGINE_HOST_BROWSER_CORE_HTML_COMMAND_EVENT_H

#include "quickjs.h"

/* Declared once per agent; the prototype and the interface object are per realm. */
void command_event_init(JSContext *ctx);
void command_event_free(JSRuntime *rt);

/* The trusted, cancelable `command` event a button's activation behavior fires, whose source is the Element
   `source`, borrowed. Owned. */
JSValue command_event_new(JSContext *ctx, const char *command, JSValueConst source);

#endif
