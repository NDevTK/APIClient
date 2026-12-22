/* The default size of an `input` whose content is parts rather than a line of its value: the slider (HTML §15.5.9 "The
 * input element as a range control"), the colour well (§15.5.10), the file button and label (§15.5.13) and the date and
 * time fields (§15.5.8 "The input element as domain-specific widgets"). The standard leaves the parts to the agent and a page
 * observes their sizes, so they are Chrome for Testing 159.0.8154.112's, measured (fixture/inputparts.h): Blink's shadow
 * trees of these controls laid out over the control's own font, the date and time fields' texts in its `en-US` locale.
 *
 * Named residual. Not covered: what the parts paint but the slider and the well, the fields and the file button being
 * unpainted. Next diff builds: their texts as core/layout/control_text.h's sequences, the button as a box of its own.
 * Absence shows as: an empty box where Chrome shows "Choose File" or "mm/dd/yyyy". */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_INPUT_PART_SIZE_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_INPUT_PART_SIZE_H

#include <stdbool.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"
#include "core/html/html_form.h"

/* Whether an `input` in `state` is made of such parts. */
bool input_part_state(HtmlInputState state);

/* The content box's default inline and block sizes of `el`, an `input` in such a state, whose style has been asked. */
void input_part_default_size(lxb_dom_element_t *el, HtmlInputState state, CssPx *inline_size, CssPx *block_size);

/* The control's baseline from its top content edge, its content height being `content` and its bottom border edge `border_end`
   from there. */
CssPx input_part_baseline(lxb_dom_element_t *el, HtmlInputState state, CssPx content, CssPx border_end);

/* Where a slider's thumb is between its minimum (0) and its maximum (1), and a colour well's value as 0xRRGGBB. */
double input_part_slider_position(lxb_dom_element_t *el);
uint32_t input_part_color(lxb_dom_element_t *el);

#endif
