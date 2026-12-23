/* css-shadow-1 §4.1 "Flattening the DOM into an Element Tree": "the rest of CSS needs a single unified tree
 * structure to work with", the flat tree, after Selectors. The same nodes as the DOM, with three
 * differences: a shadow host's children are its shadow root's children, a slot's children are its assigned
 * nodes (its own children when nothing is assigned), and a host's light child that no slot was assigned is in no
 * flat tree at all. Every layout and style walk over parents or children uses these accessors, so the walks
 * agree on one tree; Blink's FlatTreeTraversal is the analogue. Slot assignment and the shadow root association
 * live on the wrappers (per flow), and are read in the node's document's realm. */
#ifndef ENGINE_HOST_BROWSER_CORE_DOM_FLAT_TREE_H
#define ENGINE_HOST_BROWSER_CORE_DOM_FLAT_TREE_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

/* `n`'s flat-tree parent: its assigned slot, the host of the shadow root it is a child of, or its DOM parent.
   NULL for the root, and for a node in no flat tree (a host's unassigned light child, the children of a slot
   that has assigned nodes, and everything below either). `n` is never a shadow root, which is no flat-tree node
   (asserted). */
lxb_dom_node_t *flat_tree_parent(const lxb_dom_node_t *n);

/* Whether `n` is a flat-tree descendant of `ancestor`, which it is not of itself. */
bool flat_tree_is_descendant(const lxb_dom_node_t *n, const lxb_dom_node_t *ancestor);

/* `n`'s first and last flat-tree children, NULL when it has none. */
lxb_dom_node_t *flat_tree_first_child(const lxb_dom_node_t *n);
lxb_dom_node_t *flat_tree_last_child(const lxb_dom_node_t *n);

/* `n`'s next and previous flat-tree siblings under `flat_tree_parent(n)`, NULL at either end; `n` is in a flat
   tree and is not its root (asserted). */
lxb_dom_node_t *flat_tree_next_sibling(const lxb_dom_node_t *n);
lxb_dom_node_t *flat_tree_prev_sibling(const lxb_dom_node_t *n);

/* One step of the flat tree's pre-order within `root`: `n`'s first flat-tree child unless `skip_subtree`, else
   the next flat-tree sibling of `n` or of its nearest flat-tree ancestor below `root`; NULL once the walk leaves
   `root`. `n` is `root` or a flat-tree descendant of it (asserted). CSS 2.1 Appendix E §E.1's tree order
   ("Preorder depth-first traversal of the rendering tree") is this walk. */
lxb_dom_node_t *flat_tree_next_in(const lxb_dom_node_t *n, const lxb_dom_node_t *root, bool skip_subtree);

/* The pre-order over every node of `root`'s shadow-including tree but its shadow roots, for a walk that must reach the
   nodes in no flat tree too: a node's flat-tree children, then its children in no flat tree (a host's unassigned light
   children, the children of a slot that has assigned nodes). Each node has one place in it, after its
   flat_tree_covering_parent. NULL once the walk leaves `root`. */
lxb_dom_node_t *flat_tree_covering_next(const lxb_dom_node_t *n, const lxb_dom_node_t *root);
/* The same step past everything that is below `n`. */
lxb_dom_node_t *flat_tree_covering_next_past(const lxb_dom_node_t *n, const lxb_dom_node_t *root);
/* `n`'s flat-tree parent, or its DOM parent where it is in no flat tree. */
lxb_dom_node_t *flat_tree_covering_parent(const lxb_dom_node_t *n);
/* Whether `a` comes before `b` in that order, two nodes of one shadow-including tree with neither above the other. */
bool flat_tree_covering_precedes(const lxb_dom_node_t *a, const lxb_dom_node_t *b);

#endif
