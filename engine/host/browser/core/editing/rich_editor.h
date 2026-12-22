/* The editing commands in an editing host (HTML §6.8.1 Making document regions editable: The contenteditable content
 * attribute): what a person types, deletes, cuts and pastes there, as changes to its tree. It is Blink's TypingCommand with
 * InsertText, InsertParagraphSeparator, InsertLineBreak and DeleteSelection commands, over the document's selection. Each
 * command is phases that read the tree and its styles, and make the changes they plan by core/editing/dom_edit.h, all of
 * them one part of an undo step.
 * Named residual. Not covered: the style a deleted text or a merged line had, which Blink gives the next text typed or a
 * `span`; a Backspace, or an Enter, over a table; and a pasted text beside a list item's or an empty host's, whose lines
 * Chrome 159.0.8154.112 makes blocks of their own. Next diff builds: a merged line's `span`. Absence shows as: a paragraph
 * joined to a heading taking the heading's size. */
#ifndef ENGINE_HOST_BROWSER_CORE_EDITING_RICH_EDITOR_H
#define ENGINE_HOST_BROWSER_CORE_EDITING_RICH_EDITOR_H

#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/editing/editing_behavior.h"
#include "core/editing/selection_reveal.h"
#include "core/events/event_target.h"
#include "core/layout/layout_job.h"

/* A command in progress, held in its machine's state. rich_editor_init readies zeroed memory. */
typedef struct {
    LayoutJob  *job;         /* owned; a phase's reading */
    JSValue     host;        /* the editing host (owned) */
    JSValue     target;      /* what the events go to (owned) */
    JSValue     text;        /* what is inserted, a string or JS_NULL (owned) */
    JSValue     ranges;      /* the event's target ranges, a list of StaticRange objects (owned) */
    JSValue     range;       /* what the command replaces or deletes, a live range (owned) */
    JSValue     end_block;   /* the block a deletion ended in, to be merged (owned) */
    JSValue     caret;       /* where the caret stands after the changes made so far, a live range (owned) */
    JSValue     before;      /* the selection the command began at, as undo_stack_dom_edit takes it (owned) */
    JSValue     plan;        /* the changes of the phase (owned) */
    JSValue     made;        /* the changes made (owned) */
    JSValue     ev;          /* the event being fired (owned) */
    JSValue     data;        /* its DataTransfer, JS_NULL for none (owned) */
    JSValue     caret_node;  /* the caret once the plan is made: its node and offset (owned) */
    uint32_t    caret_offset;
    uint32_t    done, upto;  /* how many code units of the text went in, and once the plan is made */
    uint32_t    added;       /* the code units before the caret in its node that went in last */
    EventFireCb cb;
    SelectionReveal reveal;
    uint8_t     command;     /* EditorCommand */
    uint8_t     phase, fphase;
    bool        applying;    /* the plan is being made */
    bool        cuts;        /* the range was not empty */
    bool        more;        /* some of the text is still to go in */
} RichEditorRun;

void rich_editor_init(RichEditorRun *r);
/* The state's row of its machine's visitor. */
void rich_editor_visit(JSContext *ctx, RichEditorRun *r, JSStepVisit *v);

/* Whether `c` is an edit at `el` of the editing host the document's selection is in, but for the history's, which an undo step
   answers for (undo_stack_target). */
bool rich_editor_takes(JSContext *ctx, JSValueConst el, EditorCommand c);
/* Begins `c` in the editing host `host` is in, with `text` (borrowed) for one that inserts, its line breaks each a line feed,
   and `beforeinput` at `target`, or at the host for JS_NULL. */
void rich_editor_begin(JSContext *ctx, RichEditorRun *r, EditorCommand c, JSValueConst host, JSValueConst target,
                       JSValueConst text);
/* Runs it: a step code to return, or 0 once it is over. `in` is a re-entry's completion, consumed on every entry. */
int rich_editor_run(JSContext *ctx, JSStepHdr *hdr, RichEditorRun *r, const char *input_type, JSValue in, JSValue **out_cb,
                    int *out_argc);

#endif
