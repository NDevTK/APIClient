/* A person's press on a scroll bar, as Chrome 159.0.8154.112 performs it on desktop Linux: the thumb is taken, and each move
   of the pressed pointer scrolls the box by the way the thumb has gone; an arrow scrolls a line and the track a page, towards the
   pointer; and the middle button, or Shift, puts the thumb's middle at the pointer and takes it. It follows the press's
   events and whatever they canceled; focuses, selects and clicks nothing; and the moves until the release, which is where
   the press was, are no events of the page's. Blink's
   Scrollbar and cc's ScrollbarController. See scrollbar_press.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_INPUT_SCROLLBAR_PRESS_H
#define ENGINE_HOST_BROWSER_CORE_INPUT_SCROLLBAR_PRESS_H

#include <stdbool.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/input/scroll_manager.h"
#include "core/layout/layout_job.h"
#include "solver/engine.h"   /* EnginePointer */

/* A part of its machine's state, zeroed outside a run. */
typedef struct {
    LayoutJob       *job;
    ScrollManagerRun scroll;
    bool             scrolls;   /* `scroll` was begun */
    bool             on_bar;    /* the press's answer */
} ScrollbarPressRun;

void scrollbar_press_visit(JSContext *ctx, ScrollbarPressRun *r, JSStepVisit *v);

/* Whether client point (`x`, `y`), where the hit test answers `hit`, is on a scroll bar. False ("not yet") when its layout was
   deferred. */
bool scrollbar_press_at_ask(lxb_dom_element_t *hit, double x, double y, bool *on_bar);

/* Whether a scroll bar of this realm's document is held, and the element the acts are at until it is let go. Owned. */
bool scrollbar_press_holding(JSContext *ctx);
JSValue scrollbar_press_target(JSContext *ctx);

/* The press `act` over `target`: a step code to return while it rests, then 0 with `r->on_bar`. */
int scrollbar_press_run(JSContext *ctx, JSStepHdr *hdr, ScrollbarPressRun *r, JSValueConst target, const EnginePointer *act);
/* The move `act` while it is, as above. */
int scrollbar_press_move_run(JSContext *ctx, JSStepHdr *hdr, ScrollbarPressRun *r, const EnginePointer *act);
void scrollbar_press_end(JSContext *ctx);

#endif
