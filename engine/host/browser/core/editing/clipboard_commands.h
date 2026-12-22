/* Clipboard API §8 Clipboard Actions as a person's command performs them: the copy, cut or paste event and the clipboard's
 * reading and writing around it. The deletion of a cut and the insertion of a paste are the editor's
 * (core/editing/editor.h), which runs this first. It is Blink's ClipboardCommands.
 * Named residual. Not covered: a clipboard's formats but text. Next diff builds: `text/html`, which a copy of a page's text
 * writes beside it. Absence shows as: a pasted bold word plain. */
#ifndef ENGINE_HOST_BROWSER_CORE_EDITING_CLIPBOARD_COMMANDS_H
#define ENGINE_HOST_BROWSER_CORE_EDITING_CLIPBOARD_COMMANDS_H

#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/editing/editing_behavior.h"
#include "core/events/event_target.h"
#include "core/html/inner_text.h"

/* An action in progress, held in its machine's state. clipboard_commands_init readies zeroed memory. */
typedef struct {
    JSValue     ev;       /* the event being fired (owned) */
    JSValue     data;     /* its DataTransfer (owned) */
    JSValue     text;     /* the clipboard's text, for a paste (owned) */
    EventFireCb cb;
    InnerTextRun page;    /* the reading of the document's selection, for a copy of a page's text */
    uint32_t    req;      /* the outstanding read */
    uint8_t     stage, fphase;
} ClipboardCommandRun;

void clipboard_commands_init(ClipboardCommandRun *r);
/* The state's row of its machine's visitor. */
void clipboard_commands_visit(JSContext *ctx, ClipboardCommandRun *r, JSStepVisit *v);

/* Whether `c` is one of these actions. */
bool clipboard_commands_is(EditorCommand c);
/* Whether `c` does nothing at `el`, not even an event: a password is neither copied nor cut. */
bool clipboard_commands_ignores(JSValueConst el, EditorCommand c);
/* The element the events of an action begun at `el` go to: the control itself, else the element the document's selection
   starts in, else `el`, as where only a caret is elsewhere. Owned. */
JSValue clipboard_commands_target(JSContext *ctx, JSValueConst el);
/* What is selected in `target`, a string, or JS_UNDEFINED for nothing and outside a text control. Owned. */
JSValue clipboard_commands_selected(JSContext *ctx, JSValueConst target);
/* Performs `c` at `target`: a step code to return, or 0 with whether the editor goes on to edit and, for a paste, the
   text it inserts (owned). `in` is a re-entry's completion, consumed on every entry. */
int clipboard_commands_run(JSContext *ctx, JSStepHdr *hdr, ClipboardCommandRun *r, JSValueConst target, EditorCommand c, JSValue in,
                           bool *edits, JSValue *text, JSValue **out_cb, int *out_argc);

#endif
