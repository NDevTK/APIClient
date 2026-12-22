/* The ToggleEvent interface (HTML §6.5.1). */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_TOGGLE_EVENT_H
#define ENGINE_HOST_BROWSER_CORE_HTML_TOGGLE_EVENT_H

#include <stdbool.h>

#include "quickjs.h"

/* Declared once per agent; the prototype and interface object are each realm's (core/realm.h). */
void toggle_event_init(JSContext *ctx);
void toggle_event_free(JSRuntime *rt);

/* A trusted ToggleEvent for the user agent to fire. `old_state` and `new_state` are "open" or "closed",
   `source` is an Element or null, and `bubbles` and `cancelable` are what the caller's step says of its fire.
   Owned; JS_EXCEPTION with the throw live. */
JSValue toggle_event_new(JSContext *ctx, const char *type, const char *old_state, const char *new_state,
                         JSValueConst source, bool bubbles, bool cancelable);

#endif
