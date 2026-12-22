/* The selecting a person does with the mouse in a text control: a press places the caret, a drag selects, a second click
 * takes a word and a third a paragraph, and Shift extends. It is Blink's SelectionController. What a drag in progress started
 * from is the mouse pointer's record (core/input/mouse_pointer.h), so it is the flow's.
 * Named residual. Not covered: the text of a page and of an editing host, and the drag of a selection that a press on it
 * starts. Next diff builds: the page's selection, over core/dom/selection.h. Absence shows as: a paragraph a person drags
 * over staying unselected. */
#ifndef ENGINE_HOST_BROWSER_CORE_EDITING_SELECTION_CONTROLLER_H
#define ENGINE_HOST_BROWSER_CORE_EDITING_SELECTION_CONTROLLER_H

#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/editing/caret_reveal.h"
#include "core/layout/layout_job.h"
#include "solver/engine.h"

/* An act in progress, held in its machine's state. selection_controller_init readies zeroed memory. */
typedef struct {
    LayoutJob    *job;       /* owned; the point's reading */
    JSValue       control;   /* owned */
    EnginePointer act;
    bool          selected;  /* the selection is made, and a drag's end is brought into view */
    CaretReveal   reveal;
} SelectionControllerRun;

void selection_controller_init(SelectionControllerRun *r);
/* The state's row of its machine's visitor. */
void selection_controller_visit(JSContext *ctx, SelectionControllerRun *r, JSStepVisit *v);

/* Whether the pointer selects as it moves: a press began a selection and its button is held. */
bool selection_controller_selecting(JSContext *ctx);
/* Begins what `act` does to a selection, once its events are over: a press at `target` that was not canceled, a move or a
   release. False where it does nothing. */
bool selection_controller_begin(JSContext *ctx, SelectionControllerRun *r, JSValueConst target, const EnginePointer *act);
/* Runs it: a step code to return, or 0 once it is over. */
int selection_controller_run(JSContext *ctx, JSStepHdr *hdr, SelectionControllerRun *r);

#endif
