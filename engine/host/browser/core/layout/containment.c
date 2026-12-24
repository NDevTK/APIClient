/* css-contain-2 §3 "Types of Containment". See containment.h. */
#include <stdbool.h>

#include <lexbor/core/str.h>
#include <lexbor/dom/dom.h>
#include <lexbor/html/tree.h>
#include <lexbor/ns/const.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_contain.h"
#include "core/css/css_container.h"
#include "core/css/css_display.h"
#include "core/dom/document.h"
#include "core/dom/element_view.h"
#include "core/layout/containment.h"
#include "core/layout/replaced_element.h"
#include "core/layout/table_box.h"

/* The two clauses every type's list shares: "the element does not generate a principal box (as is the case
   with display: contents or display: none)" and "its principal box is an internal ruby box or a non-atomic
   inline-level box". A `<display-internal>` value that is not a table box is a ruby-internal one. An inline
   box is non-atomic when its inner display is flow or ruby and it is not replaced (CSS 2.2 §10.3.2 sizes a
   replaced inline as an atomic box). */
static bool ct_shared_exclusion(lxb_dom_element_t *el, CssDisplay d)
{
    if (css_display_is_box(d, CSS_KEYWORD_NONE) || css_display_is_box(d, CSS_KEYWORD_CONTENTS)) return true;
    if (d.kind == CSS_DISPLAY_INTERNAL && table_box_kind(d) == TABLE_BOX_NOT_A_TABLE_BOX) return true;
    if (d.kind == CSS_DISPLAY_PAIR && d.outer == CSS_KEYWORD_INLINE &&
        (d.inner == CSS_KEYWORD_FLOW || d.inner == CSS_KEYWORD_RUBY))
        return !replaced_element_is(el);
    return false;
}

/* §3.1's list: the shared clauses, "its inner display type is table" and "its principal box is an internal
   table box". §3.2 applies "size containment to the inline-axis sizing", so it is decided by the same list. */
static bool ct_size_applies(lxb_dom_element_t *el)
{
    CssDisplay d = css_computed_display(el);
    TableBoxKind kind = table_box_kind(d);

    if (ct_shared_exclusion(el, d)) return false;
    return !table_box_kind_generates_table_box(kind) && !table_box_kind_is_internal(kind);
}

/* §3.3's and §3.5's list, which is one list: the shared clauses and "its principal box is an internal table
   box other than table-cell". */
bool containment_layout_paint_applies(lxb_dom_element_t *el)
{
    CssDisplay d = css_computed_display(el);
    TableBoxKind kind = table_box_kind(d);

    if (ct_shared_exclusion(el, d)) return false;
    return !table_box_kind_is_internal(kind) || kind == TABLE_BOX_CELL;
}

/* HTML §15.3.1 "Hidden elements": `[hidden=until-found i]:not(embed) { content-visibility: hidden; }`.
   Named residual. Not covered: `content-visibility` as a property, so an author's declaration is dropped and does not take this
   rule's place, and skipped contents that a sized box leaves in view are painted and hit. Next diff builds: the property, and the
   walks of paint and of the hit test past what an element skips. Absence shows as: the text of a `hidden=until-found` box with a
   height of its own on the page. */
static bool ct_until_found(lxb_dom_element_t *el)
{
    static const char NAME[] = "until-found";
    size_t n = 0;
    const lxb_char_t *v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"hidden", 6, &n);

    return v != NULL && n == sizeof NAME - 1 && lxb_dom_interface_node(el)->ns == LXB_NS_HTML &&
           !lxb_html_tree_node_is(lxb_dom_interface_node(el), LXB_TAG_EMBED) &&
           lexbor_str_data_ncasecmp(v, (const lxb_char_t *)NAME, n);
}

/* The computed `contain`, and css-contain-2 §4 "Suppressing An Element's Contents Entirely: the content-visibility property":
   "When an element skips its contents, the user agent must change the used value of the contain property so as to turn on layout
   containment, style containment, paint containment, and size containment." */
static unsigned ct_contain(lxb_dom_element_t *el)
{
    return css_computed_contain(el) |
           (ct_until_found(el) ? CSS_CONTAIN_SIZE | CSS_CONTAIN_LAYOUT | CSS_CONTAIN_STYLE | CSS_CONTAIN_PAINT : 0u);
}

/* The containment types in effect by declaration: the computed `contain`, and what CSS Conditional 5 §5.1
   "Creating Query Containers: the container-type property" applies — `size` "applies style containment and
   size containment to the principal box", and `inline-size` "applies style containment and inline-size
   containment". `scroll-state` applies none. */
static unsigned ct_declared(lxb_dom_element_t *el)
{
    unsigned bits = ct_contain(el), type = css_computed_container_type(el);

    if (type & CSS_CONTAINER_TYPE_SIZE) bits |= CSS_CONTAIN_SIZE | CSS_CONTAIN_STYLE;
    if (type & CSS_CONTAINER_TYPE_INLINE_SIZE) bits |= CSS_CONTAIN_INLINE_SIZE | CSS_CONTAIN_STYLE;
    return bits;
}

bool containment_size(lxb_dom_element_t *el)
{
    DCHECK(el != NULL, "css-contain-2 §3.1's size containment was asked of no element");
    return (ct_declared(el) & CSS_CONTAIN_SIZE) && ct_size_applies(el);
}

bool containment_inline_size(lxb_dom_element_t *el)
{
    DCHECK(el != NULL, "css-contain-2 §3.2's inline-size containment was asked of no element");
    return (ct_declared(el) & (CSS_CONTAIN_SIZE | CSS_CONTAIN_INLINE_SIZE)) && ct_size_applies(el);
}

bool containment_query_container_formatting_context(lxb_dom_element_t *el)
{
    DCHECK(el != NULL, "CSS Conditional 5 §5.1's independent formatting context was asked of no element");
    return (css_computed_container_type(el) & (CSS_CONTAINER_TYPE_SIZE | CSS_CONTAINER_TYPE_INLINE_SIZE)) &&
           !ct_shared_exclusion(el, css_computed_display(el));
}

bool containment_layout(lxb_dom_element_t *el)
{
    DCHECK(el != NULL, "css-contain-2 §3.3's layout containment was asked of no element");
    return (ct_contain(el) & CSS_CONTAIN_LAYOUT) && containment_layout_paint_applies(el);
}

bool containment_paint(lxb_dom_element_t *el)
{
    DCHECK(el != NULL, "css-contain-2 §3.5's paint containment was asked of no element");
    return (ct_contain(el) & CSS_CONTAIN_PAINT) && containment_layout_paint_applies(el);
}

/* Whether any containment type is in effect on `el`. Style containment (§3.4) has no effect only where "the
   element does not generate a principal box". */
static bool ct_any_active(lxb_dom_element_t *el)
{
    unsigned bits = ct_declared(el);
    CssDisplay d;

    if (bits == 0) return false;
    if (containment_inline_size(el) || containment_layout(el) || containment_paint(el)) return true;
    d = css_computed_display(el);
    return (bits & CSS_CONTAIN_STYLE) && !css_display_is_box(d, CSS_KEYWORD_NONE) &&
           !css_display_is_box(d, CSS_KEYWORD_CONTENTS);
}

bool containment_root_disables_body_propagation(const lxb_dom_node_t *doc)
{
    lxb_dom_node_t *root;

    DCHECK(doc != NULL && doc->type == LXB_DOM_NODE_TYPE_DOCUMENT,
           "css-contain-2 §2's body-propagation question was asked of a node that is not a Document");
    root = document_document_element_of(doc);
    return root != NULL && root->type == LXB_DOM_NODE_TYPE_ELEMENT && root->ns == LXB_NS_HTML &&
           ct_any_active(lxb_dom_interface_element(root));
}

bool containment_disables_body_propagation(const lxb_dom_node_t *doc)
{
    lxb_dom_node_t *body = document_body_of(doc);

    return containment_root_disables_body_propagation(doc) || (body != NULL && ct_any_active(lxb_dom_interface_element(body)));
}

lxb_dom_node_t *containment_propagating_body(const lxb_dom_node_t *doc)
{
    lxb_dom_node_t *body = document_body_of(doc);

    if (body == NULL || containment_root_disables_body_propagation(doc)) return NULL;
    return element_view_has_box(body) && !ct_any_active(lxb_dom_interface_element(body)) ? body : NULL;
}
