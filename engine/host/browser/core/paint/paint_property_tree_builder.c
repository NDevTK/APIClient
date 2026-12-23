/* See paint_property_tree_builder.h. */
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_transform.h"
#include "core/css/css_transform_matrix.h"
#include "core/dom/element_scroll_position.h"
#include "core/dom/element_view.h"
#include "core/dom/flat_tree.h"
#include "core/dom/pseudo_element.h"
#include "core/frame/viewport.h"
#include "core/layout/scroll_container.h"
#include "core/layout/sticky_position.h"
#include "core/layout/used_value.h"
#include "core/paint/paint_property_tree_builder.h"

/* What the walk has found of one element. */
typedef struct {
    lxb_dom_element_t *el;
    DisplayState       inside;      /* what is laid out inside it, once `has_inside` */
    lxb_dom_element_t *clipping;    /* the nearest of it and its flat-tree ancestors that `clip` cuts, once `has_clipping` */
    uint32_t           stuck;       /* a sticky box's place, 0 until it has one */
    uint8_t            has_inside, has_clipping;
} PptEntry;

/* A plane being painted on. */
typedef struct {
    ElementViewFrame frame;
    uint32_t         place, outer;   /* its own, and the one it is laid in */
} PptPlane;

struct PaintPropertyTreeBuilder {
    DisplayList        *out;
    uint32_t            page;
    PptEntry           *v;                      /* open addressing by element, `cap` a power of two; never walked */
    size_t              n, cap;
    lxb_dom_element_t **climb;                  /* the ancestors one question has yet to answer for, outermost last */
    size_t              climb_cap;
    lxb_dom_element_t **scroller;
    size_t              scroller_n, scroller_cap;
    PptPlane           *plane;                  /* innermost last */
    size_t              plane_n, plane_cap;
    double            (*shift)[2];              /* each of the list's sticky boxes' own, as painted */
    size_t              shift_cap;
    lxb_dom_element_t **stick;                  /* the sticky boxes one box is moved by inside its containing block, outermost last */
    size_t              stick_cap;
    /* The last state `clip` regions were laid under, whose clips the same question names again. */
    lxb_dom_element_t  *cut_by;
    uint32_t            cut_under, cut;
};

static PptEntry *ppt_slot(PptEntry *v, size_t cap, const lxb_dom_element_t *el)
{
    size_t i = (size_t)(((uint64_t)(uintptr_t)el >> 4) * 0x9E3779B97F4A7C15ull >> 32) & (cap - 1);

    while (v[i].el != NULL && v[i].el != el) i = (i + 1) & (cap - 1);
    return &v[i];
}

/* `el`'s entry, made where it has none; good until the next is made. */
static PptEntry *ppt_entry(PaintPropertyTreeBuilder *b, lxb_dom_element_t *el)
{
    PptEntry *e;

    if (b->n * 2 >= b->cap) {
        size_t cap = b->cap ? b->cap * 2 : 64;
        PptEntry *v = calloc(cap, sizeof *v);

        CHECK(v != NULL, "out of memory growing a paint's property trees");
        for (size_t i = 0; i < b->cap; i++)
            if (b->v[i].el != NULL) *ppt_slot(v, cap, b->v[i].el) = b->v[i];
        free(b->v);
        b->v = v;
        b->cap = cap;
    }
    e = ppt_slot(b->v, b->cap, el);
    if (e->el == NULL) {
        e->el = el;
        b->n++;
    }
    return e;
}

static void ppt_push(lxb_dom_element_t ***v, size_t *cap, size_t n, lxb_dom_element_t *el)
{
    if (n == *cap) {
        *cap = *cap ? *cap * 2 : 16;
        *v = realloc(*v, *cap * sizeof **v);
        CHECK(*v != NULL, "out of memory growing a paint's property trees");
    }
    (*v)[n] = el;
}

static uint32_t ppt_clip(PaintPropertyTreeBuilder *b, uint32_t parent, uint32_t place, const ClipRRect *edge)
{
    DisplayClip clip;

    memset(&clip, 0, sizeof clip);
    clip.parent = parent;
    clip.place = place;
    for (int k = 0; k < 4; k++) {
        clip.edge.rect[k] = display_px(edge->rect[k]);
        for (int a = 0; a < 2; a++) clip.edge.radii[k][a] = display_px(edge->radii[k][a]);
    }
    return display_list_add_clip(b->out, &clip);
}

const ElementViewFrame *paint_property_tree_frame(const PaintPropertyTreeBuilder *b)
{
    return b->plane_n > 0 ? &b->plane[b->plane_n - 1].frame : NULL;
}

/* Whether `el` is the box the innermost plane is of. */
static bool ppt_is_root(const PaintPropertyTreeBuilder *b, const lxb_dom_element_t *el)
{
    return b->plane_n > 0 && b->plane[b->plane_n - 1].frame.root == el;
}

/* What is laid out inside `c`, whose own box stands as `s` says. */
static DisplayState ppt_enter(PaintPropertyTreeBuilder *b, lxb_dom_element_t *c, DisplayState s, const char *asker)
{
    ClipRRect edge;
    DisplayPlace place;

    if (clip_chain_overflow_edge(paint_property_tree_frame(b), c, &edge, asker)) s.clip = ppt_clip(b, s.clip, s.place, &edge);
    /* A box of no element holds no scroll position (element_scroll_position reads zero of it). */
    if (!scroll_container_is(c) || pseudo_element_from(c) != NULL) return s;
    memset(&place, 0, sizeof place);
    place.parent = s.place;
    place.scroller = display_list_add_scroller(b->out);
    place.at[0] = element_scroll_position(c, false);
    place.at[1] = element_scroll_position(c, true);
    ppt_push(&b->scroller, &b->scroller_cap, b->scroller_n++, c);
    DCHECKF(b->scroller_n == place.scroller, "a paint's scroll container %zu is numbered %u by its list, which something else "
            "added one to", b->scroller_n, place.scroller);
    s.place = display_list_add_place(b->out, &place);
    return s;
}

/* The place of sticky box `el` in place `in`, which its containing block's contents or a sticky box around it stand in. */
static uint32_t ppt_stick(PaintPropertyTreeBuilder *b, lxb_dom_element_t *el, uint32_t in)
{
    PptEntry *e = ppt_entry(b, el);
    DisplaySticky rule;
    DisplayPlace place;

    if (e->stuck != 0) return e->stuck;
    memset(&rule, 0, sizeof rule);
    memset(&place, 0, sizeof place);
    for (int k = 0; k < 2; k++) {
        lxb_dom_element_t *scroller = NULL;
        double scroll = 0.0, base = 0.0;
        uint32_t at = in;

        rule.scroller[k] = DISPLAY_STICKY_UNMOVED;
        for (; at != 0; at = b->out->place[at - 1].parent) {
            const DisplayPlace *p = &b->out->place[at - 1];

            if (p->sticky != 0) {
                if (rule.outer[k] == 0) rule.outer[k] = at;
                base += b->shift[p->sticky - 1][k];
            } else if (p->matrix == 0 && (p->scroller == 0 || scroll_container_scrolls_axis(b->scroller[p->scroller - 1], k == 1))) {
                rule.scroller[k] = p->scroller;
                scroller = p->scroller == 0 ? NULL : b->scroller[p->scroller - 1];
                scroll = p->at[k];
                break;
            }
        }
        sticky_position_axis(el, scroller, k == 1, &rule.axis[k]);
        place.at[k] = -sticky_axis_shift(&rule.axis[k], scroll, base);
    }
    place.parent = in;
    place.sticky = display_list_add_sticky(b->out, &rule);
    if (place.sticky > b->shift_cap) {
        b->shift_cap = b->shift_cap ? b->shift_cap * 2 : 8;
        b->shift = realloc(b->shift, b->shift_cap * sizeof *b->shift);
        CHECK(b->shift != NULL, "out of memory growing a paint's sticky boxes");
    }
    for (int k = 0; k < 2; k++) b->shift[place.sticky - 1][k] = -place.at[k];
    return e->stuck = display_list_add_place(b->out, &place);
}

/* Where `el`'s own box stands, where its containing block's contents stand in `in`: in a place of its own where it is sticky, and in
   that of the sticky boxes between the two, which are in flow and move it (an inline box, a table's row) though none of them is
   its containing block. */
static uint32_t ppt_stuck(PaintPropertyTreeBuilder *b, lxb_dom_element_t *el, lxb_dom_element_t *cb, uint32_t in)
{
    size_t n = 0;

    for (lxb_dom_element_t *c = el; c != NULL && c != cb; c = css_parent_element(c)) {
        if (sticky_position_is(c)) ppt_push(&b->stick, &b->stick_cap, n++, c);
        if (ppt_is_root(b, c) || css_computed_keyword_is(c, "position", CSS_KEYWORD_ABSOLUTE) ||
            css_computed_keyword_is(c, "position", CSS_KEYWORD_FIXED))
            break;
    }
    while (n > 0) in = ppt_stick(b, b->stick[--n], in);
    return in;
}

/* Where the box of `el` stands and the overflow clips over it. */
static DisplayState ppt_around(PaintPropertyTreeBuilder *b, lxb_dom_element_t *el, const char *asker)
{
    DisplayState s = { b->page, 0 };
    size_t n = 0;
    bool on_root = false;

    for (lxb_dom_element_t *c = el;;) {
        lxb_dom_element_t *cb;
        PptEntry *e;

        if (ppt_is_root(b, c)) {
            s.place = b->plane[b->plane_n - 1].place;
            if (n == 0) return s;
            on_root = true;
            break;
        }
        cb = clip_chain_containing_block(c);
        if (cb == NULL) {
            if (used_value_fixed_to_viewport(c)) s.place = 0;
            break;
        }
        e = ppt_entry(b, cb);
        if (e->has_inside) {
            s = e->inside;
            break;
        }
        ppt_push(&b->climb, &b->climb_cap, n++, cb);
        c = cb;
    }
    while (n > 0) {
        lxb_dom_element_t *c = b->climb[--n];
        PptEntry *e;

        /* A plane's own box stands on it, wherever the plane stands. */
        if (!on_root) s.place = ppt_stuck(b, c, clip_chain_containing_block(c), s.place);
        on_root = false;
        s = ppt_enter(b, c, s, asker);
        e = ppt_entry(b, c);
        e->inside = s;
        e->has_inside = 1;
    }
    s.place = ppt_stuck(b, el, clip_chain_containing_block(el), s.place);
    return s;
}

/* The nearest of `el` and its flat-tree ancestors on the plane being painted that css-masking-1 Appendix A's `clip` cuts, NULL
   for none. */
static lxb_dom_element_t *ppt_clipping(PaintPropertyTreeBuilder *b, lxb_dom_element_t *el, const char *asker)
{
    lxb_dom_element_t *found = NULL;
    size_t n = 0;

    for (lxb_dom_node_t *p = lxb_dom_interface_node(el); p != NULL && p->type == LXB_DOM_NODE_TYPE_ELEMENT;
         p = flat_tree_parent(p)) {
        lxb_dom_element_t *c = lxb_dom_interface_element(p);
        PptEntry *e = ppt_entry(b, c);
        ClipRRect edge;

        if (e->has_clipping) {
            found = e->clipping;
            break;
        }
        ppt_push(&b->climb, &b->climb_cap, n++, c);
        if (clip_chain_clip_edge(paint_property_tree_frame(b), c, &edge, asker)) {
            found = c;
            break;
        }
        if (ppt_is_root(b, c)) break;
    }
    while (n > 0) {
        PptEntry *e = ppt_entry(b, b->climb[--n]);

        e->clipping = found;
        e->has_clipping = 1;
    }
    return found;
}

/* The nearest above `el` on the plane being painted. */
static lxb_dom_element_t *ppt_clipping_above(PaintPropertyTreeBuilder *b, lxb_dom_element_t *el, const char *asker)
{
    lxb_dom_node_t *up = ppt_is_root(b, el) ? NULL : flat_tree_parent(lxb_dom_interface_node(el));

    return up != NULL && up->type == LXB_DOM_NODE_TYPE_ELEMENT ? ppt_clipping(b, lxb_dom_interface_element(up), asker) : NULL;
}

uint32_t paint_property_tree_plane_enter(PaintPropertyTreeBuilder *b, lxb_dom_element_t *el, const char *asker)
{
    PptPlane *p;
    const ElementViewFrame *in;
    DisplayMatrix matrix;
    DisplayPlace place;

    DCHECK(css_transform_paints_apart(el), "a plane was entered of a box no transform lays on one");
    if (b->plane_n == b->plane_cap) {
        b->plane_cap = b->plane_cap ? b->plane_cap * 2 : 4;
        b->plane = realloc(b->plane, b->plane_cap * sizeof *b->plane);
        CHECK(b->plane != NULL, "out of memory growing the planes being painted");
    }
    p = &b->plane[b->plane_n];
    p->outer = ppt_around(b, el, asker).place;
    in = paint_property_tree_frame(b);
    memset(&matrix, 0, sizeof matrix);
    element_view_frame_enter(in, el, &p->frame, &matrix.map, &matrix.env, asker);
    memset(&place, 0, sizeof place);
    place.parent = p->outer;
    place.matrix = display_list_add_matrix(b->out, &matrix);
    place.in_3d = in != NULL && in->root == css_parent_element(el) && css_transform_in_3d_context(el) &&
                  p->outer == b->plane[b->plane_n - 1].place;
    memcpy(place.at, p->frame.corner, sizeof place.at);
    p->place = display_list_add_place(b->out, &place);
    b->plane_n++;
    return p->place;
}

DisplayState paint_property_tree_plane_leave(PaintPropertyTreeBuilder *b, lxb_dom_element_t *el)
{
    DCHECK(ppt_is_root(b, el), "a plane was left that is not the one being painted");
    b->plane_n--;
    return (DisplayState){ b->plane[b->plane_n].outer, 0 };
}

DisplayState paint_property_tree_state(PaintPropertyTreeBuilder *b, lxb_dom_element_t *el, ClipChain which, const char *asker)
{
    DisplayState s = ppt_around(b, el, asker);
    lxb_dom_element_t *by = which == CLIP_CHAIN_PLANE ? ppt_clipping_above(b, el, asker) : ppt_clipping(b, el, asker);

    if (which == CLIP_CHAIN_CSS) {
        s.clip = 0;
    } else if (which == CLIP_CHAIN_CONTENTS) {
        PptEntry *e = ppt_entry(b, el);

        if (!e->has_inside) {
            s = ppt_enter(b, el, s, asker);
            e->inside = s;
            e->has_inside = 1;
        }
        s = e->inside;
    }
    if (by == NULL) return s;
    /* `clip` cuts whatever is below its box in the flat tree, wherever that stands, so its clips are laid over the containing
       block chain's. */
    if (b->cut == 0 || b->cut_by != by || b->cut_under != s.clip) {
        const uint32_t under = s.clip;

        b->cut = under;
        for (lxb_dom_element_t *c = by; c != NULL; c = ppt_clipping_above(b, c, asker)) {
            ClipRRect edge;

            if (!clip_chain_clip_edge(paint_property_tree_frame(b), c, &edge, asker))
                DFAIL("a box recorded as cut by `clip` is cut by none: its style changed within one paint");
            else
                b->cut = ppt_clip(b, b->cut, ppt_around(b, c, asker).place, &edge);
        }
        b->cut_by = by;
        b->cut_under = under;
    }
    s.clip = b->cut;
    return s;
}

uint32_t paint_property_tree_scroller(PaintPropertyTreeBuilder *b, lxb_dom_element_t *el, const char *asker)
{
    const uint32_t place = paint_property_tree_state(b, el, CLIP_CHAIN_CONTENTS, asker).place;
    const uint32_t scroller = place != 0 ? b->out->place[place - 1].scroller : 0;

    DCHECK(scroller != 0 && b->scroller[scroller - 1] == el, "the contents of a scroll container stand in the place of another");
    return scroller;
}

PaintPropertyTreeBuilder *paint_property_tree_builder_begin(JSContext *ctx, DisplayList *out)
{
    PaintPropertyTreeBuilder *b = calloc(1, sizeof *b);
    DisplayPlace page;

    CHECK(b != NULL, "out of memory beginning a paint's property trees");
    DCHECK(out->place_n == 0 && out->clip_n == 0 && out->scroller_n == 0, "a paint's property trees were begun over a list that has some");
    b->out = out;
    memset(&page, 0, sizeof page);
    for (int k = 0; k < 2; k++) page.at[k] = viewport_window_scroll(ctx, k == 1);
    b->page = display_list_add_place(out, &page);
    return b;
}

void paint_property_tree_builder_free(PaintPropertyTreeBuilder *b)
{
    free(b->v);
    free(b->climb);
    free(b->scroller);
    free(b->plane);
    free(b->shift);
    free(b->stick);
    free(b);
}

uint32_t paint_property_tree_page(const PaintPropertyTreeBuilder *b) { return b->page; }

lxb_dom_element_t *const *paint_property_tree_scrollers(const PaintPropertyTreeBuilder *b, size_t *n)
{
    *n = b->scroller_n;
    return b->scroller;
}
