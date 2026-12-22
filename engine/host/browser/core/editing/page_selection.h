/* The selecting a person does in the text of a page, by the mouse and by the commands that move a selection's end: the
 * document's selection (core/dom/selection.h) set to what they select. It is Blink's SelectionController and
 * SelectionModifier outside a text control, whose selection is its own (core/editing/selection_controller.h).
 * The unit a drag began at is a live range in the document's internal slots, so it is the flow's.
 * Named residual. Not covered: a drag past the viewport's edge scrolling it, and the drag of a selection a press on it starts.
 * Next diff builds: the first, as Blink's AutoscrollController. Absence shows as: a drag past the window's foot selecting no
 * further than what is in it. */
#ifndef ENGINE_HOST_BROWSER_CORE_EDITING_PAGE_SELECTION_H
#define ENGINE_HOST_BROWSER_CORE_EDITING_PAGE_SELECTION_H

#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/editing/editing_behavior.h"
#include "core/editing/page_place.h"
#include "core/editing/selection_reveal.h"
#include "core/editing/page_place.h"
#include "core/events/event_target.h"
#include "core/layout/layout_job.h"
#include "solver/engine.h"

/* An act or a command in progress, held in its machine's state. page_selection_init readies zeroed memory. */
typedef struct {
    LayoutJob    *job;       /* owned; the places' reading */
    JSValue       target;    /* the element pressed, or the node a command goes to (owned) */
    JSValue       over;      /* selectstart's target while it is fired (owned) */
    JSValue       ev;        /* that event (owned) */
    EventFireCb   cb;
    EnginePointer act;
    SelectionReveal reveal;
    uint8_t       command;   /* EditorCommand, EDITOR_NONE for a mouse's act */
    uint8_t       fphase;
    bool          fires;     /* selectstart is being fired */
    bool          reveals;   /* the end a command moved is brought into view */
    bool          backward;
    bool          modifies;  /* a script's Selection.modify(), by `move` */
    bool          extends;
    uint8_t       move;      /* PageMove */
    double        goal;      /* the x a move by a line keeps to, NAN for none */
    JSValue       picked;    /* what is selected once it was not canceled, a live range while a listener runs (owned) */
} PageSelectionRun;

void page_selection_init(PageSelectionRun *r);
/* The state's row of its machine's visitor. */
void page_selection_visit(JSContext *ctx, PageSelectionRun *r, JSStepVisit *v);

/* Begins what `act` selects: a press at `target`, an element outside every text control, that was not
   canceled, or a move or release after one. False where it selects nothing. */
bool page_selection_begin(JSContext *ctx, PageSelectionRun *r, JSValueConst target, const EnginePointer *act);
/* Whether `c` changes the selection of the document `target` is in, which is in no control. */
bool page_selection_takes(JSContext *ctx, JSValueConst target, EditorCommand c);
void page_selection_begin_command(JSContext *ctx, PageSelectionRun *r, JSValueConst target, EditorCommand c);
/* Begins Selection API §3's modify(): the selection's focus moved by `move`, with its anchor where `extends` is false. No
   selectstart is fired for it, and nothing scrolls. */
void page_selection_begin_modify(JSContext *ctx, PageSelectionRun *r, PageMove move, bool extends);
/* Runs it: a step code to return, or 0 once it is over. `in` is a re-entry's completion, consumed on every entry. */
int page_selection_run(JSContext *ctx, JSStepHdr *hdr, PageSelectionRun *r, JSValue in, JSValue **out_cb, int *out_argc);

#endif
