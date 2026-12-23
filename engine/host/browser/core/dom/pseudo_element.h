/* css-pseudo-4 §1 "Introduction"'s pseudo-element as a style subject, Blink's PseudoElement: an element-shaped record, so every
 * computed-value entry that takes an element takes it. It is in no tree: its node has no parent, sibling, child or attribute, so
 * no DOM walk, selector match or script reaches it, and a reader that needs its place in the element tree asks
 * pseudo_element_from for its originating element (core/dom/flat_tree.h's parent axis answers it too). Its local name is
 * LXB_TAG__UNDEF, which no element lexbor creates holds. The layout job's cascade record (core/css/css_cascade_pass.h) owns it,
 * creating it at the first ask of its pair and destroying it at release.
 * With `corresponding` set it is SVG 2 §5.5.1 "The use-element shadow tree"'s instance of a referenced element: it takes the
 * attributes of the element it copies and the rules that match it inside that tree, and inherits from `originating`, the use
 * element or the instance it stands in.
 * With `cell_first` set it is CSS 2.1 §17.2.1 "Anonymous table objects"' anonymous table cell: a box no rule names, whose
 * inherited properties are its container's and whose others are initial but `display: table-cell`, and whose content is a run of
 * its container's members (core/layout/box_tree.h).
 * With none of the three and no `id` it is an anonymous box no rule names and that declares nothing, whose every value but an
 * inherited one is the property's initial value computed. */
#ifndef ENGINE_HOST_BROWSER_CORE_DOM_PSEUDO_ELEMENT_H
#define ENGINE_HOST_BROWSER_CORE_DOM_PSEUDO_ELEMENT_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/css/selectors/pseudo_const.h>
#include <lexbor/selectors/selectors.h>
#include <lexbor/html/html.h>

#include "check.h"

typedef struct PseudoElement {
    lxb_html_element_t                   element;       /* first: an lxb_dom_element_t * names the record */
    lxb_dom_element_t                   *originating;   /* borrowed; a source-document element, or an instance's parent */
    lxb_css_selector_pseudo_element_id_t id;            /* __UNDEF for an instance and an anonymous box */
    uint32_t                             scrollbar_state; /* a part of a scroll bar's: which, as its pseudo-classes tell it
                                                             (lxb_selectors_scrollbar_state_t) */
    lxb_dom_element_t                   *corresponding; /* borrowed; the element an instance copies, else NULL */
    lxb_dom_element_t                   *tree_root;     /* borrowed; the element the root of its shadow tree copies */
    lxb_dom_node_t                      *cell_first;    /* borrowed; the node of an anonymous cell's first member, else NULL */
    int                                  cell_kind;     /* that member's kind (core/layout/box_tree.h's BoxTreeMember) */
    lxb_dom_node_t                      *cell_seen;     /* borrowed; the member last found in the cell's run, NULL before one, */
    int                                  cell_seen_kind;   /* and its kind, where the next search back for the run ends */
    /* A restyled subject's, else NULL: borrowed, the element or pseudo-element whose rules, parent and place in the tree it has,
       with no running animation but the declarations `declared` at the animation origin. pseudo_element_from answers what
       `restyled` is; a reader of the tag, the namespace or the tree asks pseudo_element_restyled_of. */
    lxb_dom_element_t                   *restyled;
    uint32_t                             ordinal;       /* which of `restyled`'s such records this is */
    char                               **declared;      /* owned: name, value, name, value ... of `restyled`'s record */
    size_t                               declared_n;    /* the strings in it */
    struct PseudoElement                *next;          /* the record's next pseudo-element of `originating` */
    lxb_char_t                          *text;          /* owned; core/layout/generated_content.h's, once built */
    size_t                               text_len;
    bool                                 text_built;
} PseudoElement;

/* A record for `originating`'s pseudo-element `id`, in `originating`'s document; the caller owns it. */
PseudoElement *pseudo_element_create(lxb_dom_element_t *originating, lxb_css_selector_pseudo_element_id_t id);
/* A record for the instance of `corresponding` under `parent`: a use element (or its instance), whose tree's root it then is,
   or the instance of `corresponding`'s own parent. The caller owns it. */
PseudoElement *pseudo_element_create_instance(lxb_dom_element_t *corresponding, lxb_dom_element_t *parent);
/* A record for the anonymous cell of `container`, a table, row group or row box, whose content opens at the member `first` of
   kind `kind`. The caller owns it. */
PseudoElement *pseudo_element_create_anonymous_cell(lxb_dom_element_t *container, lxb_dom_node_t *first, int kind);
/* A record for the anonymous box under `parent` that declares nothing. The caller owns it. */
PseudoElement *pseudo_element_create_anonymous_box(lxb_dom_element_t *parent);
/* A record for `subject`'s style with no animation, declaring nothing until pseudo_element_redeclare gives it the `n` / 2
   declarations of `declared` (name, value ...), which are copied, for the ones it has. The caller owns it. */
PseudoElement *pseudo_element_create_restyled(lxb_dom_element_t *subject, uint32_t ordinal);
void pseudo_element_redeclare(PseudoElement *pe, const char *const *declared, size_t n);
void pseudo_element_destroy(PseudoElement *pe);

/* The record of a restyled subject `el` is, or NULL. */
static inline PseudoElement *pseudo_element_restyled_from(const lxb_dom_element_t *el)
{
    PseudoElement *pe = el->node.local_name == LXB_TAG__UNDEF ? (PseudoElement *)el : NULL;

    return pe != NULL && pe->restyled != NULL ? pe : NULL;
}

/* The subject whose tag, attributes and place in the tree `el` has: what a restyled subject restyles, else `el`. */
static inline lxb_dom_element_t *pseudo_element_restyled_of(const lxb_dom_element_t *el)
{
    const PseudoElement *pe = pseudo_element_restyled_from(el);

    return pe != NULL ? pe->restyled : (lxb_dom_element_t *)el;
}

/* The pseudo-element, instance or anonymous box `el` stands for, or NULL for an element of a document. */
static inline PseudoElement *pseudo_element_from(const lxb_dom_element_t *el)
{
    PseudoElement *pe;

    el = pseudo_element_restyled_of(el);
    if (el->node.local_name != LXB_TAG__UNDEF) return NULL;
    pe = (PseudoElement *)el;
    DCHECK(pe->originating != NULL &&
               (pe->id == LXB_CSS_SELECTOR_PSEUDO_ELEMENT__UNDEF ||
                (pe->corresponding == NULL && pe->cell_first == NULL && pe->originating->node.local_name != LXB_TAG__UNDEF)),
           "an element with no local name is not a pseudo-element record with a source-document originating "
           "element: something other than pseudo_element_create made an element no tag names");
    return pe;
}

/* The anonymous box `el` is, a cell or one that declares nothing, or NULL. */
static inline PseudoElement *pseudo_element_anonymous(const lxb_dom_element_t *el)
{
    PseudoElement *pe = pseudo_element_from(el);

    return pe != NULL && pe->corresponding == NULL && pe->id == LXB_CSS_SELECTOR_PSEUDO_ELEMENT__UNDEF ? pe : NULL;
}

/* The anonymous cell `el` is, or NULL. */
static inline PseudoElement *pseudo_element_anonymous_cell(const lxb_dom_element_t *el)
{
    PseudoElement *pe = pseudo_element_from(el);

    return pe != NULL && pe->cell_first != NULL ? pe : NULL;
}

#endif
