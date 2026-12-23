/* css-contain-2 §3 "Types of Containment". See containment.h. */
#include <stdbool.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_contain.h"
#include "core/css/css_container.h"
#include "core/css/css_display.h"
#include "core/display_lock/display_lock.h"
#include "core/dom/document.h"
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
bool containment_size_applies(lxb_dom_element_t *el)
{
    CssDisplay d = css_computed_display(el);
    TableBoxKind kind = table_box_kind(d);

    if (ct_shared_exclusion(el, d)) return false;
    return !table_box_kind_generates_table_box(kind) && !table_box_kind_is_internal(kind);
}

/* §4 gives content-visibility §3.1's list, and Chrome 159 lays a table cell's skipped contents out as empty too. */
bool containment_lock_applies(lxb_dom_element_t *el)
{
    return containment_size_applies(el) || table_box_kind(css_computed_display(el)) == TABLE_BOX_CELL;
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

/* The containment types on by the element's own style: the computed `contain`, and what CSS Conditional 5 §5.1
   "Creating Query Containers: the container-type property" applies — `size` "applies style containment and
   size containment to the principal box", and `inline-size` "applies style containment and inline-size
   containment". `scroll-state` applies none. css-contain-2 §4 changes the used value of `contain` the same way: a
   content-visibility other than `visible` turns on layout, style and paint containment, and size containment where the
   element skips its contents. */
static unsigned ct_used(lxb_dom_element_t *el)
{
    unsigned bits = css_computed_contain(el), type = css_computed_container_type(el);

    if (type & CSS_CONTAINER_TYPE_SIZE) bits |= CSS_CONTAIN_SIZE | CSS_CONTAIN_STYLE;
    if (type & CSS_CONTAINER_TYPE_INLINE_SIZE) bits |= CSS_CONTAIN_INLINE_SIZE | CSS_CONTAIN_STYLE;
    if (display_lock_contains(el))
        bits |= CSS_CONTAIN_LAYOUT | CSS_CONTAIN_STYLE | CSS_CONTAIN_PAINT | (display_lock_skips(el) ? CSS_CONTAIN_SIZE : 0);
    return bits;
}

bool containment_size(lxb_dom_element_t *el)
{
    DCHECK(el != NULL, "css-contain-2 §3.1's size containment was asked of no element");
    return (ct_used(el) & CSS_CONTAIN_SIZE) && (containment_size_applies(el) || display_lock_skips(el));
}

bool containment_inline_size(lxb_dom_element_t *el)
{
    DCHECK(el != NULL, "css-contain-2 §3.2's inline-size containment was asked of no element");
    return (ct_used(el) & (CSS_CONTAIN_SIZE | CSS_CONTAIN_INLINE_SIZE)) &&
           (containment_size_applies(el) || display_lock_skips(el));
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
    return (ct_used(el) & CSS_CONTAIN_LAYOUT) && containment_layout_paint_applies(el);
}

bool containment_paint(lxb_dom_element_t *el)
{
    DCHECK(el != NULL, "css-contain-2 §3.5's paint containment was asked of no element");
    return (ct_used(el) & CSS_CONTAIN_PAINT) && containment_layout_paint_applies(el);
}

bool containment_intrinsic_size(lxb_dom_element_t *el, bool vertical, CssPx *out)
{
    DCHECK(vertical ? containment_size(el) : containment_inline_size(el),
           "css-sizing-4 §5.1's explicit intrinsic inner size was asked on an axis with no size containment");
    return containment_size_applies(el) && display_lock_intrinsic_size(el, vertical, out);
}

bool containment_style(lxb_dom_element_t *el)
{
    return (ct_used(el) & CSS_CONTAIN_STYLE) != 0;
}

/* Whether any containment type is in effect on `el`. Style containment (§3.4) has no effect only where "the
   element does not generate a principal box". */
static bool ct_any_active(lxb_dom_element_t *el)
{
    unsigned bits = ct_used(el);
    CssDisplay d;

    if (bits == 0) return false;
    if (containment_inline_size(el) || containment_layout(el) || containment_paint(el)) return true;
    d = css_computed_display(el);
    return (bits & CSS_CONTAIN_STYLE) && !css_display_is_box(d, CSS_KEYWORD_NONE) &&
           !css_display_is_box(d, CSS_KEYWORD_CONTENTS);
}

bool containment_disables_body_propagation(const lxb_dom_node_t *doc)
{
    lxb_dom_node_t *root, *body;

    DCHECK(doc != NULL && doc->type == LXB_DOM_NODE_TYPE_DOCUMENT,
           "css-contain-2 §2's body-propagation question was asked of a node that is not a Document");
    root = document_document_element_of(doc);
    body = document_body_of(doc);
    if (root != NULL && root->type == LXB_DOM_NODE_TYPE_ELEMENT && root->ns == LXB_NS_HTML &&
        ct_any_active(lxb_dom_interface_element(root)))
        return true;
    return body != NULL && ct_any_active(lxb_dom_interface_element(body));
}
