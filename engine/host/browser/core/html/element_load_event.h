/* The task that fires `load` or `error` at an element whose linked or embedded resource has been obtained: a link's
   (HTML §4.2.4) and a style element's (HTML §4.2.6 step 9). */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_ELEMENT_LOAD_EVENT_H
#define ENGINE_HOST_BROWSER_CORE_HTML_ELEMENT_LOAD_EVENT_H

#include <stdbool.h>

#include "quickjs.h"
#include "core/timing/task_source.h"

void element_load_event_init(JSContext *ctx);   /* the task's machine, once per agent */
void element_load_event_free(void);

/* Queues the fire of `name` at `el`, whose document's realm `realm` is. `delays`: the resource delayed that
   document's load event, so its event does until it has fired. */
void element_load_event_queue(JSContext *realm, JSValueConst el, const char *name, TaskSource src, bool delays);

#endif
