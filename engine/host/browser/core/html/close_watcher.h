/* HTML §6.10.2 "Close watcher infrastructure": the manager through which one close request (§6.10.1, an Esc or
   a back gesture) closes one thing. Popovers (§6.12), `new CloseWatcher()` (§6.10.3) and dialogs (§4.11.4) each
   establish a watcher in it.

   Each Window has a manager, so it is a value of the realm (core/realm.h), built with the realm. Its groups are
   JS Arrays and a watcher is a JS object, so the heap delta captures every change per flow.

   A watcher names its cancel action, its close action and its get enabled state by a kind. A close action can
   be a step machine that parks, and neither a closure nor a C function pointer lives through a park.

   Notify, establish, destroy and is active read and write only the manager and are plain calls. Request to
   close, close and process close watchers run the actions, which are the page's code, so a calling machine
   drives them (CloseWatcherRun). §6.10.1's close request steps are core/html/close_request.c's. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_CLOSE_WATCHER_H
#define ENGINE_HOST_BROWSER_CORE_HTML_CLOSE_WATCHER_H

#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/events/event_target.h"   /* EventFireCb */
#include "core/html/html_dialog.h"  /* DialogCloseRun */
#include "core/html/popover.h"     /* PopoverHideCb */

/* Whose algorithms a watcher has. Its `subject` is what they act on.

   The number is stored on the watcher and a parked flow resumes with it, so an entry is only ever appended. */
typedef enum {
    CLOSE_WATCHER_KIND_POPOVER = 0,     /* §6.12, show popover step 15.10; the popover element */
    CLOSE_WATCHER_KIND_CLOSE_WATCHER,   /* §6.10.3, the constructor's step 2; the CloseWatcher */
    CLOSE_WATCHER_KIND_DIALOG,          /* §4.11.4, set the dialog close watcher; the dialog element */
    CLOSE_WATCHER_KIND_COUNT
} CloseWatcherKind;

/* Declared once per agent, before the first realm is built, since every realm needs its manager. */
void close_watcher_init(JSContext *ctx);
void close_watcher_free(JSRuntime *rt);

/* Notify the close watcher manager about user activation (HTML §6.4.2 step 5.4), which that section does for a
   set of Windows; `wctx` is the realm of one of them. */
void close_watcher_notify_user_activation(JSContext *wctx);

/* Establish a close watcher in the Window of `wctx`, whose document is fully active. `subject` is what the kind
   acts on. Owned: the caller keeps the watcher, and destroy drops the manager's reference. */
JSValue close_watcher_establish(JSContext *wctx, CloseWatcherKind kind, JSValueConst subject);

/* Destroy a close watcher. Does nothing for one that is not active. */
void close_watcher_destroy(JSContext *wctx, JSValueConst watcher);

/* Whether the watcher is active: some group of the manager contains it. */
bool close_watcher_is_active(JSContext *wctx, JSValueConst watcher);

/* Whether process close watchers would do anything now: the last group has an enabled watcher, or the allowance is above
   1. A group whose watchers are all disabled (a dialog that takes no close request) is walked to no effect. */
bool close_watcher_manager_acts(JSContext *wctx);
/* Whether the manager is as it was built: no group, an allowance of 1, and a new group allowed. */
bool close_watcher_manager_initial(JSContext *wctx);

/* The state of the three algorithms that run actions, held by the calling machine, which names it in its visit.

   One record is enough for all three: process close watchers requests to close, that closes, and nothing goes
   back. Each has a cursor of its own, and at most one action is in flight. */
typedef struct {
    uint8_t  rphase;    /* request to close's cursor, CWR_* */
    uint8_t  cphase;    /* close's cursor, CWC_* */
    uint8_t  pphase;    /* process close watchers' cursor, CWP_* */
    uint8_t  fphase;    /* the event's fire */
    uint8_t  ua_phase;  /* the history-action activation's question */
    uint8_t  can_prevent;   /* canPreventClose */
    uint8_t  processed;     /* processedACloseWatcher */
    uint32_t i;         /* one past the position in `group` of the watcher being asked */
    JSValue  group;     /* a copy of the last group (owned) */
    JSValue  cur;       /* the watcher being asked (owned) */
    JSValue  ev;        /* the `cancel` or `close` event, held across its dispatch (owned) */
    /* A popover's close action: the call of hide a popover. */
    uint8_t  hphase;
    PopoverHideCb hide_cb;
    /* A dialog's close action: close the dialog, whose state is html_dialog.c's. */
    DialogCloseRun *dlg;
    /* The watcher whose is running cancel action this run has set and not yet cleared (owned), or undefined. A
       flow that ends between the two takes the flag with its own delta. */
    JSValue  running;
    EventFireCb cb;     /* the fire's request buffer */
} CloseWatcherRun;

/* Reset the record, at the stage that starts an algorithm: a zeroed block does not hold undefined values. */
void close_watcher_run_init(CloseWatcherRun *r);
/* For the calling machine's visit. */
void close_watcher_run_visit(JSContext *ctx, CloseWatcherRun *r, JSStepVisit *v);

/* Request to close a close watcher. `*pproceed` is its answer, false only when the cancel action refused. The
   boolean argument is passed again on every re-entry. Returns JS_STEP_CALL or JS_STEP_FORK for the caller to
   return, -1 with an exception live, or 0 when it has answered. `in` is consumed. */
int close_watcher_request_to_close_run(JSContext *wctx, JSStepHdr *hdr, CloseWatcherRun *r,
                                       JSValueConst watcher, bool require_history_action_activation,
                                       JSValue in, bool *pproceed, JSValue **out_cb, int *out_argc);

/* Close a close watcher. A watcher that cannot be closed is left alone, and the caller is not told. Returns as
   above, but never forks. */
int close_watcher_close_run(JSContext *wctx, CloseWatcherRun *r, JSValueConst watcher,
                            JSValue in, JSValue **out_cb, int *out_argc);

/* Process close watchers for the Window of `wctx`. `*pprocessed` is whether some watcher of the last group was
   enabled, which §6.10.1 step 7 reads. Returns as above, and JS_STEP_YIELD between two watchers. */
int close_watcher_process_run(JSContext *wctx, JSStepHdr *hdr, CloseWatcherRun *r,
                              JSValue in, bool *pprocessed, JSValue **out_cb, int *out_argc);

#endif
