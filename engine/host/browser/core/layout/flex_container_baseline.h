/* css-flexbox-1 §8.5 "Flex Container Baselines": a flex container's first baseline set, as the
 * alphabetic baseline in `horizontal-tb`. Its readers are the inline formatting context, which aligns an
 * `inline-flex` by its first baseline (css-inline-3 §4.2.1 "Alignment Baseline Source: the baseline-source
 * longhand": `auto` "specifies last-baseline alignment for inline-block, first-baseline alignment for everything
 * else"), a block container's baseline walk, and css-align-3 §9.1's baseline of an item that is itself a flex
 * container (core/layout/box_baseline.h). */
/* Named residual. Not covered: §4's anonymous item as the item that gives the baseline, an item in
 * last-baseline alignment, and the last baseline set, each refused by name. Next diff builds: the anonymous
 * item's placement in core/layout/flex_position.h. How its absence would show: a flex container whose first
 * item is bare text aborting at this file's refusal. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_FLEX_CONTAINER_BASELINE_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_FLEX_CONTAINER_BASELINE_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"

/* `container`'s first baseline, as the distance from its top content edge, with `*has` false when it has no
   flex item (§8.5: "the flex container has no first main-axis baseline set"). False is "not yet". */
bool flex_container_first_baseline_ask(lxb_dom_element_t *container, bool *has, CssPx *out);
/* The half of LAYOUT_Q_BASELINE's body (core/layout/box_baseline.h) that derives it, which nothing else calls. */
bool flex_container_first_baseline_run(lxb_dom_element_t *container, bool *has, CssPx *out);
/* The same baseline read; the return value is `*has`. */
bool flex_container_first_baseline(lxb_dom_element_t *container, CssPx *out);

#endif
