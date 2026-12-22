/* css-pseudo-4 §1 "Introduction"'s pseudo-element as a style subject: "Each pseudo-element is associated with an
 * originating element", and its style is the cascade's answer for that pair. Blink's PseudoElement under its own
 * name: an element-shaped record, so every computed-value entry that takes an element takes it unchanged.
 *
 * It is in no tree. Its node has no parent, sibling, child or attribute, so no DOM walk, selector match or
 * script reaches it, and every reader that needs its place in the element tree (inheritance, the box parent, the
 * sheets and query containers it is styled under) asks pseudo_element_from for its originating element;
 * core/dom/flat_tree.h's parent axis answers it too, as Blink's FlatTreeTraversal::Parent does. Its
 * local name is LXB_TAG__UNDEF, which no element lexbor creates holds, so no tag-keyed rule names it and the
 * test below is one field. Owned by the layout job's cascade record (core/css/css_cascade_pass.h), which creates
 * it at the first ask of its pair and destroys it at release, so it lives exactly as long as the answers keyed
 * by it. */
#ifndef ENGINE_HOST_BROWSER_CORE_DOM_PSEUDO_ELEMENT_H
#define ENGINE_HOST_BROWSER_CORE_DOM_PSEUDO_ELEMENT_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/css/selectors/pseudo_const.h>
#include <lexbor/html/html.h>

#include "check.h"

typedef struct PseudoElement {
    lxb_html_element_t                   element;       /* first: an lxb_dom_element_t * names the record */
    lxb_dom_element_t                   *originating;   /* borrowed; a source-document element */
    lxb_css_selector_pseudo_element_id_t id;
    struct PseudoElement                *next;          /* the record's next pseudo-element of `originating` */
    lxb_char_t                          *text;          /* owned; core/layout/generated_content.h's, once built */
    size_t                               text_len;
    bool                                 text_built;
} PseudoElement;

/* A record for `originating`'s pseudo-element `id`, in `originating`'s document; the caller owns it. */
PseudoElement *pseudo_element_create(lxb_dom_element_t *originating, lxb_css_selector_pseudo_element_id_t id);
void pseudo_element_destroy(PseudoElement *pe);

/* The pseudo-element `el` stands for, or NULL for an element of a document. */
static inline PseudoElement *pseudo_element_from(const lxb_dom_element_t *el)
{
    PseudoElement *pe;

    if (el->node.local_name != LXB_TAG__UNDEF) return NULL;
    pe = (PseudoElement *)el;
    DCHECK(pe->originating != NULL && pe->originating->node.local_name != LXB_TAG__UNDEF &&
               pe->id != LXB_CSS_SELECTOR_PSEUDO_ELEMENT__UNDEF,
           "an element with no local name is not a pseudo-element record with a source-document originating "
           "element: something other than pseudo_element_create made an element no tag names");
    return pe;
}

#endif
