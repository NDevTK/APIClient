/* The editor: what a person's editing command does to the text they edit, with the events of UI Events §3.4.3 Input Event
 * Types and Input Events Level 2's inputTypes around it. It is Blink's Editor, SelectionModifier and TypingCommand over a
 * text control: an `input` with a text entry cursor position or a `textarea`, whose state is the control's own
 * (core/html/text_control_selection.h, core/html/input_value.h), so it is the flow's. What a command does to a page's
 * selection is core/editing/page_selection.h's, and to an editing host's content core/editing/rich_editor.h's. */
#ifndef ENGINE_HOST_BROWSER_CORE_EDITING_EDITOR_H
#define ENGINE_HOST_BROWSER_CORE_EDITING_EDITOR_H

#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/editing/caret_reveal.h"
#include "core/editing/clipboard_commands.h"
#include "core/editing/editing_behavior.h"
#include "core/editing/page_selection.h"
#include "core/editing/primary_selection.h"
#include "core/editing/rich_editor.h"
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
    ClipboardCommandRun clipboard;
    PageSelectionRun page;   /* a command over the document's selection */
    RichEditorRun rich;      /* one over an editing host's content */
    PrimarySelectionRun primary;
    bool        refused;    /* a beforeinput was canceled, or a listener left nothing to edit */
} EditorRun;

void editor_run_init(EditorRun *r);
/* The state's row of its machine's visitor. */
void editor_run_visit(JSContext *ctx, EditorRun *r, JSStepVisit *v);

/* Whether `el` is a text the command `c` works on, so that the key giving it is no scroll, or `c` one of the clipboard's,
   whose events every element takes, or a history command there is a step for. A control that is not mutable takes the moves
   and the selection, and an edit of it does nothing. */
bool editor_takes(JSContext *ctx, JSValueConst el, EditorCommand c);
/* Whether an edit at `el` changes something: a control that is mutable, or an editing host the selection is in. */
bool editor_edits(JSContext *ctx, JSValueConst el);
/* Begins `c` at `el`, which takes it; `text` (borrowed) is what EDITOR_INSERT_TEXT inserts. */
void editor_begin(JSContext *ctx, EditorRun *r, JSValueConst el, EditorCommand c, JSValueConst text);
/* Runs it: a step code to return, or 0 once it is over. `in` is a re-entry's completion, consumed on every entry. */
int editor_run(JSContext *ctx, JSStepHdr *hdr, EditorRun *r, JSValue in, JSValue **out_cb, int *out_argc);

/* The machine of a command given by the window's own menu, declared once per agent by core/events/event.c. */
void editor_init(JSContext *ctx);
void editor_free(void);
/* The command the person chose by Blink's name `command` (editing_behavior.h), "Copy", as a call frame a flow installs at a
   task boundary (solver/engine.c's presented act): it goes to what a key would. NULL for a name that is no command. Owned by
   the caller. */
JSValue *editor_person_command_flow(JSContext *ctx, const char *command);

#endif
