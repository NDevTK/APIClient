/* An element state a pseudo-class matches on is changing (Selectors 4 §9 "User Action Pseudo-classes"): what of the flow's
 * kept layout and styles the change can reach, decided from the sheets the flow resolved against before the write. Blink's
 * Element::PseudoStateChanged and its RuleFeatureSet's invalidation sets.
 *
 * A change reaches a style only through a selector that names the state on a compound an element whose state changes may
 * match (core/css/rule_set.h's features), or through the UA origin's own reading of it. With none, no style moves and
 * nothing is written. Otherwise the styles it can reach are resolved again, those of the elements whose rules it may move and of
 * what is below them, and the layout stays where every such rule declares only properties no layout question reads.
 *
 * Named residual. Not covered: a rule a change may move whose values come out as they were is taken for one that moved, and what is
 * below an element is resolved again where it inherits nothing that moved. Next diff: the computed values before and after
 * compared, and what is below let go only where one it inherits differs. Its absence shows as `_layoutStackedDeferred` rising by
 * a page's boxes for a hover over an element whose `:hover` rule declares what it already has.
 */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_PSEUDO_STATE_CHANGE_H
#define ENGINE_HOST_BROWSER_CORE_CSS_PSEUDO_STATE_CHANGE_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/css/rule_set.h"
#include "quickjs.h"

/* `state` (hover or active) is moving from the designation `was` to `now`, either NULL, in `docctx`'s document. Called
   before the write, outside any layout activation; it raises the cascade input the change is, if it is one. */
void pseudo_state_designation_changing(JSContext *docctx, RuleFeatureState state, lxb_dom_node_t *was,
                                       lxb_dom_node_t *now);

/* The focused area is moving from `was` to `now`, either NULL, each indicated (`:focus-visible`) or not. The same call. */
void pseudo_state_focus_changing(JSContext *docctx, lxb_dom_node_t *was, bool was_indicated, lxb_dom_node_t *now,
                                 bool now_indicated);

#endif
