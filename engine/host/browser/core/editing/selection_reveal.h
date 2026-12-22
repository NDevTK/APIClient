/* Showing the moving end of the document's selection once a person's command moved it: Blink's FrameSelection::RevealSelection,
 * each scrolling box around it scrolled to its nearest edge. A text control's own caret is caret_reveal.h's. */
#ifndef ENGINE_HOST_BROWSER_CORE_EDITING_SELECTION_REVEAL_H
#define ENGINE_HOST_BROWSER_CORE_EDITING_SELECTION_REVEAL_H

#include <stdbool.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/dom/element_scrolling.h"
#include "core/layout/layout_job.h"

/* One in progress. Zeroed is one not begun. */
typedef struct {
    LayoutJob               *job;     /* owned; NULL outside one */
    ElementScrollingIntoView walk;    /* DOM nodes of the running flow, which a fork shares by address */
    bool                     walks;
} SelectionReveal;

/* The state's row of its machine's visitor. */
void selection_reveal_visit(JSContext *ctx, SelectionReveal *r, JSStepVisit *v);
/* Runs it: a step code to return, or 0 once it is over. */
int selection_reveal_run(JSContext *ctx, JSStepHdr *hdr, SelectionReveal *r);

#endif
