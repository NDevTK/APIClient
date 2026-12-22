/* A form control's default intrinsic content size: Blink's LayoutBox::DefaultIntrinsicContentInlineSize and
 * DefaultIntrinsicContentBlockSize at Chromium 159.0.8154.112, for a text field and a textarea over
 * layout_text_control's GetAvgCharWidth and for a checkbox or radio over its theme part. HTML §15.5.16 "The input element as a text
 * entry widget" states a field's inline size as "converting a character width to pixels" over the `size`
 * attribute and leaves the rounding to the agent; a page observes Chrome's, so it is followed (lane scratchpad
 * paint10-chrome/types-chrome155.txt). Like css-contain-2 §3.1's size containment, the default size replaces
 * what the box's content would contribute, in both axes. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_LAYOUT_TEXT_CONTROL_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_LAYOUT_TEXT_CONTROL_H

#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"

/* Whether `el` has a default intrinsic content size; when it has, `*inline_size` and `*block_size` are its
   content-box inline and block sizes in CSS pixels. A form control whose default size this engine does not
   build yet crashes here, naming it. `el`'s style has been asked. */
bool layout_text_control_default_size(lxb_dom_element_t *el, CssPx *inline_size, CssPx *block_size);

/* A default-sized control's first and last baseline, as a distance from its top content edge: a text field's
   inner editor line's (Blink takes an inline-block's from that line), a checkbox's or radio's border-box
   bottom. False for any other element, a textarea included. The control's content height has been asked. */
bool layout_text_control_baseline(lxb_dom_element_t *el, CssPx *from_content_top);

/* The operand that baseline reads: a drop-down box's or a text field's content height, asked. False ("not yet")
   when it was deferred; true for an element whose baseline reads none. */
bool layout_text_control_baseline_ask(lxb_dom_element_t *el);

#endif
