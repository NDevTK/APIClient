/* css-pseudo-4 §1's pseudo-element as a style subject (see pseudo_element.h). */
#include <string.h>

#include <lexbor/core/base.h>
#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/dom/pseudo_element.h"

static PseudoElement *pe_alloc(lxb_dom_element_t *originating)
{
    PseudoElement *pe = lexbor_calloc(1, sizeof *pe);

    CHECK(pe != NULL, "pseudo-element: OOM allocating a style subject record");
    pe->element.element.node.type = LXB_DOM_NODE_TYPE_ELEMENT;
    pe->element.element.node.local_name = LXB_TAG__UNDEF;
    pe->element.element.node.ns = LXB_NS__UNDEF;
    pe->element.element.node.owner_document = originating->node.owner_document;
    pe->originating = originating;
    return pe;
}

PseudoElement *pseudo_element_create_instance(lxb_dom_element_t *corresponding, lxb_dom_element_t *parent)
{
    const PseudoElement *above;
    PseudoElement *pe;

    DCHECK(corresponding != NULL && parent != NULL && corresponding->node.local_name != LXB_TAG__UNDEF,
           "an instance was made of something that is not a source-document element, or under nothing");
    pe = pe_alloc(parent);
    pe->corresponding = corresponding;
    above = pseudo_element_from(parent);
    pe->tree_root = above != NULL && lxb_dom_interface_node(above->corresponding) == lxb_dom_interface_node(corresponding)->parent
                        ? above->tree_root : corresponding;
    return pe;
}

PseudoElement *pseudo_element_create(lxb_dom_element_t *originating, lxb_css_selector_pseudo_element_id_t id)
{
    PseudoElement *pe;

    DCHECK(originating != NULL && originating->node.type == LXB_DOM_NODE_TYPE_ELEMENT &&
               originating->node.local_name != LXB_TAG__UNDEF,
           "a pseudo-element was made for something that is not a source-document element; css-pseudo-4 §1 "
           "nests one pseudo-element in another only as a sub-pseudo-element, which is not built");
    DCHECK(id != LXB_CSS_SELECTOR_PSEUDO_ELEMENT__UNDEF && id < LXB_CSS_SELECTOR_PSEUDO_ELEMENT__LAST_ENTRY,
           "a pseudo-element was made with no pseudo-element id");
    pe = pe_alloc(originating);
    pe->id = id;
    return pe;
}

PseudoElement *pseudo_element_create_anonymous_cell(lxb_dom_element_t *container, lxb_dom_node_t *first, int kind)
{
    PseudoElement *pe;

    DCHECK(container != NULL && first != NULL, "an anonymous cell was made in no box or around no content");
    pe = pe_alloc(container);
    pe->cell_first = first;
    pe->cell_kind = kind;
    return pe;
}

PseudoElement *pseudo_element_create_anonymous_box(lxb_dom_element_t *parent)
{
    DCHECK(parent != NULL, "an anonymous box was made under no element");
    return pe_alloc(parent);
}

PseudoElement *pseudo_element_create_restyled(lxb_dom_element_t *subject, uint32_t ordinal)
{
    PseudoElement *pe;

    DCHECK(subject != NULL && pseudo_element_restyled_from(subject) == NULL,
           "a style was computed again for no subject, or for one that is itself restyled");
    pe = pe_alloc(subject);
    pe->restyled = subject;
    pe->ordinal = ordinal;
    return pe;
}

static void pe_undeclare(PseudoElement *pe)
{
    size_t i;

    for (i = 0; i < pe->declared_n; i++) lexbor_free(pe->declared[i]);
    lexbor_free(pe->declared);
}

void pseudo_element_redeclare(PseudoElement *pe, const char *const *declared, size_t n)
{
    size_t i;

    DCHECK(pe->restyled != NULL && n % 2 == 0, "declarations were given to no restyled subject, or half of one");
    pe_undeclare(pe);
    pe->declared = lexbor_calloc(n + 1, sizeof *pe->declared);
    CHECK(pe->declared != NULL, "pseudo-element: OOM holding a restyled subject's declarations");
    for (i = 0; i < n; i++) {
        size_t len = strlen(declared[i]) + 1;

        pe->declared[i] = lexbor_malloc(len);
        CHECK(pe->declared[i] != NULL, "pseudo-element: OOM holding a restyled subject's declarations");
        memcpy(pe->declared[i], declared[i], len);
    }
    pe->declared_n = n;
}

void pseudo_element_destroy(PseudoElement *pe)
{
    if (pe == NULL) return;
    pe_undeclare(pe);
    lexbor_free(pe->text);
    lexbor_free(pe);
}
