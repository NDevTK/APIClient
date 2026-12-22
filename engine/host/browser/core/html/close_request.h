/* HTML §6.10.1 Close requests: the close request steps, which join Fullscreen's fullscreen element (step 1) to
   §6.10.2's close watchers (step 7). Step 1 returns, so a document with a fullscreen element leaves fullscreen
   and closes no watcher: fullscreen is no close watcher and takes no part in their groups.

   The person or the solver decides when a close request arrives; here is only what it does. This engine is a
   platform where a close request is a back button: "no event is involved", and the steps go straight to the
   close watchers. An arrival the solver models is a forced act, which the solver grades.

   Named residual. Not covered: the Escape key as a close request, whose keydown is step 3's relevant event and
   whose canceled flag step 5 reads. core/input/keyboard_event_manager.c fires the person's keydown and stops
   there. Next diff builds: these steps as Escape's default action there, entered at step 5 with the keydown,
   and the solver's arrival as an Escape press too. Absence shows as: a person pressing Escape in a modal dialog
   or a popover, and nothing closing. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_CLOSE_REQUEST_H
#define ENGINE_HOST_BROWSER_CORE_HTML_CLOSE_REQUEST_H

#include <stdbool.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/html/close_watcher.h"   /* step 7's request */

/* The state of the steps, held by the calling machine. */
typedef struct {
    uint8_t         phase;   /* the steps' cursor */
    JSValue         ev;      /* step 4's `event`; null, as step 3 fires nothing (owned) */
    CloseWatcherRun cw;      /* step 7's state */
} CloseRequestRun;

/* Resets the record at the stage that starts the steps: a zeroed block does not hold undefined values. */
void close_request_run_init(CloseRequestRun *r);
/* For the calling machine's visit. */
void close_request_run_visit(JSContext *ctx, CloseRequestRun *r, JSStepVisit *v);

/* The close request steps for `document`. `ctx` is the calling machine's realm; the steps run in the
   document's, which is derived here. `*palternative` is true when they reached step 9, where the interaction is
   still the caller's to interpret, and false on every other return.

   Returns JS_STEP_CALL, JS_STEP_FORK or JS_STEP_YIELD for the caller to return, -1 with a throw live, or 0 when
   it has answered. `in` is consumed. */
int close_request_run(JSContext *ctx, JSStepHdr *hdr, CloseRequestRun *r, lxb_dom_node_t *document,
                      JSValue in, bool *palternative, JSValue **out_cb, int *out_argc);

/* The task the preamble queues for `document`, as the base of a flow for the caller to install. It runs in the
   document's realm; `ctx` decides nothing. Its completion value is a boolean, true when the steps reached step 9. */
JSValue *close_request_flow(JSContext *ctx, lxb_dom_node_t *document);
/* Registers the task's machine with the agent, and gives its id back. */
void close_request_init(JSContext *ctx);
void close_request_free(void);

/* Whether the close request steps, run now for `document`, would do anything but reach step 9 having run no
   page code and written nothing: step 1's fullscreen element is not null, or step 7's process close watchers
   would take its step 2 or 3 (close_watcher_manager_acts). Read in the document's realm. */
bool close_request_would_act(lxb_dom_node_t *document);

#endif
