/* css-pseudo-4 §4.1 "Generated Content Pseudo-elements: ::before and ::after" as boxes: "When their computed
 * content value is not none, these pseudo-elements generate boxes as if they were immediate children of their
 * originating element", ::before "immediately before the originating element's actual content" and ::after
 * "immediately after" it, and they "are suppressed when their parent, the originating element, is replaced".
 * core/layout/box_tree.h yields each box as its originating element's member; the box's style subject is the
 * pseudo-element record (core/dom/pseudo_element.h), so every walk lays it out and paints it as an element.
 *
 * Its contents are css-content-3 §1 "Inserting and Replacing Content: the content property"'s list, where
 * each item "contributes an inline-level box to the element's contents, in the order specified"; a <string>
 * "Represents an anonymous inline box filled with the specified text" (§2). The box tree yields the list's
 * text as one text sequence styled by the record, as it yields an input button's label. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_GENERATED_CONTENT_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_GENERATED_CONTENT_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/css/selectors/pseudo_const.h>
#include <lexbor/dom/dom.h>

/* Whether a rule names `el`'s ::before or ::after and `el` is an element that has one: no pseudo-element itself, and none
   whose contents a replaced element or a control stands for. */
bool generated_content_styled(lxb_dom_element_t *el, lxb_css_selector_pseudo_element_id_t id);

/* `el`'s ::before (`id` LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE) or ::after (_AFTER) record when it generates a
   box, borrowed from the held cascade record; NULL when it does not. `el` is a source-document element or a
   pseudo-element record, which has none. */
lxb_dom_element_t *generated_content_box(lxb_dom_element_t *el, lxb_css_selector_pseudo_element_id_t id);

/* The styles the entry above reads, asked under the caller's resting drive: false ("not yet") at the first that
   parked. `el`'s own style is asked first. */
bool generated_content_box_ask(lxb_dom_element_t *el, lxb_css_selector_pseudo_element_id_t id);

/* The text sequence of `box`, a record `generated_content_box` answered: the concatenated text of its computed
   `content` list, `*len` bytes of UTF-8 borrowed from the record for the life of the current layout job. A list
   that reads a counter or a quote is built where core/layout/counters_attachment_context.h's walk reaches `box`. */
const lxb_char_t *generated_content_text(lxb_dom_element_t *box, size_t *len);

/* What the entry above reads, asked under the caller's resting drive: the counters walk up to `box` where its
   `content` reads a counter or a quote. False ("not yet") at the first style that parked. */
bool generated_content_text_ask(lxb_dom_element_t *box);

/* Builds `box`'s text into its record, which must not hold one; a counter or quote item reads the counters walk,
   which must be building `box` (the walk calls this). */
void generated_content_build_text(lxb_dom_element_t *box);

/* Moves the counters walk's quote depth over the quote items of `marker`'s computed `content`, a ::marker the walk
   is passing, whose text this file does not build (core/layout/list_marker.h). */
void generated_content_walk_quotes(lxb_dom_element_t *marker);

#endif
