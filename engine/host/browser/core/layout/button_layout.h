/* HTML §15.5.3 "Button layout", for the elements §15.5.4 "The button element" and §15.5.12 "The input element as
 * a button" say are expected to use it, and the vertical placement of their content, which that section does
 * not state and Chrome computes.
 *
 * §15.5.3: "The element is expected to establish a new formatting context for its contents", whose type its
 * `display` decides. Where that is a block formatting context, Chrome 155.0.8059.84 starts the content
 * max(0, (content box height - content height) / 2) below the top content edge on the block axis, the half
 * truncated to Blink's LayoutUnit: centred, or at the top when it overflows. The content height is the laid-out
 * content's, floats included and css-contain-2 §3.1 ignored; `align-content` does not move it, a vertical-rl
 * button centres on its horizontal block axis, and a `flex` or `grid` button has no offset. The measured rows
 * are engine/host/fixture/buttonlayout.h's. */

/* Named residual: §15.5.3's `display` mapping is not covered — a `button` whose computed `display` has an inline
 * outer type behaves as `inline-block`, and one with any other value outside `grid`, `inline-grid`, `flex`,
 * `inline-flex`, `none` and `contents` as `flow-root`, while layout reads the computed value. Next: one used
 * display every layout reader asks. Absence shows as a `display: inline` button's `height` not applying and a
 * `display: table` button getting a table wrapper. */

/* Named residual: §15.5.9's color well and §15.5.11's file upload button also use button layout; this engine
 * builds no box content for either widget, so `button_layout_used` does not name them. Next: build those
 * widgets' boxes and name them here. Absence shows as an `<input type=color>` drawing no swatch. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_BUTTON_LAYOUT_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_BUTTON_LAYOUT_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"

/* Whether `el` is expected to use button layout when it generates a box: a `button` (§15.5.4), or an `input` in
   the Submit Button, Reset Button or Button state (§15.5.12). */
bool button_layout_used(lxb_dom_element_t *el);

/* Whether `el` uses button layout and its box is a block container, so the formatting context §15.5.3 has it
   establish is a block formatting context and its content takes `button_layout_content_offset_ask`'s offset. */
bool button_layout_flow_root(lxb_dom_element_t *el);

/* How far below its top content edge `el`'s in-flow content starts on the physical axis `vertical` names (see
   the header): zero on the inline axis and for every box `button_layout_flow_root` rejects. False ("not yet")
   when the content box or the content height was deferred, with `*out` unwritten. */
bool button_layout_content_offset_ask(lxb_dom_element_t *el, bool vertical, CssPx *out);

#endif
