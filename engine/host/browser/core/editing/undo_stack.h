/* The edits a person can take back and bring again in a document, newest last: Blink's UndoStack, with TypingCommand's rule of
 * what one step holds. Both stacks are values in the document's internal slots, so they are the flow's.
 * Named residual. Not covered: a value a script replaced under a step, whose own text nodes Chrome 159.0.8154.112 still edits
 * beside the new text. Next diff builds: the control's inner editor as nodes, which a step names. Absence shows as: Control+Z
 * and Control+Shift+Z after `value=` leaving the text where Chrome writes the old one in again. */
#ifndef ENGINE_HOST_BROWSER_CORE_EDITING_UNDO_STACK_H
#define ENGINE_HOST_BROWSER_CORE_EDITING_UNDO_STACK_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"
#include "core/dom/selection.h"
#include "core/editing/dom_edit.h"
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
   a script had changed it, or where the person cannot (`mutable` false), and the caret is then at its start. `*focuses`
   is whether the control takes the focus with it, as in Blink where the document's selection moves: not where the edit alone
   left the caret there. */
bool undo_stack_apply(JSContext *ctx, lxb_dom_node_t *n, bool redo, bool mutable, bool *focuses);

/* `command` made `changes`, a list of core/editing/dom_edit.h's, in the editing host `host`: a step of its own, or more of the
   open typing. `before` and `after` are the selections around it, each [start node, offset, end node, offset, backward], and
   `after` JS_UNDEFINED where a script took the caret's place away (all borrowed). */
void undo_stack_dom_edit(JSContext *ctx, JSValueConst host, EditorCommand command, JSValueConst changes, JSValueConst before,
                         JSValueConst after);
/* The changes of the newest step, one over the editing host undo_stack_target answered. Owned. */
JSValue undo_stack_dom_changes(JSContext *ctx, lxb_dom_node_t *n, bool redo);
/* That step was taken back or brought again: whether `*p`, the selection that stood there, can be again. */
bool undo_stack_dom_applied(JSContext *ctx, lxb_dom_node_t *n, JSValueConst changes, bool redo, SelectionPoints *p);

#endif
