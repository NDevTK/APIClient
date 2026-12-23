/* The scroll bars a scroll container has; see scroll_bars.h. */
#include <math.h>
#include <stdbool.h>
#include <string.h>

#include <lexbor/dom/dom.h>

#include "check.h"
#include "quickjs.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_length.h"
#include "core/css/css_style_declaration.h"
#include "core/dom/document.h"
#include "core/dom/element_view.h"
#include "core/dom/node.h"
#include "core/frame/viewport.h"
#include "core/layout/block_flow.h"
#include "core/layout/custom_scrollbar.h"
#include "core/layout/layout_job.h"
#include "core/layout/replaced_element.h"
#include "core/layout/scroll_bars.h"
#include "core/layout/scroll_container.h"
#include "core/layout/scrolling_area.h"
#include "core/layout/sizing_context.h"
#include "core/layout/used_value.h"
#include "core/paint/scrollbar_theme.h"
#include "solver/static_guard.h"   /* STATIC_ACTIVATION */

/* The question's parameters: sb_code's four, the bar on one side of the element, or of the window over its document, whose root
   element it is; and the bar along its bottom that its content measured with none down its side calls for. */
enum { SB_MEASURED = 5 };

/* `x` is the bar along the bottom, which takes height, and `y` the one down the side, which takes width. */
typedef struct { bool x, y; } SbPair;

/* Which bars the style settles, and which are left to the content; and how many gutters it keeps at the sides whichever bar there
   is: one where the bar stands, or that and the one across. */
typedef struct { SbPair has, asks; int gutters; } SbStyle;

static void sb_axis(CssKeyword overflow, bool visible_asks, bool *has, bool *asks)
{
    *has = overflow == CSS_KEYWORD_SCROLL;
    *asks = overflow == CSS_KEYWORD_AUTO || (visible_asks && overflow == CSS_KEYWORD_VISIBLE);
}

/* The document element of `el`'s document, whose own scroll bar properties are the window's bars', whichever element its overflow
   is from. */
static lxb_dom_element_t *sb_root_of(lxb_dom_element_t *el)
{
    return lxb_dom_interface_element(document_document_element_of(lxb_dom_interface_node(lxb_dom_interface_node(el)->owner_document)));
}

/* `from`'s overflow, on a box of its own or, with `window`, on the window: css-overflow-3 §3.1.4 "Overflow Viewport Propagation":
   "If visible is applied to the viewport, it must be interpreted as auto. If clip is applied to the viewport, it must be
   interpreted as hidden." */
static SbStyle sb_style(lxb_dom_element_t *from, bool window)
{
    lxb_dom_element_t *bars = window ? sb_root_of(from) : from;
    CssKeyword gutter;
    SbStyle s;

    memset(&s, 0, sizeof s);
    /* css-scrollbars-1 §3 "Scrollbar Thickness: the scrollbar-width property". */
    if (css_computed_keyword_is(bars, "scrollbar-width", CSS_KEYWORD_NONE)) return s;
    sb_axis(css_computed_keyword(from, "overflow-x"), window, &s.has.x, &s.asks.x);
    sb_axis(css_computed_keyword(from, "overflow-y"), window, &s.has.y, &s.asks.y);
    /* css-overflow-3 §5.2 "Reserving space for the scrollbar: the scrollbar-gutter property". */
    gutter = css_computed_keyword(bars, "scrollbar-gutter");
    if (gutter != CSS_KEYWORD_AUTO && (window || s.has.y || s.asks.y || css_computed_keyword_is(from, "overflow-y", CSS_KEYWORD_HIDDEN)))
        s.gutters = gutter == CSS_KEYWORD_STABLE ? 1 : 2;
    return s;
}

/* The element whose overflow the window over `doc` takes, NULL for none. */
static lxb_dom_element_t *sb_window_from(lxb_dom_node_t *doc)
{
    lxb_dom_node_t *root = document_document_element_of(doc), *body = document_body_of(doc);

    if (root == NULL || !element_view_has_box(root)) return NULL;
    return lxb_dom_interface_element(body != NULL &&
                                             scroll_container_propagates_overflow_to_viewport(lxb_dom_interface_element(body))
                                         ? body : root);
}

static double sb_ratio(lxb_dom_node_t *n)
{
    return viewport_device_pixel_ratio(document_active_realm_of(lxb_dom_interface_node(n->owner_document)));
}

static bool sb_is_container(lxb_dom_element_t *el) { return scroll_container_is(el) && !replaced_element_is(el); }

static CssPx sb_thickness(lxb_dom_element_t *el, lxb_dom_node_t *doc, bool side);

/* ---- the question ------------------------------------------------------------------------------------------ */

static unsigned sb_code(bool window, bool side) { return 1u + (side ? 1u : 0u) + (window ? 2u : 0u); }

static bool sb_question_ask(lxb_dom_element_t *el, unsigned code, bool *out)
{
    LayoutQuestion q = layout_question(LAYOUT_Q_SCROLL_BARS, el, code);
    LayoutAnswer a;

    LAYOUT_QUESTION_REPEAT_CHECK(q,
        "Finding a container's scroll bar asked for the same bar outside the trial that finds it. The read that asked is of the "
        "content laid out for something other than the container's own box: make it in the trial "
        "scroll_bars_measure_begin enters.");
    if (!layout_job_ask(q, &a)) return false;
    *out = a.scroll_bar;
    return true;
}

/* Whether the content goes past the edge on one axis where the container has bars `x` and `y`, by whole device pixels as
   Chrome tells. Named residual. Not covered: a box narrower than its own side bar, whose padding box is below zero wide,
   where Chrome 159.0.8154.112 gives the bottom bar too. Next diff builds: the padding box's extent before its floor. Absence
   shows as: a 14px wide `overflow: auto` box over tall content with a `clientHeight` 15px greater than Chrome's. */
static bool sb_exceeds_ask(lxb_dom_element_t *el, lxb_dom_node_t *doc, bool x, bool y, bool measured, bool vertical, bool *out)
{
    const double ratio = sb_ratio(lxb_dom_interface_node(el));
    const SizingContext outer = sizing_context_try(doc != NULL ? doc : lxb_dom_interface_node(el), x, y, measured);
    CssPx area, room;
    bool ready;

    ready = !(doc != NULL ? !scrolling_area_viewport_ask(doc, vertical, &area) ||
                               !scroll_bars_window_extent_ask(doc, vertical, &room)
                    : !scrolling_area_element_ask(el, vertical, &area) || !used_value_padding_edge_ask(el, vertical, &room));
    sizing_context_try_end(outer);
    if (ready) *out = floor(area.px * ratio + 0.5) > floor(room.px * ratio + 0.5);
    return ready;
}

/* Whether the content where the container has bars `x` and `y` is past an edge of the whole box, which its bars and gutters are
   no part of. Bars that are there for each other or for the gutters alone go (TryRemovingAutoScrollbars). */
static bool sb_exceeds_whole_ask(lxb_dom_element_t *el, lxb_dom_node_t *doc, const SbStyle *s, bool x, bool y, bool *out)
{
    const double ratio = sb_ratio(lxb_dom_interface_node(el));
    const SizingContext outer = sizing_context_try(doc != NULL ? doc : lxb_dom_interface_node(el), x, y, false);
    const int taken[2] = { s->gutters != 0 ? s->gutters : y ? 1 : 0, x ? 1 : 0 };
    CssPx area[2], room[2];
    bool ready = true;

    for (int k = 0; k < 2 && ready; k++)
        ready = !(doc != NULL ? !scrolling_area_viewport_ask(doc, k == 1, &area[k]) ||
                                   !scroll_bars_window_extent_ask(doc, k == 1, &room[k])
                        : !scrolling_area_element_ask(el, k == 1, &area[k]) || !used_value_padding_edge_ask(el, k == 1, &room[k]));
    sizing_context_try_end(outer);
    *out = false;
    for (int k = 0; k < 2 && ready; k++) {
        if (taken[k] != 0) room[k] = css_px_add(room[k], css_px_scale(sb_thickness(doc != NULL ? NULL : el, doc, k == 0), taken[k]));
        if (floor(area[k].px * ratio + 0.5) > floor(room[k].px * ratio + 0.5)) *out = true;
    }
    return ready;
}

/* Whether it may be past an edge with no bars tried, which gutters alone can make it. */
static bool sb_exceeds_bare_ask(lxb_dom_element_t *el, lxb_dom_node_t *doc, const SbStyle *s, bool *out)
{
    *out = true;
    return s->gutters == 0 || !s->asks.x || !s->asks.y || sb_exceeds_whole_ask(el, doc, s, false, false, out);
}

/* ---- the last layout's --------------------------------------------------------------------------------------- */

/* The name of the pair on the internal slots (core/dom/node.h) of the container, or of the document for the window: bit 0 the bar
   along the bottom, bit 1 the one down the side. */
static JSAtom g_atom_bars = JS_ATOM_NULL;

void scroll_bars_init(JSContext *ctx)
{
    DCHECK(g_atom_bars == JS_ATOM_NULL, "scroll_bars_init ran twice");
    g_atom_bars = JS_NewAtom(ctx, "scrollBars");
    CHECK(g_atom_bars != JS_ATOM_NULL, "the name of a container's scroll bars could not be interned");
}

void scroll_bars_free(JSRuntime *rt)
{
    JS_FreeAtomRT(rt, g_atom_bars);
    g_atom_bars = JS_ATOM_NULL;
}

/* The pair, -1 where no layout left one. */
static int sb_kept(const lxb_dom_node_t *of)
{
    const JSValueConst slots = node_internal_slots_peek(of);
    JSContext *rctx;
    JSValue v;
    int bars = -1;

    if (!JS_IsObject(slots)) return -1;
    rctx = document_realm_of(of);
    if (JS_GetOwnSlot(rctx, &v, slots, g_atom_bars) <= 0) return -1;
    DCHECK(JS_VALUE_GET_TAG(v) == JS_TAG_INT, "a container's kept scroll bars are no integer");
    bars = JS_VALUE_GET_INT(v);
    JS_FreeValue(rctx, v);
    return bars;
}

/* LocalFrameView::PerformLayout's ForceVerticalScrollbarForFirstLayout, once there is a body.
   Named residual. Not covered: a container whose box went away keeps its pair, where Blink's goes with the box. Next diff builds:
   the pair dropped as a layout finds no box. Absence shows as: a bar on a container shown again, over content that only passes the
   edge beside one. */
static int sb_last_or_first(const lxb_dom_node_t *of)
{
    const int bars = sb_kept(of);

    if (bars >= 0) return bars;
    return of->type == LXB_DOM_NODE_TYPE_DOCUMENT && document_body_of((lxb_dom_node_t *)of) != NULL ? 2 : 0;
}

static SbPair sb_last(const lxb_dom_node_t *of)
{
    const int bars = layout_job_last_bars(of, sb_last_or_first);

    return (SbPair){ (bars & 1) != 0, (bars & 2) != 0 };
}

void scroll_bars_keep(LayoutQuestion q, bool has)
{
    lxb_dom_node_t *of = lxb_dom_interface_node(q.element);
    int bars, bit;

    if (q.code == SB_MEASURED) return;
    if (q.code > 2) of = lxb_dom_interface_node(of->owner_document);
    bit = ((q.code - 1u) & 1u) != 0 ? 2 : 1;
    bars = sb_last_or_first(of);
    if (((bars & bit) != 0) == has && (sb_kept(of) >= 0 || of->type != LXB_DOM_NODE_TYPE_DOCUMENT || document_body_of(of) == NULL))
        return;
    bars = has ? bars | bit : bars & ~bit;
    CHECK(JS_DefinePropertyValue(document_realm_of(of), node_internal_slots(of), g_atom_bars, JS_NewInt32(document_realm_of(of), bars),
                                 JS_PROP_C_W_E) >= 0, "a container's scroll bars could not be kept");
}

/* css-overflow-3 §5.1's "UAs must start with the assumption that no scrollbars are needed, and recalculate sizes if it turns out
   they are": the side bar is there where the content is past the end with none, or with the bottom bar that its width then calls
   for; and the bottom one where it is past the side beside whatever side bar there is. */
static bool sb_from_none_ask(lxb_dom_element_t *el, lxb_dom_node_t *doc, const SbStyle *s, bool *y)
{
    bool x = s->has.x, bare;

    *y = false;
    if (!sb_exceeds_bare_ask(el, doc, s, &bare)) return false;
    if (!bare) return true;
    if (!sb_exceeds_ask(el, doc, x, false, false, true, y)) return false;
    if (!*y && s->asks.x) {
        if (!sb_exceeds_ask(el, doc, x, false, false, false, &x)) return false;
        if (x && !sb_exceeds_ask(el, doc, true, false, false, true, y)) return false;
    }
    return true;
}

/* The side bar by the last layout's pair, PaintLayerScrollableArea::UpdateAfterLayout: those of it that the content beside them
   still calls for stay, `*stands` false where none does and the search begins from none. */
static bool sb_from_last_ask(lxb_dom_element_t *el, lxb_dom_node_t *doc, const SbStyle *s, SbPair last, bool *y, bool *stands)
{
    bool x = s->has.x, wide;

    *stands = false;
    if (last.x && s->asks.x && !sb_exceeds_ask(el, doc, true, last.y, false, false, &x)) return false;
    if (last.y || x != s->has.x) {
        if (!sb_exceeds_ask(el, doc, x, last.y, false, true, y)) return false;
        *stands = *y || (x && !last.y);
    }
    if (*stands && *y && x && last.y && s->asks.x) {
        if (!sb_exceeds_whole_ask(el, doc, s, true, true, &wide)) return false;
        *stands = wide;
    }
    return true;
}

bool scroll_bars_question_run(LayoutQuestion q, LayoutAnswer *a)
{
    const bool measured = q.code == SB_MEASURED, window = !measured && q.code > 2, side = !measured && ((q.code - 1u) & 1u) != 0;
    lxb_dom_node_t *doc = window ? lxb_dom_interface_node(lxb_dom_interface_node(q.element)->owner_document) : NULL;
    lxb_dom_element_t *el = q.element;
    const SbStyle s = sb_style(window ? sb_window_from(doc) : el, window);
    const SbPair last = measured ? (SbPair){ false, false } : sb_last(doc != NULL ? doc : lxb_dom_interface_node(el));
    bool x = s.has.x, y = s.has.y, stands = true;

    if (measured) return sb_exceeds_ask(el, NULL, x, y, true, false, &a->scroll_bar);
    if (!side) {
        if (s.asks.y && !sb_question_ask(el, sb_code(window, true), &y)) return false;
        if (!y) {
            if (!sb_exceeds_bare_ask(el, doc, &s, &stands)) return false;
            if (!stands) return !(a->scroll_bar = false);
        }
        if (last.x) {
            if (!sb_exceeds_ask(el, doc, true, y, false, false, &a->scroll_bar)) return false;
            if (a->scroll_bar) return true;
        }
        return sb_exceeds_ask(el, doc, x, y, false, false, &a->scroll_bar);
    }
    if (!sb_from_last_ask(el, doc, &s, last, &y, &stands)) return false;
    if (!stands && !sb_from_none_ask(el, doc, &s, &y)) return false;
    a->scroll_bar = y;
    return true;
}

/* The question of the bar of `of` on one side. */
static LayoutQuestion sb_question(const lxb_dom_node_t *of, bool side)
{
    const bool window = of->type == LXB_DOM_NODE_TYPE_DOCUMENT;
    lxb_dom_node_t *root = window ? document_document_element_of((lxb_dom_node_t *)of) : (lxb_dom_node_t *)of;

    DCHECK(root != NULL, "the window's scroll bars were read of a document with no element, which gives it none");
    return layout_question(LAYOUT_Q_SCROLL_BARS, lxb_dom_interface_element(root), sb_code(window, side));
}

bool scroll_bars_found(const lxb_dom_node_t *of, bool side, bool *has)
{
    return layout_job_found_bar(sb_question(of, side), has);
}
void scroll_bars_rest_on(const lxb_dom_node_t *of, bool side) { layout_job_rest_on_bar(sb_question(of, side)); }

/* ---- what is asked of them ---------------------------------------------------------------------------------- */

/* The bar on one side of `of` under `style`: as it is tried, or found. */
static bool sb_ask(const lxb_dom_node_t *of, const SbStyle *style, bool side, bool *out)
{
    bool x, y;

    *out = side ? style->has.y : style->has.x;
    if (!(side ? style->asks.y : style->asks.x)) return true;
    if (sizing_context_tried(of, &x, &y)) {
        *out = side ? y : x;
    } else {
        const LayoutQuestion q = sb_question(of, side);

        if (!sb_question_ask(q.element, q.code, out)) return false;
    }
    sizing_context_bar_read(of, side, *out);
    return true;
}

bool scroll_bar_ask(lxb_dom_element_t *el, bool side, bool *out)
{
    SbStyle style;

    *out = false;
    if (!sb_is_container(el)) return true;
    style = sb_style(el, false);
    return sb_ask(lxb_dom_interface_node(el), &style, side, out);
}

bool scroll_bar_window_ask(lxb_dom_node_t *doc, bool side, bool *out)
{
    lxb_dom_element_t *from;
    SbStyle style;

    *out = false;
    if (!scrolling_area_viewport_ending_edge_ask(doc)) return false;
    from = sb_window_from(doc);
    if (from == NULL) return true;
    style = sb_style(from, true);
    return sb_ask(doc, &style, side, out);
}

lxb_dom_element_t *scroll_bars_custom_source(lxb_dom_element_t *el, lxb_dom_node_t *doc)
{
    lxb_dom_node_t *root = el != NULL ? NULL : document_document_element_of(doc), *body = el != NULL ? NULL : document_body_of(doc);

    if (el == NULL && root == NULL) return NULL;
    return custom_scrollbar_source(el, el != NULL ? NULL : lxb_dom_interface_element(root),
                                   body != NULL && element_view_has_box(body) ? lxb_dom_interface_element(body) : NULL);
}

/* The thickness of a bar of `el`, or with NULL of the window over `doc`, down the side or along the bottom, in whole device
   pixels as a border's is. */
static CssPx sb_thickness(lxb_dom_element_t *el, lxb_dom_node_t *doc, bool side)
{
    lxb_dom_element_t *of = el != NULL ? el : lxb_dom_interface_element(document_document_element_of(doc));
    lxb_dom_element_t *source = scroll_bars_custom_source(el, doc);
    const double ratio = sb_ratio(lxb_dom_interface_node(of));
    int px;

    if (source == NULL) px = scrollbar_theme_thickness(ratio, css_computed_keyword_is(of, "scrollbar-width", CSS_KEYWORD_THIN));
    else LAYOUT_READ(custom_scrollbar_thickness_ask(source, side, ratio, &px));
    return css_px(px / ratio);
}

lxb_dom_element_t *scroll_bars_style_of(lxb_dom_element_t *el, lxb_dom_node_t *doc)
{
    lxb_dom_element_t *from = el != NULL ? NULL : sb_window_from(doc);

    return el != NULL ? el : from != NULL ? sb_root_of(from) : NULL;
}

/* How many bars' thicknesses are taken at the sides of `el`, or of the window over `doc`: a bar's, or the gutters'. */
static bool sb_sides_ask(lxb_dom_element_t *el, lxb_dom_node_t *doc, const SbStyle *style, int *out)
{
    bool has;

    *out = style->gutters;
    if (style->gutters != 0) return true;
    if (!sb_ask(el != NULL ? lxb_dom_interface_node(el) : doc, style, true, &has)) return false;
    *out = has ? 1 : 0;
    return true;
}

bool scroll_bars_room_ask(lxb_dom_element_t *el, bool vertical, CssPx *out)
{
    SbStyle style;
    int n = 0;
    bool has;

    *out = css_px(0.0);
    if (!sb_is_container(el)) return true;
    style = sb_style(el, false);
    if (vertical) {
        if (!sb_ask(lxb_dom_interface_node(el), &style, false, &has)) return false;
        n = has ? 1 : 0;
    } else if (!sb_sides_ask(el, NULL, &style, &n)) {
        return false;
    }
    if (n != 0) *out = css_px_scale(sb_thickness(el, NULL, !vertical), n);
    return true;
}

CssPx scroll_bars_px(lxb_dom_element_t *el, bool vertical)
{
    CssPx out;

    LAYOUT_READ(scroll_bars_room_ask(el, vertical, &out));
    return out;
}

/* Whether `el` may have room taken at its left: beside its bar in `rtl`, and its other gutter in either direction.
   Named residual. Not covered: an `rtl` container with gutters at both edges and content past its left edge, which Chrome
   159.0.8154.112 shows first scrolled left by a bar's thickness, or by two with a bar along the bottom alone. Next diff builds:
   the scroll position a container keeps where its bars change its scroll origin. Absence shows as: its first `scrollLeft` 0. */
static bool sb_leads(lxb_dom_element_t *el, SbStyle *style)
{
    if (!sb_is_container(el)) return false;
    *style = sb_style(el, false);
    return style->gutters == 2 || css_computed_keyword_is(el, "direction", CSS_KEYWORD_RTL);
}

CssPx scroll_bars_leading_px(lxb_dom_element_t *el, bool vertical)
{
    SbStyle style;
    int n;

    if (vertical || !sb_leads(el, &style)) return css_px(0.0);
    LAYOUT_READ(sb_sides_ask(el, NULL, &style, &n));
    return n != 0 ? sb_thickness(el, NULL, true) : css_px(0.0);
}

bool scroll_bars_leading_ask(lxb_dom_element_t *el)
{
    SbStyle style;
    int unused;

    return !sb_leads(el, &style) || sb_sides_ask(el, NULL, &style, &unused);
}

CssPx scroll_bars_forced_px(lxb_dom_element_t *el, bool vertical)
{
    SbStyle style;

    if (!sb_is_container(el)) return css_px(0.0);
    style = sb_style(el, false);
    if (!vertical && style.gutters != 0) return css_px_scale(sb_thickness(el, NULL, true), style.gutters);
    return (vertical ? style.has.x : style.has.y) ? sb_thickness(el, NULL, !vertical) : css_px(0.0);
}

/* Whether the window's forced bar is being measured: its own ::-webkit-scrollbar may have a width in `vw`, which is then of the
   whole window. */
STATIC_ACTIVATION static bool g_forcing;

static void sb_forced(void *held) { *(bool *)held = false; }

CssPx scroll_bars_window_forced_px(lxb_dom_node_t *doc, bool vertical)
{
    lxb_dom_node_t *root = document_document_element_of(doc);
    CssPx out = css_px(0.0);
    LayoutJobHold hold;
    SbStyle style;
    int n;

    if (g_forcing || root == NULL || !element_view_has_box(root)) return out;
    style = sb_style(lxb_dom_interface_element(root), true);
    n = !vertical && style.gutters != 0 ? style.gutters : (vertical ? style.has.x : style.has.y) ? 1 : 0;
    if (n == 0) return out;
    g_forcing = true;
    layout_job_hold_begin(&hold, sb_forced, &g_forcing);
    out = css_px_scale(sb_thickness(NULL, doc, !vertical), n);
    layout_job_hold_end(&hold);
    g_forcing = false;
    return out;
}

/* `taken` bars' thicknesses off the window's extent. */
static CssPx sb_window_less(lxb_dom_node_t *doc, bool vertical, int taken)
{
    JSContext *dctx = document_active_realm_of(doc);
    CssPx extent = vertical ? viewport_icb_height(dctx) : viewport_icb_width(dctx);

    if (taken == 0) return extent;
    return css_px_max(css_px_sub(extent, css_px_scale(sb_thickness(NULL, doc, !vertical), taken)), css_px(0.0));
}

bool scroll_bars_window_client_ask(lxb_dom_node_t *doc, bool vertical, CssPx *out)
{
    bool has;

    if (!scroll_bar_window_ask(doc, !vertical, &has)) return false;
    *out = sb_window_less(doc, vertical, has ? 1 : 0);
    return true;
}

bool scroll_bars_window_extent_ask(lxb_dom_node_t *doc, bool vertical, CssPx *out)
{
    lxb_dom_element_t *from;
    SbStyle style;
    int n;

    if (vertical) return scroll_bars_window_client_ask(doc, true, out);
    if (!scrolling_area_viewport_ending_edge_ask(doc)) return false;
    from = sb_window_from(doc);
    if (from == NULL) {
        n = 0;
    } else {
        style = sb_style(from, true);
        if (!sb_sides_ask(NULL, doc, &style, &n)) return false;
    }
    *out = sb_window_less(doc, false, n);
    return true;
}

CssPx scroll_bars_window_leading_px(lxb_dom_node_t *doc, bool vertical)
{
    lxb_dom_element_t *from = vertical ? NULL : sb_window_from(doc);

    return from != NULL && sb_style(from, true).gutters == 2 ? sb_thickness(NULL, doc, true) : css_px(0.0);
}

CssPx scroll_bars_window_extent_px(lxb_dom_node_t *doc, bool vertical)
{
    CssPx out;

    LAYOUT_READ(scroll_bars_window_extent_ask(doc, vertical, &out));
    return out;
}

bool scroll_bars_measure_begin(ScrollBarsMeasure *m, lxb_dom_element_t *el)
{
    SbStyle style;
    bool x, y;

    memset(m, 0, sizeof *m);
    m->room = css_px(0.0);
    if (!sb_is_container(el)) return true;
    style = sb_style(el, false);
    x = style.has.x;
    /* What its content reads of its height while that is being measured, as a box held to its bottom does, is the height
       with the bars it is measured with. */
    if ((style.asks.x || style.asks.y) && sizing_context_measures(lxb_dom_interface_node(el), &x, &y)) {
        sizing_context_bar_read(lxb_dom_interface_node(el), false, x);
        if (x) m->room = sb_thickness(el, NULL, false);
        return true;
    }
    if (style.asks.x && !sb_question_ask(el, SB_MEASURED, &x)) return false;
    if (x) m->room = sb_thickness(el, NULL, false);
    if (style.asks.x || style.asks.y) {
        m->outer = sizing_context_try(lxb_dom_interface_node(el), x, style.has.y, true);
        m->entered = true;
    }
    return true;
}

bool scroll_bars_are_tried(lxb_dom_element_t *el)
{
    SbStyle style;

    if (!sb_is_container(el)) return false;
    style = sb_style(el, false);
    return (style.asks.x || style.asks.y) && sizing_context_tries(lxb_dom_interface_node(el));
}

void scroll_bars_measure_end(ScrollBarsMeasure *m)
{
    if (m->entered) sizing_context_try_end(m->outer);
}
