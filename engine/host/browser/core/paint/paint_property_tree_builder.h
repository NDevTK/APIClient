/* The places and the clips of a paint: Blink's PaintPropertyTreeBuilder. Each element painted is given where its box stands
 * and what cuts it, as numbers of the display list's records (core/paint/display_list.h's DisplayPlace and DisplayClip):
 *   - its box stands where its containing block's contents do: in the window for a box the viewport holds, on the page for
 *     one in the initial containing block, and otherwise in a place of its own for each scroll container above it;
 *   - a sticky box, and what it moves, stands in a place of its own inside that;
 *   - on the plane of a transformed box, that box stands on the plane, and what is inside it follows from there;
 *   - it is under the clips core/paint/clip_chain.h finds over it, each standing where the box that makes it does, and none from
 *     beyond the plane it is on: those cut the plane's image.
 * The records are of one walk, read from the running flow's cascade, layout and scroll positions. */
#ifndef ENGINE_HOST_BROWSER_CORE_PAINT_PAINT_PROPERTY_TREE_BUILDER_H
#define ENGINE_HOST_BROWSER_CORE_PAINT_PAINT_PROPERTY_TREE_BUILDER_H

#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "core/paint/clip_chain.h"
#include "core/paint/display_list.h"
#include "quickjs.h"

typedef struct PaintPropertyTreeBuilder PaintPropertyTreeBuilder;

/* A builder over the empty list `out`, painted for the window of `ctx`'s realm. The caller's to free, before `out`. */
PaintPropertyTreeBuilder *paint_property_tree_builder_begin(JSContext *ctx, DisplayList *out);
void paint_property_tree_builder_free(PaintPropertyTreeBuilder *b);

/* Where `el`'s own box stands under the clips `which` names, or for CLIP_CHAIN_CONTENTS what is laid out inside it.
   clip_chain_ask of the same is answered in this activation. */
DisplayState paint_property_tree_state(PaintPropertyTreeBuilder *b, lxb_dom_element_t *el, ClipChain which, const char *asker);

/* Enters the plane of `el`, whose box a transform lays on one of its own (css_transform_paints_apart), in the place its box
   stands in, and answers the plane; and leaves it, answering that place with no clip. What is laid between the two is on it. */
uint32_t paint_property_tree_plane_enter(PaintPropertyTreeBuilder *b, lxb_dom_element_t *el, const char *asker);
DisplayState paint_property_tree_plane_leave(PaintPropertyTreeBuilder *b, lxb_dom_element_t *el);
/* The coordinates marks are being laid in: the innermost plane's, or NULL for the client's. Good until the next enter. */
const ElementViewFrame *paint_property_tree_frame(const PaintPropertyTreeBuilder *b);

/* The number of scroll container `el` in the list. */
uint32_t paint_property_tree_scroller(PaintPropertyTreeBuilder *b, lxb_dom_element_t *el, const char *asker);

/* The page's place, which the window's scroll position moves. */
uint32_t paint_property_tree_page(const PaintPropertyTreeBuilder *b);

/* The scroll containers the list's places name, in the order of their numbers from 1: `*n` of them, borrowed. */
lxb_dom_element_t *const *paint_property_tree_scrollers(const PaintPropertyTreeBuilder *b, size_t *n);

#endif
