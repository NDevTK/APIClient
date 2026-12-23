/* A person's drag of a box's corner (core/layout/box_resizer.h): a press on it that no listener canceled takes the box, each
   move of the pressed pointer writes the box's `width` and `height` in its style attribute, before the move's own events, and
   the release lets it go. Blink's PaintLayerScrollableArea::Resize and EventHandler. See element_resize.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_INPUT_ELEMENT_RESIZE_H
#define ENGINE_HOST_BROWSER_CORE_INPUT_ELEMENT_RESIZE_H

#include <stdbool.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/layout/layout_job.h"

typedef struct { LayoutJob *job; } ElementResizeRun;   /* a part of its machine's state; NULL outside a run */

void element_resize_visit(JSContext *ctx, ElementResizeRun *r, JSStepVisit *v);

/* The box whose corner is at client point (`x`, `y`) over element `hit`, or NULL. False ("not yet") when its layout was
   deferred. */
bool element_resize_at_ask(lxb_dom_element_t *hit, double x, double y, lxb_dom_element_t **out);

/* Whether a drag of this realm's document is going on. */
bool element_resize_running(JSContext *ctx);
/* Begins one where a press over `target` was on a corner. A step code to return while it rests, then 0. */
int element_resize_press_run(JSContext *ctx, JSStepHdr *hdr, ElementResizeRun *r, JSValueConst target, double x, double y);
/* The move of one to a client point, as above. */
int element_resize_move_run(JSContext *ctx, JSStepHdr *hdr, ElementResizeRun *r, double x, double y);
void element_resize_end(JSContext *ctx);

#endif
