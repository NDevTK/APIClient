/* Pointer capture: Pointer Events 4 §8 "Pointer capture", with §4 "Extensions to the Element interface"'s three members
   and §3.1.3.2 "Process pending pointer capture". See pointer_capture.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_EVENTS_POINTER_CAPTURE_H
#define ENGINE_HOST_BROWSER_CORE_EVENTS_POINTER_CAPTURE_H

#include <stdint.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/events/event_target.h"

/* Declared once per agent and installed on each realm's Element.prototype, from core/dom/element.c, whose release
   pointer_capture_free belongs to. */
void pointer_capture_init(JSContext *ctx);
void pointer_capture_install(JSContext *ctx, JSValueConst proto);
void pointer_capture_free(void);

/* Process pending pointer capture for the mouse over the document of realm `ctx`, as a run that its caller's state
   holds, zeroed. It fires events, so the caller parks: pointer_capture_run returns JS_STEP_CALL or JS_STEP_YIELD for the
   caller to return, or 0 once it is done, with the run zeroed again. `event` makes the trusted event of that name with
   the attributes of the pointer event that the steps are run for; it is called once per event. `in` is consumed. */
typedef struct {
    uint8_t     stage, fphase;
    JSValue     to;        /* the pending override as the run began (owned) */
    JSValue     target;    /* the event's target (owned) */
    JSValue     ev;        /* the event (owned) */
    EventFireCb cb;
} PointerCaptureRun;
typedef JSValue (*PointerCaptureEvent)(JSContext *ctx, void *arg, const char *type);
int pointer_capture_run(JSContext *ctx, PointerCaptureRun *r, PointerCaptureEvent event, void *arg, JSValue in,
                        JSValue **out_cb, int *out_argc);
void pointer_capture_run_visit(JSContext *ctx, PointerCaptureRun *r, JSStepVisit *v);

#endif
