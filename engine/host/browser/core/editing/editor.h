/* The editor: what a person's editing command does to the text they edit, with the events of UI Events §3.4.3 Input Event
 * Types and Input Events Level 2's inputTypes around it. It is Blink's Editor, SelectionModifier and TypingCommand over a
 * text control: an `input` with a text entry cursor position or a `textarea`. Its state is the control's own
 * (core/html/text_control_selection.h, core/html/input_value.h), so it is the flow's.
 * Named residual. Not covered: an editing host (contenteditable), the clipboard's commands and the undo stack. Next diff
 * builds: the clipboard's. Absence shows as: Control+C in a field copying nothing. */
#ifndef ENGINE_HOST_BROWSER_CORE_EDITING_EDITOR_H
#define ENGINE_HOST_BROWSER_CORE_EDITING_EDITOR_H

#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/editing/caret_reveal.h"
#include "core/editing/editing_behavior.h"
#include "core/events/event_target.h"
#include "core/layout/layout_job.h"

/* A command in progress, held in its machine's state. editor_run_init readies zeroed memory. */
typedef struct {
    LayoutJob  *job;        /* owned; the lines a move or a deletion reads, while it reads them */
    JSValue     target;     /* the control (owned) */
    JSValue     text;       /* EDITOR_INSERT_TEXT's; from the edit on, what went in (owned) */
    JSValue     ev;         /* the event being fired (owned) */
    EventFireCb cb;
    uint8_t     command;    /* EditorCommand */
    uint8_t     stage, fphase;
    bool        edited;     /* the text changed, so `input` follows */
    CaretReveal reveal;
    bool        refused;    /* a beforeinput was canceled, or a listener left nothing to edit */
} EditorRun;

void editor_run_init(EditorRun *r);
/* The state's row of its machine's visitor. */
void editor_run_visit(JSContext *ctx, EditorRun *r, JSStepVisit *v);

/* Whether `el` is a text the command `c` works on, so that the key giving it is no scroll. A control that is not mutable
   takes the moves and the selection, and an edit of it does nothing. */
bool editor_takes(JSContext *ctx, JSValueConst el, EditorCommand c);
/* Begins `c` at `el`, which takes it; `text` (borrowed) is what EDITOR_INSERT_TEXT inserts. */
void editor_begin(JSContext *ctx, EditorRun *r, JSValueConst el, EditorCommand c, JSValueConst text);
/* Runs it: a step code to return, or 0 once it is over. `in` is a re-entry's completion, consumed on every entry. */
int editor_run(JSContext *ctx, JSStepHdr *hdr, EditorRun *r, JSValue in, JSValue **out_cb, int *out_argc);

#endif
