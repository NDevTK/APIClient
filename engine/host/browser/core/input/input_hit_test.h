/* The hit test a person's pointer input makes at its point, as a step of its machine: Blink's
   EventHandler::HitTestResultAtLocation. See input_hit_test.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_INPUT_INPUT_HIT_TEST_H
#define ENGINE_HOST_BROWSER_CORE_INPUT_INPUT_HIT_TEST_H

#include <stdbool.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/layout/hit_test.h"
#include "core/layout/layout_job.h"

/* A hit test in progress. Zeroed is one not begun; its nodes are the running flow's, shared by address. */
typedef struct {
    LayoutJob *job;   /* owned, declared by input_hit_test_visit; NULL outside a test */
    HitTest    hit;
} InputHitTest;

/* The state's row of its machine's visitor. */
void input_hit_test_visit(JSContext *ctx, InputHitTest *h, JSStepVisit *v);
/* Walks the hit test at client point (`x`, `y`) of the active document of `ctx`'s realm: a step code to return while
   it rests or forks, and 0 once `*target` is the element the pointer is over, a new reference, or JS_NULL where the
   document has no root element. */
int input_hit_test_run(JSContext *ctx, JSStepHdr *hdr, InputHitTest *h, double x, double y, JSValue *target);
/* The same machine for whether a person could point at `el` at all (hit_test_begin_anywhere): 0 once `*reachable` says. */
int input_hit_test_reaches_run(JSContext *ctx, JSStepHdr *hdr, InputHitTest *h, JSValueConst el, bool *reachable);

#endif
