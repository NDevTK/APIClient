/* CSS TRANSFORMS 1's element-level facts. See css_transform.h for which edition's section numbers these are,
   and for why a consumer asks both. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include <lexbor/core/base.h>
#include <lexbor/dom/dom.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_style_declaration.h"
#include "core/css/css_transform.h"
#include "core/layout/containment.h"
#include "core/layout/replaced_element.h"
#include "core/svg/svg_geometry.h"

/* §2 Terminology's FIRST category's own exclusions, which are computed `display` values — "table-column boxes,
   and table-column-group boxes". They are css-display §2.4's `<display-internal>` keywords, and they are the
   TWO of the eight that a transform does not apply to: a row, a row group, a cell and a caption are all
   transformable, which is why this is the module's own two-name list and not the internal-table set. */
static bool css_tr_is_column_box(CssDisplay display)
{
    return css_display_spells(display, CSS_KEYWORD_TABLE_COLUMN) ||
           css_display_spells(display, CSS_KEYWORD_TABLE_COLUMN_GROUP);
}

/* An element's local name is `name`, compared as the parser and `createElementNS` intern it. */
static bool css_tr_local_name_is(lxb_dom_element_t *el, const char *name)
{
    size_t len = 0, k = strlen(name);
    const lxb_char_t *tag = lxb_dom_element_local_name(el, &len);

    DCHECK(tag != NULL, "an element in the tree has no local name; every element a parser or createElement "
                        "produces is interned with one");
    return len == k && memcmp(tag, name, k) == 0;
}

static bool css_tr_local_name_in(lxb_dom_element_t *el, const char *const *set, size_t n)
{
    size_t i;

    for (i = 0; i < n; i++)
        if (css_tr_local_name_is(el, set[i])) return true;
    return false;
}

/* SVG 2 §14.2 "Gradients" and §14.3 "Patterns" list the paint server elements — "paint server elements —
   ‘linearGradient’, ‘radialGradient’, ‘pattern’" in each content model — and css-transforms-1 §2 adds
   `clipPath`; the rest are SVG 2 §3.2.1's renderable elements, the one predicate the SVG painter enters by
   (core/svg/svg_geometry.h). */
static bool css_tr_svg_category_member(lxb_dom_element_t *el)
{
    static const char *const MEMBERS[] = { "linearGradient", "radialGradient", "pattern", "clipPath" };

    return css_tr_local_name_in(el, MEMBERS, COUNTOF(MEMBERS)) || svg_geometry_renderable(el);
}

/* "with the exception of any descendant element of text content elements": SVG 2 §11.1.1 "Definitions"' "The
   SVG text content elements are: ‘text’, ‘textPath’ and ‘tspan’." */
static bool css_tr_in_svg_text(lxb_dom_element_t *el)
{
    static const char *const TEXT_CONTENT[] = { "text", "textPath", "tspan" };
    lxb_dom_node_t *p;

    /* The DOM parent equals the flat-tree one here: an SVG element is neither a slot nor a shadow host (DOM's
       attachShadow takes only the valid shadow host names, all HTML). */
    for (p = lxb_dom_interface_node(el)->parent;
         p != NULL && p->type == LXB_DOM_NODE_TYPE_ELEMENT && p->ns == LXB_NS_SVG; p = p->parent)
        if (css_tr_local_name_in(lxb_dom_interface_element(p), TEXT_CONTENT, COUNTOF(TEXT_CONTENT))) return true;
    return false;
}

/* The first category over the CSS box model. */
static bool css_tr_css_box_category(lxb_dom_element_t *el)
{
    CssDisplay d = css_computed_display(el);

    /* "all elements whose layout is GOVERNED BY THE CSS BOX MODEL": css-display-3 §2.5 "Box Generation: the
       none and contents keywords" gives `contents` no box of its own and `none` no box at all, so neither is
       in the category before any exclusion is reached. */
    if (d.kind == CSS_DISPLAY_BOX) return false;
    /* "except for … table-column boxes, and table-column-group boxes" */
    if (css_tr_is_column_box(d)) return false;
    /* "except for NON-REPLACED INLINE BOXES": the computed `display` of `inline` (not `inline-block`, an
       atomic inline-level box), with HTML §15.4 "Replaced elements"' question answered from the element's
       state by core/layout/replaced_element.h. */
    if (css_display_spells(d, CSS_KEYWORD_INLINE)) return replaced_element_of(el).replaced;
    return true;
}

CssTransformableCategory css_transform_category(lxb_dom_element_t *el)
{
    lxb_dom_element_t *parent;

    DCHECK(el != NULL, "css-transforms-1 §2 Terminology's transformable-element question was asked with no "
                       "element");
    parent = css_parent_element(el);
    if (lxb_dom_interface_node(el)->ns == LXB_NS_SVG && parent != NULL &&
        lxb_dom_interface_node(parent)->ns == LXB_NS_SVG)
        return css_tr_svg_category_member(el) && !css_tr_in_svg_text(el) ? CSS_TRANSFORMABLE_SVG
                                                                          : CSS_TRANSFORMABLE_NONE;
    return css_tr_css_box_category(el) ? CSS_TRANSFORMABLE_CSS_BOX : CSS_TRANSFORMABLE_NONE;
}

bool css_transform_is_transformable(lxb_dom_element_t *el)
{
    return css_transform_category(el) != CSS_TRANSFORMABLE_NONE;
}

bool css_transform_is_css_box_transformable(lxb_dom_element_t *el)
{
    return css_transform_category(el) == CSS_TRANSFORMABLE_CSS_BOX;
}

bool css_transform_operations(lxb_dom_element_t *el, CssTransformOperations *out)
{
    static const CssPropertyId INDIVIDUAL[] = { CSS_PROPERTY_TRANSLATE, CSS_PROPERTY_ROTATE, CSS_PROPERTY_SCALE };
    const CssTransformFunction *fn;
    size_t i;

    DCHECK(el != NULL && out != NULL, "css-transforms-2 §6's functions were asked of no element or into nowhere");
    out->own_n = 0;
    for (i = 0; i < COUNTOF(INDIVIDUAL); i++)
        if ((fn = css_computed_individual_transform(el, INDIVIDUAL[i])) != NULL) out->own[out->own_n++] = fn;
    out->list = css_computed_transform_list(el);
    return out->own_n > 0 || out->list != NULL;
}

bool css_transform_is_transformed(lxb_dom_element_t *el)
{
    CssTransformOperations ops;

    return css_transform_operations(el, &ops);
}

/* css-will-change-1 §2 "Hinting at Future Behavior: the will-change property": "If any non-initial value of a
   property would create a stacking context on the element, specifying that property in will-change must create
   a stacking context on the element", and the same for both containing blocks. Each of these properties has
   such a value on a transformable element of the first category. */
static bool css_tr_will_change(lxb_dom_element_t *el)
{
    static const char *const NAMES[] = { "transform", "translate", "rotate", "scale", "perspective",
                                         "transform-style" };
    size_t i;

    if (css_computed_will_change_is_auto(el)) return false;
    for (i = 0; i < COUNTOF(NAMES); i++)
        if (css_computed_will_change_names(el, NAMES[i])) return true;
    return false;
}

bool css_transform_creates_context(lxb_dom_element_t *el)
{
    /* The values first, which are `none` on almost every element; what the element is takes its `display` and more. */
    return (css_transform_is_transformed(el) || !css_computed_perspective(el).none ||
            css_computed_transform_style_is_preserve_3d(el) || css_tr_will_change(el)) &&
           css_transform_is_css_box_transformable(el);
}

/* "clip: any value other than auto". */
static bool css_tr_clips(lxb_dom_element_t *el)
{
    char *v = css_computed_value(el, "clip");
    bool clips;

    DCHECK(v != NULL, "css-masking-1 Appendix A's computed `clip` came back as no value; its row derives one");
    clips = strcmp(v, "auto") != 0;
    free(v);
    return clips;
}

/* §7.1 "Grouping property values": "overflow: any value other than visible or clip", "opacity: any value less
   than 1", "filter: any value other than none", "clip-path: any value other than none", "isolation: used value
   of isolate", "mix-blend-mode: any value other than normal", "contain: paint and any other property/value
   combination that causes paint containment", clip, "mask-image: any value other than none" and, "will-change: any value
   that specifies any of the above". Its `mask-border-source` is a property no declaration block holds yet, none everywhere. */
static bool css_tr_groups(lxb_dom_element_t *el)
{
    static const char *const WILL_CHANGE[] = { "overflow", "overflow-x", "overflow-y", "opacity", "filter", "clip-path", "isolation",
                                               "mask", "mask-image", "mix-blend-mode", "contain", "clip" };
    static const char *const AXES[] = { "overflow-x", "overflow-y" };
    size_t i;

    for (i = 0; i < COUNTOF(AXES); i++)
        if (!css_computed_keyword_is(el, AXES[i], CSS_KEYWORD_VISIBLE) &&
            !css_computed_keyword_is(el, AXES[i], CSS_KEYWORD_CLIP))
            return true;
    if (containment_paint(el)) return true;
    if (css_computed_opacity(el) < 1.0 || !css_computed_filter_is_none(el, "filter") ||
        css_computed_keyword_is(el, "isolation", CSS_KEYWORD_ISOLATE) ||
        !css_computed_keyword_is(el, "mix-blend-mode", CSS_KEYWORD_NORMAL) || !css_computed_clip_path_is_none(el) ||
        css_tr_clips(el) || css_computed_has_mask(el))
        return true;
    if (css_computed_will_change_is_auto(el)) return false;
    for (i = 0; i < COUNTOF(WILL_CHANGE); i++)
        if (css_computed_will_change_names(el, WILL_CHANGE[i])) return true;
    return false;
}

bool css_transform_hides_backface(lxb_dom_element_t *el)
{
    return css_computed_keyword_is(el, "backface-visibility", CSS_KEYWORD_HIDDEN) && css_transform_is_css_box_transformable(el);
}

bool css_transform_in_3d_context(lxb_dom_element_t *el)
{
    lxb_dom_element_t *parent = css_parent_element(el);

    return parent != NULL && css_transform_style_used_preserve_3d(parent) && css_transform_is_css_box_transformable(el);
}

bool css_transform_style_used_preserve_3d(lxb_dom_element_t *el)
{
    DCHECK(el != NULL, "css-transforms-2 §7's used transform-style was asked of no element");
    return css_computed_transform_style_is_preserve_3d(el) && css_transform_is_transformable(el) &&
           !css_tr_groups(el);
}
