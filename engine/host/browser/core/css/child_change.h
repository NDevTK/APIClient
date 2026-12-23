/* A child is being inserted under a node or removed from it, or a Text child's data written: what of the flow's kept layout and
 * styles that can reach, decided before the write from where the parent stands and from the sheets the flow resolved against, as
 * core/css/attribute_change.h decides an attribute's. Blink's StyleEngine asks its RuleFeatureSet the same (ChildrenChanged).
 * A write below an element that `display: none` leaves without a box, which is every write in a `head`, moves no box unless a
 * selector reads the change: `:has()` of what comes or goes, or `:empty` of the parent.
 *
 * Named residual. Not covered: a parent that has a box, whose own layout and what reads its children's order is all such a write
 * moves. Next diff: that answer, with the features `:nth-*`, `:first-*`, `:last-*`, `:only-*`, `+` and `~` make of a rule. Its
 * absence shows as `_layoutJobsKept` standing for an element inserted between two reads of layout. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CHILD_CHANGE_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CHILD_CHANGE_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

/* `node` is about to be linked under `parent`, unlinked from it, or, where it is a Text node there, given other data. Called before
   the write, outside any layout activation; raises the cascade input the write is. */
void child_change_written(lxb_dom_node_t *parent, lxb_dom_node_t *node);

/* Whether the children of `parent`, which changed, show nowhere but in what reads them itself (a style sheet, the title): the
   document's visual update is then not theirs to raise. */
bool child_change_is_unseen(lxb_dom_node_t *parent);

#endif
