/* A `select` element's boxes (HTML §15.5.16 The select element), as Blink lays them out.
 *
 * A list box's items are its options, optgroup labels and rules (`hr`), block-level boxes of its own content; its
 * block size is the tallest item times HTML §4.10.7's display size (LayoutBox's ListBoxItemBlockSize times
 * HTMLSelectElement::ListBoxSize), and its inline size is its content's. A drop-down box's options are the closed
 * picker's, so none of its content generates a box and core/layout/layout_text_control.h sizes it by its labels.
 *
 * An `option` with a non-empty `label` attribute shows that text and none of its children
 * (option::-internal-option-label-container), which core/layout/box_tree.h yields as the option's text sequence.
 * An `optgroup`'s label box is the ::before record core/layout/generated_content.h fills with the `label` attribute.
 * Named residual. Not covered: an option with element children shows its descendants' text in its own style, and here
 * those children are laid out as themselves. Next diff builds the collapsed option text as its text sequence, held by
 * the layout job. Absence shows as bold text in a list box whose option holds a `<b>`. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_LIST_BOX_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_LIST_BOX_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_length.h"

/* Whether `el` is a `select` that is a list box, or one that is a drop-down box. */
bool list_box_is(lxb_dom_element_t *el);
bool list_box_is_drop_down(lxb_dom_element_t *el);

/* A list box's default content block size at `*out`. False ("not yet") where an item's size is unanswered under the
   caller's resting drive. */
bool list_box_content_block_size_ask(lxb_dom_element_t *select, CssPx *out);

/* Whether `el` is an HTML `option` that shows its `label` attribute, and those `*len` bytes, borrowed for the current
   layout job, which sees no DOM write. */
bool list_box_option_shows_label(lxb_dom_element_t *el);
const lxb_char_t *list_box_option_label(lxb_dom_element_t *el, size_t *len);

#endif
