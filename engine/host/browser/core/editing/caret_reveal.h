/* Showing the caret of a control that a person moved out of its sight: Blink's ScrollRectToVisible to the nearest edge.
 * See caret_reveal.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_EDITING_CARET_REVEAL_H
#define ENGINE_HOST_BROWSER_CORE_EDITING_CARET_REVEAL_H

#include <stdint.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/dom/element_scrolling.h"
#include "core/layout/layout_job.h"

/* One in progress. Zeroed is one not begun. */
typedef struct {
    LayoutJob *job;       /* owned; NULL outside one */
    uint8_t    phase;     /* caret_reveal.c's REVEAL_* */
    double     line[2];   /* the caret's line in a textarea's scrolling area, top and bottom */
    ElementScrollingMeasure m;
} CaretReveal;

/* The state's row of its machine's visitor. */
void caret_reveal_visit(JSContext *ctx, CaretReveal *r, JSStepVisit *v);
/* Runs it over `target`, whose selection's moving end is shown: a step code to return, or 0 once it is over. */
int caret_reveal_run(JSContext *ctx, JSStepHdr *hdr, CaretReveal *r, JSValueConst target);

#endif
