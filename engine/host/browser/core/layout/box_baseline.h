/* css-align-3 §9.1 "Determining the Baselines of a Box": the first baseline set of a box that an alignment
 * context takes from one of its items, as the alphabetic baseline in `horizontal-tb`. Each layout model answers
 * for its own box: a block container from its first in-flow line box or block-level child "that contributes a
 * set of first/last baselines", a grid container from css-grid-1 §10.6 and a flex container from css-flexbox-1
 * §8.5. A replaced element has none. A table's first row is refused by name. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_BOX_BASELINE_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_BOX_BASELINE_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"
#include "core/layout/layout_question.h"

/* `el`'s first baseline as the distance from its border-box top, with `*has` false when it has no first
   baseline set, which the caller's alignment context then synthesizes. False is "not yet". */
bool box_first_baseline_ask(lxb_dom_element_t *el, bool *has, CssPx *out);
/* The same baseline read; the return value is `*has`, and `*out` is written only then. */
bool box_first_baseline(lxb_dom_element_t *el, CssPx *out);

/* Flex or grid container `container`'s first baseline from its top content edge, as LAYOUT_Q_BASELINE: an item that is
   itself such a container is another question, so nested containers nest no C frame. False is "not yet". */
bool box_baseline_container_ask(lxb_dom_element_t *container, bool *has, CssPx *out);
/* The body of LAYOUT_Q_BASELINE (core/layout/layout_job.h's LayoutBody). */
bool box_baseline_question_run(LayoutQuestion q, LayoutAnswer *a);

#endif
