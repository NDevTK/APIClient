/* css-pseudo-4 §1's pseudo-element as a style subject (see pseudo_element.h). */
#include <lexbor/core/base.h>
#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/dom/pseudo_element.h"

PseudoElement *pseudo_element_create(lxb_dom_element_t *originating, lxb_css_selector_pseudo_element_id_t id)
{
    PseudoElement *pe;

    DCHECK(originating != NULL && originating->node.type == LXB_DOM_NODE_TYPE_ELEMENT &&
               originating->node.local_name != LXB_TAG__UNDEF,
           "a pseudo-element was made for something that is not a source-document element; css-pseudo-4 §1 "
           "nests one pseudo-element in another only as a sub-pseudo-element, which is not built");
    DCHECK(id != LXB_CSS_SELECTOR_PSEUDO_ELEMENT__UNDEF && id < LXB_CSS_SELECTOR_PSEUDO_ELEMENT__LAST_ENTRY,
           "a pseudo-element was made with no pseudo-element id");
    pe = lexbor_calloc(1, sizeof *pe);
    CHECK(pe != NULL, "pseudo-element: OOM allocating a style subject record");
    pe->element.element.node.type = LXB_DOM_NODE_TYPE_ELEMENT;
    pe->element.element.node.local_name = LXB_TAG__UNDEF;
    pe->element.element.node.ns = LXB_NS__UNDEF;
    pe->element.element.node.owner_document = originating->node.owner_document;
    pe->originating = originating;
    pe->id = id;
    return pe;
}

void pseudo_element_destroy(PseudoElement *pe)
{
    if (pe == NULL) return;
    lexbor_free(pe->text);
    lexbor_free(pe);
}
