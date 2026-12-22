/* InputEvent — UI Events §3.4.1 Interface InputEvent, with Input Events Level 2 §6.1 Interface InputEvent's
   partial interface. See input_event.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_EVENTS_INPUT_EVENT_H
#define ENGINE_HOST_BROWSER_CORE_EVENTS_INPUT_EVENT_H
#include <stdbool.h>

#include "quickjs.h"

void input_event_init(JSContext *ctx);            /* the slot key + the IDL declarations (agent init) */
void input_event_install_protos(JSContext *ctx);  /* Web IDL §3.7: one prototype and interface object per realm */
/* Undone once per agent, from core/events/event.c's event_free_subclasses (core/platform.c's `event` row). */
void input_event_free(JSRuntime *rt);

/* Does this object carry InputEvent's slot record — the interface's brand. */
bool input_event_is(JSContext *ctx, JSValueConst v);

/* A trusted `beforeinput` or `input` the user agent dispatches (UI Events §3.4.3 Input Event Types): bubbling, composed,
   cancelable exactly for beforeinput, with `view` (a Window, borrowed), detail 0, `input_type` one of Input
   Events Level 2's inputType values, and `data` the string or JS_NULL (borrowed). `ranges` is the target ranges, a list of
   StaticRange objects, or JS_UNDEFINED for none, which is what a text control gets (Input Events Level 2 §6.1.3 Methods), and
   `data_transfer` a DataTransfer or JS_NULL (both borrowed). isComposing is false. Owned. */
JSValue input_event_new_to_fire(JSContext *ctx, const char *type, const char *input_type, JSValueConst data,
                                JSValueConst ranges, JSValueConst data_transfer, JSValueConst view);

#endif
