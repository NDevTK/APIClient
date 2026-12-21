/* The queued `toggle` event of an element whose open state changes: HTML §4.11.1 The details element's details
   notification task steps and §6.12 The popover attribute's queue a popover toggle event task, one algorithm over
   each element's own toggle task tracker. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_TOGGLE_EVENT_TASK_H
#define ENGINE_HOST_BROWSER_CORE_HTML_TOGGLE_EVENT_TASK_H

#include "quickjs.h"

/* The element's tracker the algorithm reads and writes; an element that is both has two. */
typedef enum { TOGGLE_TASK_DETAILS = 0, TOGGLE_TASK_POPOVER, TOGGLE_TASK_N } ToggleTaskTracker;

void toggle_event_task_declare(JSContext *ctx);
void toggle_event_task_free(void);

/* Queues an element task that fires `toggle` at `element` with `old_state`, `new_state` ("open" or "closed") and
   `source` (an element or JS_NULL). A task already pending on the tracker is removed and its old state kept, so
   changes made before the task runs fire one event. */
void toggle_event_task_queue(JSContext *ctx, JSValueConst element, ToggleTaskTracker tracker, const char *old_state,
                             const char *new_state, JSValueConst source);

#endif
