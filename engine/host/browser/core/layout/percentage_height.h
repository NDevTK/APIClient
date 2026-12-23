/* css-sizing-3 §5.2.1 "Intrinsic Contributions of Percentage-Sized Boxes" in the block axis of a flex item: a percentage
 * height below an item whose height its flex container gives it is cyclic while the container is sized, where it behaves
 * as `auto`, and resolves against the item's used height in the layout that follows (css-flexbox-1 §9.4 "Cross Size
 * Determination" step 11, "redo layout for its contents, treating this used size as its definite cross size so that
 * percentages can be resolved"; §9.8 "Definite and Indefinite Sizes"). A container holding one is sized in a lines context
 * (core/layout/layout_job.h). */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_PERCENTAGE_HEIGHT_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_PERCENTAGE_HEIGHT_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/layout/layout_job.h"
#include "core/layout/layout_question.h"

/* Whether a percentage below `item` that can resolve against its height can change the size `item` contributes on an axis
   (`vertical` for the block one): one of a box whose containing block it is, or, where it is a flex or grid container, of
   its own items'. A box sized on that axis "as if the element had no content" contributes the same whatever is in it, so
   nothing below one is read: CSS Conditional 5 §5.1 gives every query container that containment on the axes it answers
   queries over, and its descendants' styles are then questions over the size being computed. False ("not yet") with the
   question suspended for the caller's drive; `*out` is a fact of computed values and is the same in every context. */
bool percentage_height_ask(lxb_dom_element_t *item, bool vertical, bool *out);

/* The body of LAYOUT_Q_PERCENTAGE_HEIGHT (core/layout/layout_job.h's LayoutBody). */
bool percentage_height_question_run(LayoutQuestion q, LayoutAnswer *a);

#endif
