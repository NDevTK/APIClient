/* See percentage_height.h. */
#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_display.h"
#include "core/css/css_length.h"
#include "core/css/css_style_declaration.h"
#include "core/layout/box_tree.h"
#include "core/layout/containment.h"
#include "core/layout/flex_item.h"
#include "core/layout/percentage_height.h"

static bool ph_is_percentage(lxb_dom_element_t *el)
{
    static const char *const HEIGHT[] = { "height", "min-height", "max-height" };

    for (size_t i = 0; i < sizeof HEIGHT / sizeof HEIGHT[0]; i++) {
        CssLengthKind k = css_computed_length(el, HEIGHT[i]).kind;

        if (k == CSS_LENGTH_PERCENTAGE || k == CSS_LENGTH_CALCULATED) return true;
    }
    return false;
}

static bool ph_sizes_items(CssDisplay d)
{
    return flex_item_display_is_flex_container(d) || (d.kind == CSS_DISPLAY_PAIR && d.inner == CSS_KEYWORD_GRID);
}

/* Whether `el`'s intrinsic size on the axis is that of an empty box (css-contain-2 §3.1, §3.2). */
static bool ph_sized_as_empty(lxb_dom_element_t *el, bool vertical)
{
    return vertical ? containment_size(el) : containment_inline_size(el);
}

bool percentage_height_ask(lxb_dom_element_t *item, bool vertical, bool *out)
{
    LayoutQuestion q = layout_question(LAYOUT_Q_PERCENTAGE_HEIGHT, item, vertical ? 2u : 1u);
    LayoutAnswer a;

    DCHECK(item != NULL && out != NULL, "the percentages below a flex item were asked of no element");
    if (ph_sized_as_empty(item, vertical)) {
        *out = false;
        return true;
    }
    if (!layout_job_ask(q, &a)) return false;
    *out = a.percentage_height;
    return true;
}

bool percentage_height_question_run(LayoutQuestion q, LayoutAnswer *a)
{
    lxb_dom_node_t *root = lxb_dom_interface_node(q.element), *n = root;
    bool sizes_items = ph_sizes_items(css_computed_display(q.element)), descend = true, ready = true, below;
    const bool vertical = q.code == 2u;

    DCHECKF(q.kind == LAYOUT_Q_PERCENTAGE_HEIGHT && (q.code == 1u || q.code == 2u),
            "a percentage height body was handed a question of kind %d with parameter %u", (int)q.kind, q.code);
    a->percentage_height = false;
    if (!box_tree_children_style_ask(q.element)) return false;
    for (;;) {
        lxb_dom_element_t *el;
        CssDisplay d;

        if (!box_tree_next_in_ask(n, root, descend)) return false;
        n = box_tree_next_in(n, root, descend);
        if (n == NULL) return ready;
        descend = false;
        if (n->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
        el = lxb_dom_interface_element(n);
        if (!cssom_style_ask(el)) return false;
        d = css_computed_display(el);
        /* An absolutely positioned box's containing block is definite by itself (CSS 2.1 §10.5). */
        if (css_computed_display_is(el, CSS_KEYWORD_NONE) || css_computed_keyword_is(el, "position", CSS_KEYWORD_ABSOLUTE) ||
            css_computed_keyword_is(el, "position", CSS_KEYWORD_FIXED))
            continue;
        if (ph_is_percentage(el)) {
            a->percentage_height = true;
            return ready;
        }
        descend = css_computed_display_is(el, CSS_KEYWORD_CONTENTS) ||
                  (d.kind == CSS_DISPLAY_PAIR && d.outer == CSS_KEYWORD_INLINE && d.inner == CSS_KEYWORD_FLOW);
        if (descend || !sizes_items) continue;
        if (!percentage_height_ask(el, vertical, &below)) {
            ready = false;
        } else if (below) {
            a->percentage_height = true;
            return ready;
        }
    }
}
