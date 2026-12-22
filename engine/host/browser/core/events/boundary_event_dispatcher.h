/* The boundary events a pointer's move from one element to another fires: UI Events §5.3.4 "Mouse Events"' and Pointer
   Events 4 §5.3.1's out, leave, over and enter. Blink's BoundaryEventDispatcher. See boundary_event_dispatcher.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_EVENTS_BOUNDARY_EVENT_DISPATCHER_H
#define ENGINE_HOST_BROWSER_CORE_EVENTS_BOUNDARY_EVENT_DISPATCHER_H

#include <stdint.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/events/event_target.h"
#include "core/input/mouse_pointer.h"

/* Makes the trusted event `type`, with the related target `related` (JS_NULL for none), for the input being handled. */
typedef JSValue (*PointerEventMaker)(JSContext *ctx, void *arg, const char *type, JSValueConst related);

/* A run its caller's state holds, zeroed while none is in progress. */
typedef struct {
    bool        running;
    uint8_t     fphase;
    uint32_t    at;       /* the next event of `list` */
    JSValue     list;     /* the events to fire, each a type's index and its target (owned) */
    JSValue     from, to; /* the elements left and entered (owned) */
    JSValue     ev;       /* the event being fired (owned) */
    EventFireCb cb;
} BoundaryEventRun;

/* Moves `slot`, one of the two OVER slots of the document of realm `ctx`, to `to` (JS_NULL where the pointer is over
   nothing) and fires the boundary events of the change: the pointer's for MOUSE_POINTER_OVER and the mouse's for
   MOUSE_POINTER_MOUSE_OVER. Answers JS_STEP_CALL or JS_STEP_YIELD for the caller to return, whose next entry passes
   the same arguments and its `in`, or 0 once done with the run zeroed again. `in` is consumed. */
int boundary_event_run(JSContext *ctx, BoundaryEventRun *r, MousePointerSlot slot, JSValueConst to, PointerEventMaker make,
                       void *arg, JSValue in, JSValue **out_cb, int *out_argc);
void boundary_event_run_visit(JSContext *ctx, BoundaryEventRun *r, JSStepVisit *v);
/* Whether boundary_event_run to `to` would fire anything. */
bool boundary_event_due(JSContext *ctx, MousePointerSlot slot, JSValueConst to);

#endif
