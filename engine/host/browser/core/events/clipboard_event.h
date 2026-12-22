/* ClipboardEvent — Clipboard API §5.1 Clipboard event interfaces. See clipboard_event.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_EVENTS_CLIPBOARD_EVENT_H
#define ENGINE_HOST_BROWSER_CORE_EVENTS_CLIPBOARD_EVENT_H

#include "quickjs.h"

void clipboard_event_init(JSContext *ctx);            /* the slot key + the IDL declarations (agent init) */
void clipboard_event_install_protos(JSContext *ctx);  /* Web IDL §3.7: one prototype and interface object per realm */
/* Undone once per agent, from core/events/event.c's event_free_subclasses (core/platform.c's `event` row). */
void clipboard_event_free(JSRuntime *rt);

/* The trusted event `type` the user agent fires for a clipboard action: bubbling, cancelable and composed, over
   `clipboard_data`, a DataTransfer (borrowed). Owned. */
JSValue clipboard_event_new_to_fire(JSContext *ctx, const char *type, JSValueConst clipboard_data);

#endif
