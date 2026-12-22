/* The changes an editing command makes to a tree, as a list a machine applies in order and, reversed, takes back: a
 * replacement of a Text node's data (DOM §4.10's replace data), an insertion and a removal (DOM §4.2.3 Mutation algorithms).
 * The list is a JS Array of records, so it is the flow's, and an undo step holds it (core/editing/undo_stack.h). */
#ifndef ENGINE_HOST_BROWSER_CORE_EDITING_DOM_EDIT_H
#define ENGINE_HOST_BROWSER_CORE_EDITING_DOM_EDIT_H

#include <stdbool.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "quickjs.h"

/* Declared once per agent, by core/editing/editor.c's init, and released by its release. */
void dom_edit_init(JSContext *ctx);
void dom_edit_free(void);

/* A list with no change. Owned. */
JSValue dom_edit_list(JSContext *ctx);
uint32_t dom_edit_count(JSContext *ctx, JSValueConst list);
/* The changes, appended in the order they are to be made. A text's offsets, and `before`, what an inserted node comes before
   in its parent or NULL for its end, are those that stand once the ones before were made. `text` is a string (borrowed). */
void dom_edit_text(JSContext *ctx, JSValueConst list, lxb_dom_node_t *text, uint32_t at, uint32_t count, JSValueConst with);
void dom_edit_insert(JSContext *ctx, JSValueConst list, lxb_dom_node_t *node, lxb_dom_node_t *parent, lxb_dom_node_t *before);
/* Takes `node` from where it is then. */
void dom_edit_remove(JSContext *ctx, JSValueConst list, lxb_dom_node_t *node);
/* Gives `node`, an element the list makes, the attributes of `from`. What makes the node takes them back with it. */
void dom_edit_attributes(JSContext *ctx, JSValueConst list, lxb_dom_node_t *node, lxb_dom_node_t *from);
/* Appends the changes of `more` to `list`. */
void dom_edit_append(JSContext *ctx, JSValueConst list, JSValueConst more);

/* The function whose call, with a list and whether it is taken back, makes the changes. Owned. */
JSValue dom_edit_function(JSContext *ctx);

#endif
