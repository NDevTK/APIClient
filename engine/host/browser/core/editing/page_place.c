/* See page_place.h. The measured cases are Chrome 159.0.8154.112's. */
#include <math.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/dom/element_scroll_position.h"
#include "core/dom/element_view.h"
#include "core/dom/flat_tree.h"
#include "core/dom/node.h"
#include "core/editing/page_place.h"
#include "core/editing/text_boundary.h"
#include "core/html/html_form.h"
#include "core/dom/pseudo_element.h"
#include "core/layout/block_flow.h"
#include "core/layout/box_tree.h"
#include "core/layout/flow_position.h"
#include "core/layout/line_box.h"
#include "core/layout/replaced_element.h"
#include "core/layout/used_value.h"

static PagePlace place_beside(const lxb_dom_node_t *n, bool after)
{
    return (PagePlace){ n->parent, node_index(n) + (after ? 1 : 0) };
}

/* The place before character `c`, or after it. */
static PagePlace place_at(const LineBoxCharacter *c, bool after)
{
    if (c->node->type != LXB_DOM_NODE_TYPE_TEXT) return place_beside(c->node, after);
    return (PagePlace){ (lxb_dom_node_t *)c->node, c->offset + (after ? c->length : 0) };
}

int page_place_compare(PagePlace a, PagePlace b)
{
    const lxb_dom_node_t *x, *y, *p, *q;

    if (a.node == b.node) return a.offset < b.offset ? -1 : a.offset > b.offset;
    /* The children of the nearest common ancestor the two are under, or the ancestor itself. */
    for (p = a.node, x = NULL; p != NULL; x = p, p = p->parent)
        for (q = b.node, y = NULL; q != NULL; y = q, q = q->parent) {
            if (p != q) continue;
            if (x == NULL) return a.offset <= node_index(y) ? -1 : 1;
            if (y == NULL) return b.offset <= node_index(x) ? 1 : -1;
            return node_index(x) < node_index(y) ? -1 : 1;
        }
    DFAIL("two places of a selection were compared across trees");
    return 0;
}

/* ---- the text under an element ------------------------------------------------------------------------------- */

/* Whether the characters of `n`, a Text node or a `br`, are the page's own to select: it is in a box, and in no control. */
static bool text_boxes_ask(const lxb_dom_node_t *n, bool *boxed)
{
    lxb_dom_node_t *p = flat_tree_parent(n);

    *boxed = false;
    if (p == NULL || p->type != LXB_DOM_NODE_TYPE_ELEMENT) return true;
    if (!element_view_box_tests_ask(p)) return false;
    *boxed = element_view_subtree_has_boxes(p) && !html_form_is_textarea(p);
    return true;
}

static bool is_break(const lxb_dom_node_t *n)
{
    return n->type == LXB_DOM_NODE_TYPE_ELEMENT && n->local_name == LXB_TAG_BR && n->ns == LXB_NS_HTML;
}

/* The next Text node or `br` after `n` in the flat tree under `root` (within `n` first where `into`), or the one before. */
static lxb_dom_node_t *next_text(const lxb_dom_node_t *n, const lxb_dom_node_t *root, bool into)
{
    lxb_dom_node_t *t = flat_tree_next_in(n, root, !into);

    while (t != NULL && t->type != LXB_DOM_NODE_TYPE_TEXT && !is_break(t)) t = flat_tree_next_in(t, root, false);
    return t;
}

static lxb_dom_node_t *deepest_last(lxb_dom_node_t *n)
{
    for (lxb_dom_node_t *c = flat_tree_last_child(n); c != NULL; c = flat_tree_last_child(n)) n = c;
    return n;
}

static lxb_dom_node_t *previous_text(const lxb_dom_node_t *n, const lxb_dom_node_t *root)
{
    const lxb_dom_node_t *t = n;

    for (;;) {
        lxb_dom_node_t *p;

        if (t == root) return NULL;
        p = flat_tree_prev_sibling(t);
        t = p != NULL ? deepest_last(p) : flat_tree_parent(t);
        if (t == NULL || t == root) return NULL;
        if (t->type == LXB_DOM_NODE_TYPE_TEXT || is_break(t)) return (lxb_dom_node_t *)t;
    }
}

/* The characters of the inline formatting context `n` is on, `*count` 0 where `n` itself has none there. */
static bool characters_ask(const lxb_dom_node_t *n, lxb_dom_element_t **block, LineBoxCharacter **v, size_t *count)
{
    bool boxed, has = false;

    *v = NULL;
    *count = 0;
    if (!text_boxes_ask(n, &boxed)) return false;
    if (!boxed) return true;
    if (!line_box_characters_ask(n, block, v, count)) return false;
    for (size_t i = 0; i < *count && !has; i++) has = (*v)[i].node == n;
    if (!has) {
        layout_job_scratch_free(*v);
        *v = NULL;
        *count = 0;
    }
    return true;
}

/* The first node with characters from `n` on, `n` itself among them, forwards or backwards under `root`; NULL for none. */
static bool text_with_characters_ask(lxb_dom_node_t *n, const lxb_dom_node_t *root, bool forwards, lxb_dom_node_t **out)
{
    lxb_dom_element_t *block;
    LineBoxCharacter *v;
    size_t count;

    for (*out = n; *out != NULL; *out = forwards ? next_text(*out, root, false) : previous_text(*out, root)) {
        if (!characters_ask(*out, &block, &v, &count)) return false;
        layout_job_scratch_free(v);
        if (count > 0) return true;
    }
    return true;
}

/* ---- the place at a point ------------------------------------------------------------------------------------ */

/* The place on the lines of `v`, characters of `block`, nearest to the client point; `*over` the Text node it is on.
   Named residual. Not covered: a replaced or inline-block box on the line, which line_box_characters_ask does not report. Next
   diff builds: those boxes among the characters, each with a place before and one after it. Absence shows as: a press to the
   right of a line that ends with an image putting the caret before the image. */
static bool place_on_lines_ask(lxb_dom_element_t *block, const LineBoxCharacter *v, size_t n, double cx, double cy,
                               PagePlace *out, const lxb_dom_node_t **over)
{
    CssPx p[2];
    FlowPoint o;
    double x, y, best = INFINITY;
    size_t line, i;

    if (!element_view_layout_point_ask(block) || !flow_content_origin_ask(block, &o)) return false;
    element_view_layout_point_px(block, css_px(cx), css_px(cy), p);
    x = p[0].px - o.x.px + element_scroll_position(block, false);
    y = p[1].px - o.y.px + element_scroll_position(block, true);
    *out = place_at(&v[n - 1], !v[n - 1].forced_break);
    if (y >= v[n - 1].bottom.px) return true;
    *out = place_at(&v[0], false);
    if (y < v[0].top.px) return true;
    for (i = 0; i < n && y >= v[i].bottom.px; i++) {}
    line = v[i].line;
    for (; i < n && v[i].line == line; i++) {
        bool in = !v[i].forced_break && x >= v[i].left.px && x < v[i].right.px;

        if (in) *over = v[i].node;
        for (int after = 0; after <= !v[i].forced_break; after++) {
            double d = fabs(((after != 0) == v[i].rtl ? v[i].left : v[i].right).px - x);

            /* Of two forms of one place, the one at the character under the point, else at the one before it. */
            if (d > best || (d == best && !in)) continue;
            best = d;
            *out = place_at(&v[i], after != 0);
        }
    }
    return true;
}

/* Whether `el` is one box of the block flow a point is looked for in: in flow, and no text the page can select in it. */
static bool in_flow_box(lxb_dom_element_t *el)
{
    return !css_display_spells(css_computed_display(el), CSS_KEYWORD_NONE) &&
           !css_computed_keyword_is(el, "position", CSS_KEYWORD_ABSOLUTE) &&
           !css_computed_keyword_is(el, "position", CSS_KEYWORD_FIXED);
}

/* How far below the client point the lines the characters of `text` are on end; false for "not yet". */
static bool lines_bottom_ask(const lxb_dom_node_t *text, double cx, double cy, double *bottom, bool *any)
{
    lxb_dom_element_t *block;
    LineBoxCharacter *v;
    FlowPoint o;
    CssPx p[2];
    size_t n;

    if (!characters_ask(text, &block, &v, &n)) return false;
    *any = n > 0;
    if (n == 0) return true;
    *bottom = v[n - 1].bottom.px;
    layout_job_scratch_free(v);
    if (!element_view_layout_point_ask(block) || !flow_content_origin_ask(block, &o)) return false;
    element_view_layout_point_px(block, css_px(cx), css_px(cy), p);
    *bottom += o.y.px - element_scroll_position(block, true) - p[1].px;
    return true;
}

/* The box in `el` the point is on or next to, as LayoutBlock::PositionForPoint takes it: the first whose bottom is below
   it, else the last, boxes without a height left out. An inline box is on the lines of its text, which stands for it, as a
   Text node does. */
static bool child_at_ask(lxb_dom_element_t *el, double cx, double cy, lxb_dom_node_t **out)
{
    *out = NULL;
    if (!box_tree_children_style_ask(el)) return false;
    for (BoxTreeChild m = box_tree_first_child(el); box_tree_child_exists(m); m = box_tree_next_sibling(el, m)) {
        lxb_dom_node_t *c = m.node;
        double bottom = 0;
        bool any = false;

        if (box_tree_child_is_generated(m)) continue;
        if (c->type == LXB_DOM_NODE_TYPE_TEXT || is_break(c)) {
            if (!lines_bottom_ask(c, cx, cy, &bottom, &any)) return false;
        } else if (c->type == LXB_DOM_NODE_TYPE_ELEMENT && pseudo_element_from(lxb_dom_interface_element(c)) == NULL) {
            lxb_dom_element_t *e = lxb_dom_interface_element(c);
            FlowPoint o;
            CssPx p[2], h;

            if (!element_view_box_tests_ask(c)) return false;
            if (!element_view_has_box(c) || !in_flow_box(e)) continue;
            if (css_display_spells(css_computed_display(e), CSS_KEYWORD_INLINE) && !replaced_element_of(e).replaced) {
                if (!text_with_characters_ask(next_text(c, c, true), c, true, &c)) return false;
                if (c != NULL && !lines_bottom_ask(c, cx, cy, &bottom, &any)) return false;
            } else {
                if (!element_view_layout_point_ask(e) || !flow_border_box_origin_ask(e, &o) ||
                    !used_value_border_edge_ask(e, true, &h))
                    return false;
                any = h.px > 0;
                element_view_layout_point_px(e, css_px(cx), css_px(cy), p);
                bottom = o.y.px + h.px - p[1].px;
            }
        }
        if (!any) continue;
        *out = c;
        if (bottom > 0) return true;
    }
    return true;
}

bool page_place_from_point_ask(lxb_dom_element_t *hit, double x, double y, PagePlace *out, const lxb_dom_node_t **over)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(hit), *text;
    lxb_dom_element_t *block;
    LineBoxCharacter *v;
    size_t count;
    bool inline_context, done;

    *over = NULL;
    *out = (PagePlace){ NULL, 0 };
    /* From the inline box hit to the block its lines are in. */
    for (; n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT; n = flat_tree_parent(n)) {
        CssDisplay d;

        if (!element_view_box_tests_ask(n)) return false;
        d = css_computed_display(lxb_dom_interface_element(n));
        if (!css_display_spells(d, CSS_KEYWORD_INLINE) && !css_display_spells(d, CSS_KEYWORD_CONTENTS)) break;
    }
    while (n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT) {
        lxb_dom_element_t *el = lxb_dom_interface_element(n);

        if (!element_view_box_tests_ask(n)) return false;
        if (!element_view_has_box(n)) return true;
        if (html_form_is_textarea(n) || html_form_input_state(n) != INPUT_STATE_NONE || replaced_element_of(el).replaced) {
            *out = place_beside(n, false);
            return true;
        }
        inline_context = false;
        if (block_flow_display_is_block_container(css_computed_display(el)) &&
            !block_flow_establishes_inline_context_ask(el, &inline_context))
            return false;
        if (inline_context) {
            if (!text_with_characters_ask(next_text(n, n, true), n, true, &text)) return false;
        } else {
            if (!child_at_ask(el, x, y, &text)) return false;
            if (text != NULL && text->type == LXB_DOM_NODE_TYPE_ELEMENT && !is_break(text)) {
                n = text;
                continue;
            }
        }
        if (text == NULL) {
            *out = (PagePlace){ n, 0 };
            return true;
        }
        if (!characters_ask(text, &block, &v, &count)) return false;
        done = place_on_lines_ask(block, v, count, x, y, out, over);
        layout_job_scratch_free(v);
        return done;
    }
    return true;
}

/* ---- units --------------------------------------------------------------------------------------------------- */

/* The character of `v` that `at` stands before, `n` for after the last; `n` + 1 where it is at none of them. */
size_t page_place_index(const LineBoxCharacter *v, size_t n, PagePlace at)
{
    size_t i, found = n + 1;

    for (i = 0; i < n; i++) {
        PagePlace before = place_at(&v[i], false), after = place_at(&v[i], true);

        if (before.node == at.node && before.offset >= at.offset) return i;
        if (after.node == at.node && after.offset <= at.offset) found = i + 1;
    }
    return found;
}

/* The Text node or `br` whose characters `at` stands beside. */
static bool text_of_place_ask(PagePlace at, lxb_dom_node_t **out)
{
    lxb_dom_node_t *root = at.node, *child, *n = at.node;
    uint32_t i = 0;

    while (flat_tree_parent(root) != NULL) root = flat_tree_parent(root);
    if (n->type != LXB_DOM_NODE_TYPE_TEXT) {
        for (child = n->first_child; child != NULL && i < at.offset; child = child->next) i++;
        /* The first text from the place on, else the last before it. */
        n = child == NULL ? next_text(n, root, false)
            : child->type == LXB_DOM_NODE_TYPE_TEXT || is_break(child) ? child : next_text(child, root, true);
        if (!text_with_characters_ask(n, root, true, out)) return false;
        if (*out != NULL) return true;
        n = child == NULL ? deepest_last(at.node) : child;
        if (n->type != LXB_DOM_NODE_TYPE_TEXT && !is_break(n)) n = previous_text(n, root);
        return text_with_characters_ask(n, root, false, out);
    }
    return text_with_characters_ask(n, root, true, out);
}

/* The start of what follows the last character of `v` after its paragraph: before the next text's first character, given
   by its parent (Chrome 159.0.8154.112's own boundary point), or none. */
static bool next_paragraph_ask(const LineBoxCharacter *v, size_t n, PagePlace *out)
{
    lxb_dom_node_t *root = (lxb_dom_node_t *)v[n - 1].node, *text;

    while (flat_tree_parent(root) != NULL) root = flat_tree_parent(root);
    if (!text_with_characters_ask(next_text(v[n - 1].node, root, false), root, true, &text)) return false;
    *out = text == NULL ? (PagePlace){ NULL, 0 } : place_beside(text, false);
    return true;
}

/* The paragraph a place is in: the characters [`from`, `to`) of the context `v`, between forced breaks, and their text. */
typedef struct {
    lxb_dom_element_t *block;
    LineBoxCharacter  *v;
    size_t             n, from, to;
    size_t             at;       /* the character the place stands before, `to` for the paragraph's end */
    uint16_t          *str;
    size_t             units;
    size_t            *first;    /* where each character begins in `str`, and `units` */
} Paragraph;

static void paragraph_release(Paragraph *p)
{
    free(p->first);
    free(p->str);
    layout_job_scratch_free(p->v);
}

/* `*found` false where `at` is beside no text. */
static bool paragraph_ask(PagePlace at, Paragraph *p, bool *found)
{
    lxb_dom_node_t *text;
    size_t j;

    *p = (Paragraph){ 0 };
    *found = false;
    if (!text_of_place_ask(at, &text)) return false;
    if (text == NULL) return true;
    if (!characters_ask(text, &p->block, &p->v, &p->n)) return false;
    p->at = page_place_index(p->v, p->n, at);
    if (p->at > p->n) {   /* beside the text: before its first character */
        for (p->at = 0; p->v[p->at].node != text; p->at++) {}
        if (page_place_compare(at, place_at(&p->v[p->at], false)) > 0) {
            while (p->at < p->n && p->v[p->at].node == text) p->at++;
        }
    }
    for (p->from = p->at; p->from > 0 && !p->v[p->from - 1].forced_break; p->from--) {}
    for (p->to = p->at; p->to < p->n && !p->v[p->to].forced_break; p->to++) {}
    p->str = malloc((2 * (p->to - p->from) + 1) * sizeof *p->str);
    p->first = malloc((p->to - p->from + 1) * sizeof *p->first);
    CHECK(p->str != NULL && p->first != NULL, "page place: OOM reading a paragraph");
    for (j = p->from; j < p->to; j++) {
        uint32_t cp = p->v[j].cp;

        p->first[j - p->from] = p->units;
        if (cp > 0xFFFF) p->str[p->units++] = (uint16_t)(0xD7C0 + (cp >> 10));
        p->str[p->units++] = (uint16_t)(cp > 0xFFFF ? 0xDC00 + (cp & 0x3FF) : cp);
    }
    p->first[p->to - p->from] = p->units;
    *found = true;
    return true;
}

/* The place before code unit `u` of the paragraph's text: after the character before it where `after`, as the end of a
   stretch is, and at the paragraph's end. */
static PagePlace paragraph_place(const Paragraph *p, size_t u, bool after)
{
    size_t j;

    for (j = p->from; j < p->to && p->first[j - p->from] < u; j++) {}
    if (p->n == 0) return (PagePlace){ NULL, 0 };
    if (j > p->from && (after || j == p->to)) return place_at(&p->v[j - 1], true);
    /* An empty paragraph is before its break. */
    return j < p->n ? place_at(&p->v[j], false) : place_at(&p->v[p->n - 1], true);
}

/* Where the paragraph after this one starts: past its break, or before the next text. Its node NULL for none. */
static bool paragraph_next_ask(const Paragraph *p, PagePlace *out)
{
    if (p->to < p->n && (p->to + 1 < p->n || p->v[p->to].node->type == LXB_DOM_NODE_TYPE_TEXT)) {
        *out = place_at(&p->v[p->to], true);
        return true;
    }
    return next_paragraph_ask(p->v, p->n, out);
}

bool page_place_unit_ask(PagePlace at, PageUnit unit, PagePlace *start, PagePlace *end)
{
    PagePlace next;
    Paragraph p;
    size_t s, e;
    bool found;

    *start = *end = at;
    if (unit == PAGE_UNIT_CHARACTER) return true;
    if (!paragraph_ask(at, &p, &found)) return false;
    if (!found) return true;
    if (!paragraph_next_ask(&p, &next)) {
        paragraph_release(&p);
        return false;
    }
    if (unit == PAGE_UNIT_PARAGRAPH) {
        *start = paragraph_place(&p, 0, false);
        *end = next.node != NULL ? next : paragraph_place(&p, p.units, true);
    } else if (p.at == p.to && next.node != NULL) {
        *end = next;
    } else {
        text_boundary_word_around(p.str, p.units, p.first[p.at - p.from], p.at == p.to, &s, &e);
        *start = paragraph_place(&p, s, false);
        *end = paragraph_place(&p, e, true);
    }
    paragraph_release(&p);
    return true;
}

bool page_place_edge_ask(PagePlace at, bool end, PagePlace *out)
{
    Paragraph p;
    bool found;

    *out = at;
    if (!paragraph_ask(at, &p, &found)) return false;
    if (!found) return true;
    if (end && p.at > p.from) *out = place_at(&p.v[p.at - 1], true);
    if (!end && p.at < p.n && (p.at < p.to || p.v[p.at].node->type != LXB_DOM_NODE_TYPE_TEXT)) *out = place_at(&p.v[p.at], false);
    paragraph_release(&p);
    return true;
}

/* The last place of the text before the paragraph `p`, its node NULL for none. */
static bool paragraph_previous_ask(const Paragraph *p, lxb_dom_node_t *root, PagePlace *out)
{
    lxb_dom_element_t *block;
    lxb_dom_node_t *text;
    LineBoxCharacter *v;
    size_t n;

    *out = (PagePlace){ NULL, 0 };
    if (p->from > 0) {
        *out = p->from > 1 && !p->v[p->from - 2].forced_break ? place_at(&p->v[p->from - 2], true)
                                                              : place_at(&p->v[p->from - 1], false);
        return true;
    }
    if (!text_with_characters_ask(previous_text(p->v[0].node, root), root, false, &text)) return false;
    if (text == NULL) return true;
    if (!characters_ask(text, &block, &v, &n)) return false;
    *out = place_at(&v[n - 1], !v[n - 1].forced_break);
    layout_job_scratch_free(v);
    return true;
}

/* Whether `p` is under `root`, which a move does not leave. */
static bool place_under(PagePlace p, const lxb_dom_node_t *root)
{
    return p.node != NULL && (p.node == root || flat_tree_is_descendant(p.node, root));
}

/* The place on line `line` of `v` nearest to `x`, from the context's content origin. */
static PagePlace place_on_line(const LineBoxCharacter *v, size_t n, size_t line, double x)
{
    PagePlace out = { NULL, 0 };
    double best = INFINITY;

    for (size_t i = 0; i < n; i++) {
        if (v[i].line != line) continue;
        for (int after = 0; after <= !v[i].forced_break; after++) {
            double d = fabs(((after != 0) == v[i].rtl ? v[i].left : v[i].right).px - x);

            if (d > best) continue;
            best = d;
            out = place_at(&v[i], after != 0);
        }
    }
    return out;
}

/* The x a run of moves by a line keeps to: where there is none yet, the whole pixel the caret stands in, which is the point
   Chrome 159 hit tests a line at. */
static bool goal_ask(const Paragraph *p, double *goal)
{
    const LineBoxCharacter *c = &p->v[p->at < p->to || p->at == p->from ? (p->at < p->n ? p->at : p->n - 1) : p->at - 1];
    FlowPoint o;

    if (!isnan(*goal)) return true;
    if (!flow_content_origin_ask(p->block, &o)) return false;
    *goal = floor(o.x.px + (p->at < p->to || p->at == p->from ? c->left : c->right).px);
    return true;
}

/* A move by a line from the paragraph `p` the caret is in: to the line beside it, in the text beside this one where it is the
   last here. */
static bool line_move_ask(const Paragraph *p, PageMove move, lxb_dom_node_t *root, double *goal, PagePlace *out)
{
    /* The caret's line is the one of the character after it, but at a paragraph's end. */
    const LineBoxCharacter *c = &p->v[p->at < p->to || p->at == p->from ? (p->at < p->n ? p->at : p->n - 1) : p->at - 1];
    bool up = move == PAGE_MOVE_UP;
    lxb_dom_element_t *block;
    lxb_dom_node_t *text;
    LineBoxCharacter *v;
    PagePlace to;
    FlowPoint o;
    size_t n, i;
    double x;

    if (move == PAGE_MOVE_LINE_START || move == PAGE_MOVE_LINE_END) {
        for (i = 0; i < p->n && p->v[i].line != c->line; i++) {}
        if (move == PAGE_MOVE_LINE_START) {
            *out = place_at(&p->v[i], false);
            return true;
        }
        while (i + 1 < p->n && p->v[i + 1].line == c->line) i++;
        /* A space the line wraps at is past its end. */
        *out = place_at(&p->v[i], !p->v[i].forced_break && !(i + 1 < p->to && p->v[i].cp == ' '));
        return true;
    }
    if (!goal_ask(p, goal) || !flow_content_origin_ask(p->block, &o)) return false;
    x = *goal - o.x.px;
    if (up ? c->line > 0 : c->line < p->v[p->n - 1].line) {
        *out = place_on_line(p->v, p->n, up ? c->line - 1 : c->line + 1, x);
        return true;
    }
    text = up ? previous_text(p->v[0].node, root) : next_text(p->v[p->n - 1].node, root, false);
    if (!text_with_characters_ask(text, root, !up, &text)) return false;
    if (text == NULL) {   /* past the last line is the text's end */
        *out = up ? place_at(&p->v[0], false) : place_at(&p->v[p->n - 1], !p->v[p->n - 1].forced_break);
        return true;
    }
    if (!characters_ask(text, &block, &v, &n)) return false;
    if (!flow_content_origin_ask(block, &o)) {
        layout_job_scratch_free(v);
        return false;
    }
    to = place_on_line(v, n, up ? v[n - 1].line : 0, *goal - o.x.px);
    layout_job_scratch_free(v);
    if (place_under(to, root)) *out = to;
    return true;
}

bool page_place_move_ask(PagePlace at, PageMove move, lxb_dom_node_t *root, double *goal, PagePlace *out)
{
    bool back = move == PAGE_MOVE_LEFT || move == PAGE_MOVE_WORD_LEFT || move == PAGE_MOVE_BACKSPACE ||
                move == PAGE_MOVE_SENTENCE_LEFT || move == PAGE_MOVE_SENTENCE_START, found, ok;
    bool stays = move == PAGE_MOVE_SENTENCE_START || move == PAGE_MOVE_SENTENCE_END;
    PagePlace other;
    Paragraph p;
    size_t u, to;

    *out = at;
    if (move == PAGE_MOVE_START || move == PAGE_MOVE_END) {
        if (!page_place_ends_ask(root, &at, &other)) return false;
        if (at.node != NULL) *out = move == PAGE_MOVE_START ? at : other;
        return true;
    }
    if (!paragraph_ask(at, &p, &found)) return false;
    if (!found) return true;
    if (move >= PAGE_MOVE_LINE_START && move <= PAGE_MOVE_DOWN) {
        ok = line_move_ask(&p, move, root, goal, out);
        paragraph_release(&p);
        return ok;
    }
    if (move == PAGE_MOVE_PARAGRAPH_UP || move == PAGE_MOVE_PARAGRAPH_DOWN) {
        /* A line's move from the paragraph's first line, or its last, keeping to where the caret was. */
        ok = goal_ask(&p, goal);
        p.at = move == PAGE_MOVE_PARAGRAPH_UP ? p.from : p.to;
        ok = ok && line_move_ask(&p, move == PAGE_MOVE_PARAGRAPH_UP ? PAGE_MOVE_UP : PAGE_MOVE_DOWN, root, goal, out);
        paragraph_release(&p);
        return ok;
    }
    if (move == PAGE_MOVE_PARAGRAPH_START || move == PAGE_MOVE_PARAGRAPH_END) {
        *out = paragraph_place(&p, move == PAGE_MOVE_PARAGRAPH_START ? 0 : p.units, move == PAGE_MOVE_PARAGRAPH_END);
        paragraph_release(&p);
        return true;
    }
    u = p.first[p.at - p.from];
    if (!stays && (back ? u == 0 : u == p.units)) {
        ok = back ? paragraph_previous_ask(&p, root, &other) : paragraph_next_ask(&p, &other);
        paragraph_release(&p);
        if (!ok || !place_under(other, root)) return ok;
        *out = other;
        return move != PAGE_MOVE_SENTENCE_LEFT || page_place_move_ask(other, PAGE_MOVE_SENTENCE_START, root, goal, out);
    }
    to = move == PAGE_MOVE_LEFT        ? text_boundary_previous_character(p.str, p.units, u)
         : move == PAGE_MOVE_BACKSPACE ? text_boundary_backspace(p.str, p.units, u)
         : move == PAGE_MOVE_RIGHT     ? text_boundary_next_character(p.str, p.units, u)
         : move == PAGE_MOVE_SENTENCE_LEFT || move == PAGE_MOVE_SENTENCE_START ? text_boundary_previous_sentence(p.str, p.units, u)
         : move == PAGE_MOVE_SENTENCE_RIGHT || move == PAGE_MOVE_SENTENCE_END  ? text_boundary_next_sentence(p.str, p.units, u)
         : move == PAGE_MOVE_WORD_LEFT ? text_boundary_previous_word(p.str, p.units, u)
                                       : text_boundary_next_word(p.str, p.units, u);
    *out = paragraph_place(&p, to, !back);
    paragraph_release(&p);
    return true;
}

bool page_place_ends_ask(lxb_dom_node_t *root, PagePlace *start, PagePlace *end)
{
    lxb_dom_node_t *first, *last;
    lxb_dom_element_t *block;
    LineBoxCharacter *v;
    size_t n, i;

    *start = *end = (PagePlace){ NULL, 0 };
    if (!text_with_characters_ask(next_text(root, root, true), root, true, &first)) return false;
    if (first == NULL) return true;
    last = deepest_last(root);
    if (last->type != LXB_DOM_NODE_TYPE_TEXT && !is_break(last)) last = previous_text(last, root);
    if (!text_with_characters_ask(last, root, false, &last)) return false;
    if (!characters_ask(first, &block, &v, &n)) return false;
    for (i = 0; v[i].node != first; i++) {}
    *start = place_at(&v[i], false);
    layout_job_scratch_free(v);
    if (!characters_ask(last, &block, &v, &n)) return false;
    for (i = n; v[i - 1].node != last; i--) {}
    *end = place_at(&v[i - 1], !v[i - 1].forced_break);
    layout_job_scratch_free(v);
    return true;
}

bool page_place_selectable(const lxb_dom_node_t *n)
{
    lxb_dom_node_t *p = n->type == LXB_DOM_NODE_TYPE_ELEMENT ? (lxb_dom_node_t *)n : flat_tree_parent(n);
    char *v;
    bool takes;

    if (p == NULL || p->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    v = css_computed_value(lxb_dom_interface_element(p), "user-select");
    CHECK(v != NULL, "page place: OOM reading user-select");
    takes = strcmp(v, "none") != 0;
    free(v);
    return takes;
}

size_t page_place_selected(const SelectionPoints *p, const LineBoxCharacter *v, size_t n, bool *out)
{
    const PagePlace start = { p->start_node, p->start }, end = { p->end_node, p->end };
    const lxb_dom_node_t *node = NULL;
    bool whole = false;
    size_t count = 0, i;

    for (i = 0; i < n; i++) {
        bool cut = v[i].node == p->start_node || v[i].node == p->end_node;

        /* A node neither point is in is held as a whole or not at all. */
        if (cut || v[i].node != node)
            whole = page_place_compare(start, place_at(&v[i], false)) <= 0 && page_place_compare(place_at(&v[i], true), end) <= 0 &&
                    page_place_selectable(v[i].node);
        node = cut ? NULL : v[i].node;
        out[i] = whole;
        count += whole;
    }
    return count;
}

bool page_place_goes_on(const SelectionPoints *p, const LineBoxCharacter *c)
{
    return page_place_compare(place_at(c, true), (PagePlace){ p->end_node, p->end }) < 0;
}
