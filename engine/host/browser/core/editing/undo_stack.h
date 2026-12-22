/* The edits a person can take back and bring again in a document, newest last: Blink's UndoStack, with TypingCommand's rule of
 * what one step holds. Both stacks are values in the document's internal slots, so they are the flow's.
 * Named residual. Not covered: a step over an editing host, and a text a script changed under a step, whose nodes Chrome still
 * edits where this leaves the text alone. Next diff builds: the steps of an editing host's DOM edits. Absence shows as:
 * Control+Z in a contenteditable doing nothing. */
#ifndef ENGINE_HOST_BROWSER_CORE_EDITING_UNDO_STACK_H
#define ENGINE_HOST_BROWSER_CORE_EDITING_UNDO_STACK_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "core/editing/editing_behavior.h"
#include "core/editing/editing_text.h"

/* `command` is replacing [`start`, `end`) of `control`'s text `t` with `text`, a string: a step of its own, or more of the
   step a person's typing has open. What could be brought again no longer can. */
void undo_stack_edit(JSContext *ctx, JSValueConst control, const EditingText *t, EditorCommand command, size_t start,
                     size_t end, JSValueConst text);
/* What the person does next in the document of `n` is a step of its own. */
void undo_stack_close_typing(JSContext *ctx, lxb_dom_node_t *n);
/* `control` holds another kind of text now, and none of its steps can be taken back. */
void undo_stack_forget(JSContext *ctx, lxb_dom_node_t *control);

/* The control of the newest step to take back, or to bring again for `redo`, in the document of `n`. Owned; JS_NULL for
   none. */
JSValue undo_stack_target(JSContext *ctx, lxb_dom_node_t *n, bool redo);
/* Takes that step back, or brings it again, with the selection that stood there: whether the text changed. It did not where
   a script had changed it, or where the person cannot (`mutable` false), and the caret is then at its start. */
bool undo_stack_apply(JSContext *ctx, lxb_dom_node_t *n, bool redo, bool mutable);

#endif
