/* PRIMARY, X11's clipboard of what is selected: Blink's FrameSelection::NotifyEventHandlerForSelectionChange and
 * SystemClipboard over the selection buffer. A person's act that selected writes the text there, and the middle button pastes
 * it (EDITOR_PASTE_GLOBAL_SELECTION). */
#ifndef ENGINE_HOST_BROWSER_CORE_EDITING_PRIMARY_SELECTION_H
#define ENGINE_HOST_BROWSER_CORE_EDITING_PRIMARY_SELECTION_H

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/html/inner_text.h"

/* A write in progress. primary_selection_init readies zeroed memory. */
typedef struct { InnerTextRun page; } PrimarySelectionRun;

void primary_selection_init(PrimarySelectionRun *r);
/* The state's row of its machine's visitor. */
void primary_selection_visit(JSContext *ctx, PrimarySelectionRun *r, JSStepVisit *v);
/* Writes what is selected in `control`, or in the page's own text for JS_NULL; nothing for no selection. A password goes there
   too, as in Chrome 159.0.8154.112. A step code to return, or 0 once it is over. */
int primary_selection_run(JSContext *ctx, JSStepHdr *hdr, PrimarySelectionRun *r, JSValueConst control);

#endif
