/* See css_table_hints.h. The values are HTML §15.3.8's except where Chrome 159.0.8154.112 computes another, measured on
   fixture/tablehints.h's page:
   - `cellspacing` is a dimension with no percentage, and not an integer.
   - `cellpadding` that is no number is 0, and an empty one none.
   - `border` is a table's own style only: `frame` gives each side it shows a solid 1px and hides the others whatever
     `border` says, and `rules` hides them where the table has neither.
   - `bordercolor` makes the table's and its cells' borders solid, and the cells take the table's colour.
   - `rules=rows` draws on the cells and not on the rows, and no rule makes a border black.
   - `align` on a cell, a row or a group is one of the -webkit- values, which place blocks as well as text, but
     `absmiddle`. */
#include <string.h>

#include "check.h"
#include "core/css/css_hint_value.h"
#include "core/css/css_table_hints.h"
#include "core/html/enumerated_attribute.h"
#include "core/html/integer_microsyntax.h"

typedef enum { RULES_UNSET, RULES_NONE, RULES_GROUPS, RULES_ROWS, RULES_COLS, RULES_ALL } TableRules;

static bool is_tag(const lxb_dom_node_t *n, lxb_tag_id_t tag)
{
    return n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT && n->ns == LXB_NS_HTML && n->local_name == tag;
}

static const lxb_dom_element_t *table_above(const lxb_dom_element_t *el)
{
    const lxb_dom_node_t *n = lxb_dom_interface_node(el)->parent;

    while (n != NULL && !is_tag(n, LXB_TAG_TABLE)) n = n->parent;
    return n != NULL ? lxb_dom_interface_element((lxb_dom_node_t *)n) : NULL;
}

static TableRules table_rules(const lxb_dom_element_t *table)
{
    static const struct { const char *keyword; TableRules rules; } RULES[] = {
        { "none", RULES_NONE }, { "groups", RULES_GROUPS }, { "rows", RULES_ROWS }, { "cols", RULES_COLS },
        { "all", RULES_ALL },
    };
    size_t n, i;
    const char *v = css_hint_attribute(table, "rules", &n);

    for (i = 0; v != NULL && i < sizeof RULES / sizeof RULES[0]; i++)
        if (enumerated_attribute_keyword_match(RULES[i].keyword, v, n)) return RULES[i].rules;
    return RULES_UNSET;
}

/* The `border` attribute's width, 1 for one that is no number, or -1 where the table has none. */
static long long table_border(const lxb_dom_element_t *table)
{
    size_t n;
    const char *v = css_hint_attribute(table, "border", &n);
    HtmlInteger w = { 0 };

    if (v == NULL) return -1;
    return html_parse_non_negative_integer(v, n, &w) && !w.overflow ? w.value : 1;
}

static bool table_has_border_color(const lxb_dom_element_t *table)
{
    size_t n;

    return css_hint_attribute(table, "bordercolor", &n) != NULL && n > 0;
}

/* The sides of a border drawn, as the letters t, r, b and l; the others take `other`. */
static void border_sides(const char *drawn, const char *style, const char *other, CssHintSink sink, void *ud)
{
    static const char SIDES[] = "trbl";

    for (int i = 0; i < 4; i++) sink(ud, CSS_HINT_BORDER_STYLES[i], strchr(drawn, SIDES[i]) != NULL ? style : other);
}

static void table_hints(const lxb_dom_element_t *el, CssHintSink sink, void *ud)
{
    static const char *const SPACING[] = { "border-spacing", NULL };
    static const char *const FLOAT[] = { "left", "right", NULL };
    static const struct { const char *keyword, *sides; } FRAME[] = {
        { "void", "" }, { "above", "t" }, { "below", "b" }, { "hsides", "tb" }, { "lhs", "l" }, { "rhs", "r" },
        { "vsides", "rl" }, { "box", "trbl" }, { "border", "trbl" },
    };
    const long long border = table_border(el);
    const TableRules rules = table_rules(el);
    size_t n, i;
    const char *v = css_hint_attribute(el, "align", &n);

    for (i = 0; v != NULL && FLOAT[i] != NULL; i++)
        if (enumerated_attribute_keyword_match(FLOAT[i], v, n)) sink(ud, "float", FLOAT[i]);
    if (v != NULL && enumerated_attribute_keyword_match("center", v, n)) {
        sink(ud, "margin-inline-start", "auto");
        sink(ud, "margin-inline-end", "auto");
    }
    css_hint_dimension(el, "cellspacing", CSS_HINT_LENGTH_ONLY, SPACING, sink, ud);
    css_hint_color(el, "bordercolor", CSS_HINT_BORDER_COLORS, sink, ud);
    if (border >= 0) css_hint_pixels(border, CSS_HINT_BORDER_WIDTHS, sink, ud);
    if (rules != RULES_UNSET) sink(ud, "border-collapse", "collapse");
    if (border > 0) css_hint_border_style(table_has_border_color(el) ? "solid" : "outset", sink, ud);
    else if (rules != RULES_UNSET) css_hint_border_style("hidden", sink, ud);
    v = css_hint_attribute(el, "frame", &n);
    for (i = 0; v != NULL && i < sizeof FRAME / sizeof FRAME[0]; i++) {
        if (!enumerated_attribute_keyword_match(FRAME[i].keyword, v, n)) continue;
        css_hint_pixels(1, CSS_HINT_BORDER_WIDTHS, sink, ud);
        border_sides(FRAME[i].sides, "solid", "hidden", sink, ud);
    }
}

/* What the table around a cell gives it. */
static void cell_hints(const lxb_dom_element_t *el, CssHintSink sink, void *ud)
{
    static const char *const PADDINGS[] = { "padding-top", "padding-right", "padding-bottom", "padding-left", NULL };
    const lxb_dom_element_t *table = table_above(el);
    size_t n;
    const char *v;

    if (table == NULL) return;
    v = css_hint_attribute(table, "cellpadding", &n);
    if (v != NULL && n > 0) {
        HtmlInteger padding = { 0 };
        const bool number = html_parse_non_negative_integer(v, n, &padding) && !padding.overflow;

        css_hint_pixels(number ? padding.value : 0, PADDINGS, sink, ud);
    }
    if (table_border(table) > 0) {
        css_hint_pixels(1, CSS_HINT_BORDER_WIDTHS, sink, ud);
        css_hint_border_style(table_has_border_color(table) ? "solid" : "inset", sink, ud);
    }
    if (table_has_border_color(table))
        for (int i = 0; i < 4; i++) sink(ud, CSS_HINT_BORDER_COLORS[i], "inherit");
    switch (table_rules(table)) {
    case RULES_UNSET: return;
    case RULES_NONE:
    case RULES_GROUPS: css_hint_border_style("none", sink, ud); return;
    case RULES_ROWS:   border_sides("tb", "solid", "none", sink, ud); break;
    case RULES_COLS:   border_sides("rl", "solid", "none", sink, ud); break;
    case RULES_ALL:    css_hint_border_style("solid", sink, ud); break;
    }
    css_hint_pixels(1, CSS_HINT_BORDER_WIDTHS, sink, ud);
}

/* What `rules=groups` gives a row group, or a column group with `columns`. */
static void group_hints(const lxb_dom_element_t *el, bool columns, CssHintSink sink, void *ud)
{
    const lxb_dom_element_t *table = table_above(el);

    if (table == NULL || table_rules(table) != RULES_GROUPS) return;
    border_sides(columns ? "rl" : "tb", "solid", "none", sink, ud);
    css_hint_pixels(1, CSS_HINT_BORDER_WIDTHS, sink, ud);
}

void css_table_hints_collect(const lxb_dom_element_t *el, CssHintSink sink, void *ud)
{
    static const CssHintKeyword ALIGN[] = {
        { "center", "-webkit-center" }, { "middle", "-webkit-center" }, { "absmiddle", "center" },
        { "left", "-webkit-left" }, { "right", "-webkit-right" }, { "justify", "justify" }, { NULL, NULL }
    };
    static const CssHintKeyword VALIGN[] = {
        { "top", "top" }, { "middle", "middle" }, { "bottom", "bottom" }, { "baseline", "baseline" }, { NULL, NULL }
    };
    static const CssHintKeyword CAPTION[] = { { "bottom", "bottom" }, { NULL, NULL } };
    static const char *const WIDTH[] = { "width", NULL }, *const HEIGHT[] = { "height", NULL };
    static const char *const BACKGROUND[] = { "background-color", NULL };
    const lxb_tag_id_t tag = lxb_dom_interface_node(el)->local_name;
    size_t n;

    switch (tag) {
    case LXB_TAG_TABLE:
        table_hints(el, sink, ud);
        css_hint_dimension(el, "width", CSS_HINT_DIMENSION_NONZERO, WIDTH, sink, ud);
        css_hint_dimension(el, "height", CSS_HINT_DIMENSION, HEIGHT, sink, ud);
        css_hint_color(el, "bgcolor", BACKGROUND, sink, ud);
        css_hint_background(el, sink, ud);
        return;
    case LXB_TAG_CAPTION:
        (void)css_hint_keyword(el, "align", "caption-side", CAPTION, sink, ud);
        return;
    case LXB_TAG_TD:
    case LXB_TAG_TH:
        cell_hints(el, sink, ud);
        if (css_hint_attribute(el, "nowrap", &n) != NULL) {
            css_hint_declare("white-space-collapse", "collapse", sink, ud);
            css_hint_declare("text-wrap-mode", "nowrap", sink, ud);
        }
        css_hint_dimension(el, "width", CSS_HINT_DIMENSION_NONZERO, WIDTH, sink, ud);
        css_hint_dimension(el, "height", CSS_HINT_DIMENSION_NONZERO, HEIGHT, sink, ud);
        break;
    case LXB_TAG_COLGROUP:
    case LXB_TAG_COL:
        if (tag == LXB_TAG_COLGROUP) group_hints(el, true, sink, ud);
        css_hint_dimension(el, "width", CSS_HINT_DIMENSION, WIDTH, sink, ud);
        break;
    case LXB_TAG_THEAD:
    case LXB_TAG_TBODY:
    case LXB_TAG_TFOOT:
        group_hints(el, false, sink, ud);
        /* fall through */
    case LXB_TAG_TR:
        css_hint_dimension(el, "height", CSS_HINT_DIMENSION, HEIGHT, sink, ud);
        break;
    default:
        return;
    }
    (void)css_hint_keyword(el, "align", "text-align", ALIGN, sink, ud);
    (void)css_hint_keyword(el, "valign", "vertical-align", VALIGN, sink, ud);
    css_hint_color(el, "bgcolor", BACKGROUND, sink, ud);
    css_hint_background(el, sink, ud);
}
