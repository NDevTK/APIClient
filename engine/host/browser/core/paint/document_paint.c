/* See core/paint/document_paint.h for why this is a component and not a line at each caller. */
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/dom/dom.h>
#include <lexbor/html/html.h>

#include "solver/static_guard.h"
#include "check.h"
#include "core/css/css_color.h"
#include "core/css/css_color_scheme.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_length.h"
#include "core/css/css_system_color.h"
#include "core/dom/document.h"
#include "core/dom/element_scroll_position.h"
#include "core/dom/node.h"
#include "core/encoding/encoding.h"
#include "core/frame/viewport.h"
#include "core/frame/window_proxy.h"
#include "core/graphics/raster_surface.h"
#include "core/layout/layout_job.h"
#include "core/paint/box_paint.h"
#include "core/paint/display_list.h"
#include "core/paint/display_list_places.h"
#include "core/paint/display_list_raster.h"
#include "core/paint/document_paint.h"
#include "core/paint/paint_layer_scrollable_area.h"
#include "core/paint/painted_frame.h"
#include "core/paint/scrollable_area_painter.h"
#include <lexbor/core/base.h>   /* lexbor_calloc: the allocator the engine gives its refusal edge */
#include "core/layout/box_tree.h"
#include "quickjs.h"

/* How big the tree is that CSS 2.1 §E.2 "Painting order" is about to be walked over: the elements of `root`'s
 * flat subtree (css-shadow-1 §4.1) with its generated boxes, walked by box_tree_next_in as core/paint/paint_order.c
 * walks it, so the
 * offer count beside it is read against the population the painter could have collected from. No ratio between
 * the two is asserted; core/paint/document_paint.h's field states why. One tree walk per paint. */
static unsigned dp_element_count(lxb_dom_element_t *root)
{
    lxb_dom_node_t *r = lxb_dom_interface_node(root);
    lxb_dom_node_t *n;
    unsigned count = 0;

    for (n = r; n != NULL; n = box_tree_next_in(n, r, true))
        if (n->type == LXB_DOM_NODE_TYPE_ELEMENT) count++;
    DCHECK(count >= 1u,
           "the flat-tree inclusive descendants of a root ELEMENT hold no element at all — the walk starts AT "
           "that element, so a zero is the walker skipping its own starting node");
    return count;
}

/* What step 22 left: the region and ratio it painted for, and CSS 2.1 §E.2's list with its census. Immutable once
   document_paint_frame returns it. */
struct DocumentPaintFrame {
    bool           region;     /* CSS 2.1 §2.3.1 established a rendered region; false leaves everything below zero */
    DisplayPx      rect[4];    /* that region, in CSS pixels */
    double         dpr;        /* the device ratio the region is rasterized at, read once at the paint */
    int            w, h;       /* the region's device size (display_list_raster_region_size) */
    bool           walked;     /* the root generated a box and §E.2's walk ran over it */
    DisplayList    dl;         /* initialised on every arm, so the raster and the release need no arm of their own */
    BoxPaintCensus census;
    bool           complete;
    unsigned       elements;
    /* The document's title at this paint (HTML §3.1.7's getter steps), a scalar value string of `title_n` bytes:
       step 22 updates the user interface of the node navigable too, whose tab shows it. */
    char          *title;
    uint32_t       title_n;
    uint64_t       serial;     /* document_paint_serial */
    JSValue       *scroller;   /* the elements of the scroll containers `dl` numbers, from `finish` */
    /* The canvas surface's sRGB colour from `begin`, and from `finish` CSS 2.1 §14.2's colour over it, opaque. */
    double         canvas[3];
    /* While the walk is in progress: §E.2's painter and what the element census is taken over. */
    BoxPaintWalk      *walk;
    JSContext         *ctx;
    lxb_dom_element_t *root;
};

/* STATIC_TOKEN: the frames this process has begun. Its one reader, the zone, compares a frame's number with the one it
   took last, so another flow's frame only makes a number it has not seen, which a new frame is. */
STATIC_TOKEN static uint64_t g_frames_begun;

uint64_t document_paint_serial(const DocumentPaintFrame *f) { return f->serial; }
uint64_t document_paint_serial_next(void) { return ++g_frames_begun; }

DocumentPaintFrame *document_paint_begin(JSContext *ctx, lxb_dom_document_t *doc)
{
    DocumentPaintFrame *f;
    lxb_dom_element_t  *root;
    CssDisplay          display;
    char                dbuf[64];
    bool                boxless;
    CssPx               region[4];

    DCHECK(ctx != NULL, "a document was painted with no realm to ask it in — CSS 2.1 §2.3.1 \"The canvas\"'s "
                        "region is a fact about the viewport this document is presented on, which "
                        "core/frame/viewport.h reads out of a realm");
    DCHECK(doc != NULL, "a paint was asked of no document");
    DCHECK(layout_job_holds_thread(),
           "a document was painted with no layout job holding the thread — step 22's caller enters the job "
           "the walk's layout questions and computed values are asked on");
    f = lexbor_calloc(1, sizeof *f);
    CHECK(f != NULL, "update the rendering step 22 could not allocate its frame");
    f->serial = document_paint_serial_next();
    display_list_init(&f->dl);
    {
        size_t raw_n, n;
        char *raw = document_title(lxb_dom_interface_node(doc), &raw_n);

        f->title = encoding_scalar_value_string(raw, raw_n, &n);
        free(raw);
        /* A title past 4 GiB is a document past the instance's linear memory. */
        CHECKF(n <= UINT32_MAX, "a title of %zu bytes is past a frame's count", n);
        f->title_n = (uint32_t)n;
    }

    /* CSS 2.1 §2.3.1 "The canvas": "rendering generally occurs within a finite region of the canvas, established
       by the user agent according to the target medium". A document no navigable presents has none, and the
       frame then holds no picture. Asked before the walk, whose step 1 would ask the same component. */
    f->region = viewport_canvas_region(ctx, region);
    if (!f->region) return f;
    for (int i = 0; i < 4; i++) f->rect[i] = display_px(region[i]);
    /* The device ratio is an operand of the raster, read once here so every mark is rasterized at the ratio of
       the world that painted it (two arms of one fork can have two viewports). */
    f->dpr = viewport_device_pixel_ratio(ctx);
    display_list_raster_region_size(f->rect, f->dpr, &f->w, &f->h);

    /* DOM §4.2.1 "Document tree"'s document element, read from the tree as it is now: a page may remove it. */
    root = lxb_dom_interface_element(document_document_element_of(lxb_dom_interface_node(doc)));
    /* css-display-3 §2.5 "Box Generation: the none and contents keywords" for the root, asked here because
       core/paint/stacking_order.h's stacking-context test is stated over a box. css-display-3 §2.8 "The Root
       Element's Principal Box" makes `contents` compute to `block` on the root (core/css/css_computed_value.c
       performs it), so `none` is the one keyword that reaches this arm. It is not element_view_has_box, which
       also answers whether the document is presented, a fact that routes to the region arm above instead. */
    boxless = root == NULL;
    {
        CssColor surface = boxless ? css_system_color(CSS_SYSTEM_COLOR_CANVAS, CSS_COLOR_SCHEME_LIGHT)
                                   : css_canvas_surface_color(root);

        DCHECK(surface.a == 1.0, "the Canvas system colour is not opaque");
        for (int i = 0; i < 3; i++) f->canvas[i] = surface.c[i];
    }
    if (!boxless) {
        display = css_computed_display(root);
        DCHECKF(!css_display_spells(display, CSS_KEYWORD_CONTENTS),
                "the root element's computed `display` is `%s`; css-display-3 §2.8 \"The Root Element's "
                "Principal Box\" computes `contents` to `block` on the root, which core/css/css_computed_value.c "
                "performs, so this is that file disagreeing with the section it implements",
                css_display_name(display, dbuf, sizeof dbuf));
        boxless = css_display_spells(display, CSS_KEYWORD_NONE);
    }
    if (boxless) {
        /* Nothing for CSS 2.1 §E.2 to walk: the picture is the region with no mark, and whole. */
        f->complete = true;
        return f;
    }
    /* CSS 2.1 §E.2 "Painting order" over the root's stacking context (CSS 2.1 §9.9.1: the root element forms the
       root stacking context), one offer per `document_paint_step`. */
    f->walked = true;
    f->ctx = ctx;
    f->root = root;
    f->walk = box_paint_begin(ctx, root, &f->dl, &f->census);
    return f;
}

bool document_paint_step(DocumentPaintFrame *f)
{
    DCHECK(f != NULL, "a paint was stepped through nothing");
    /* NAMED RESIDUAL. Not covered: the offer's reads beyond its element's client rectangles (a text run's
       fragments, a replaced element's intrinsic size) still run whole on the job's nested drives, and the
       element census at the end is one walk. Next: each such producer asked in document_paint_ready under the
       same resting drive. How its absence shows: a flow's slice overrun inside step 22 with `_layoutJobRests`
       flat across one offer whose element's rectangles were already answered. */
    return f->walk != NULL && box_paint_step(f->walk);
}

bool document_paint_ready(DocumentPaintFrame *f)
{
    DCHECK(f != NULL, "a paint's next offer was asked about through nothing");
    return f->walk == NULL || box_paint_ready(f->walk);
}

/* The window's scroll bars, over the page, which nothing of it reaches: Chrome clips it to what is beside them. */
static void dp_window_bars(DocumentPaintFrame *f)
{
    lxb_dom_node_t *doc = lxb_dom_interface_node(lxb_dom_interface_node(f->root)->owner_document);
    CssPx window[4] = { css_px(0.0), css_px(0.0), viewport_icb_width(f->ctx), viewport_icb_height(f->ctx) };
    const double scroll[2] = { viewport_window_scroll(f->ctx, false), viewport_window_scroll(f->ctx, true) };
    ScrollbarSet bars;

    LAYOUT_READ(paint_layer_scrollbars_ask(NULL, doc, window, false, &bars));
    scrollable_area_paint(&f->dl, &bars, (DisplayState){ 0, 0 }, 0, scroll,
                          css_element_color_scheme(f->root) == CSS_COLOR_SCHEME_DARK);
}

void document_paint_finish(DocumentPaintFrame *f)
{
    DCHECK(f != NULL, "a paint was finished through nothing");
    if (f->walk != NULL) {
        size_t n;
        lxb_dom_element_t *const *el = box_paint_scrollers(f->walk, &n);

        DCHECKF(n == f->dl.scroller_n, "a paint names %zu scroll containers and its list %u", n, f->dl.scroller_n);
        f->scroller = n ? lexbor_malloc(n * sizeof *f->scroller) : NULL;
        CHECK(f->scroller != NULL || n == 0, "update the rendering step 22 could not hold its frame's scroll containers");
        for (size_t i = 0; i < n; i++) f->scroller[i] = node_wrap(f->ctx, lxb_dom_interface_node(el[i]));
        /* A false answer is a painter that met an operand it could not compute and stopped; every mark it laid
           stays in the list, so the frame is a partial picture rather than none. */
        f->complete = box_paint_end(f->walk);
        if (f->complete) dp_window_bars(f);
        f->walk = NULL;
        f->elements = dp_element_count(f->root);
    }
    /* A finished frame is immutable and holds nothing borrowed, which is what DOCUMENT_PAINT_FRAME_LAYOUT
       states for a frame an object owns. */
    f->ctx = NULL;
    f->root = NULL;
    display_list_seal(&f->dl);
    /* CSS 2.1 §E.2 step 1 lays the canvas's colour once, for the root element. */
    for (size_t i = 0; i < f->dl.n; i++) {
        const CssColor *c = &f->dl.v[i].color;

        if (f->dl.v[i].kind != DISPLAY_MARK_FILL_CANVAS) continue;
        for (int k = 0; k < 3; k++) f->canvas[k] = c->c[k] * c->a + f->canvas[k] * (1.0 - c->a);
        break;
    }
}

double (*document_paint_scroll_ask(const DocumentPaintFrame *f, JSContext *docctx, size_t *n))[2]
{
    double (*scroll)[2];

    DCHECK(f->walk == NULL, "a frame was asked where it is scrolled to while its paint is still walking");
    if (!f->region || !f->complete) return NULL;
    *n = (size_t)f->dl.scroller_n + 1;
    scroll = malloc(*n * sizeof *scroll);
    CHECK(scroll != NULL, "out of memory reading a frame's scroll positions");
    for (int k = 0; k < 2; k++) scroll[0][k] = viewport_window_scroll(docctx, k == 1);
    for (size_t i = 1; i < *n; i++)
        for (int k = 0; k < 2; k++)
            scroll[i][k] = element_scroll_position(lxb_dom_interface_element(node_of(f->scroller[i - 1])), k == 1);
    if (display_list_draws_scroll(&f->dl, f->dpr, scroll)) return scroll;
    free(scroll);
    return NULL;
}

uint32_t document_paint_canvas_color(const DocumentPaintFrame *f)
{
    DCHECK(f != NULL && f->walk == NULL, "a frame's canvas colour was asked for while its paint is still walking");
    return (uint32_t)raster_surface_quantize(f->canvas[0]) << 16 |
           (uint32_t)raster_surface_quantize(f->canvas[1]) << 8 | raster_surface_quantize(f->canvas[2]);
}

/* The layout of a finished frame (quickjs.h's JSRecordLayout), by which a published frame's object releases,
   marks and writes it: the title's bytes, the display list's marks, its bitmaps with their pixels and its paths
   with their doubles and their gradients' stops, its gradient images with their stops and interpolations, each
   array exactly its count (display_list_seal), and the three pointers a frame holds only
   while it paints. */
static uint32_t dp_bitmap_bytes(const void *r)
{
    return (uint32_t)((const DisplayBitmap *)r)->n;
}
static const JSRecordField DP_BITMAP_FIELDS[] = {
    { offsetof(DisplayBitmap, rgba), JS_REC_POD_ARRAY, 1, dp_bitmap_bytes, NULL },
};
static const JSRecordLayout DP_BITMAP_LAYOUT = { sizeof(DisplayBitmap), NULL, 0, DP_BITMAP_FIELDS, 1, NULL };
static uint32_t dp_path_doubles(const void *r)
{
    const DisplayPath *p = r;
    return p->ops + p->dash_n;
}
static uint32_t dp_path_stops(const void *r)
{
    return ((const DisplayPath *)r)->server.nstops;
}
static const JSRecordField DP_PATH_FIELDS[] = {
    { offsetof(DisplayPath, v), JS_REC_POD_ARRAY, sizeof(double), dp_path_doubles, NULL },
    { offsetof(DisplayPath, server) + offsetof(SvgGradient, stops), JS_REC_POD_ARRAY, sizeof(SvgGradientStop),
      dp_path_stops, NULL },
};
static const JSRecordLayout DP_PATH_LAYOUT = { sizeof(DisplayPath), NULL, 0, DP_PATH_FIELDS, 2, NULL };
static uint32_t dp_gradient_stops(const void *r)
{
    return (uint32_t)((const DisplayGradient *)r)->g.nstops;
}
static uint32_t dp_gradient_pairs(const void *r)
{
    return (uint32_t)((const DisplayGradient *)r)->g.npairs;
}
static const JSRecordField DP_GRADIENT_FIELDS[] = {
    { offsetof(DisplayGradient, g) + offsetof(CssGradientUsed, stops), JS_REC_POD_ARRAY,
      sizeof(CssGradientUsedStop), dp_gradient_stops, NULL },
    { offsetof(DisplayGradient, g) + offsetof(CssGradientUsed, pair), JS_REC_POD_ARRAY,
      sizeof(CssColorInterpolation), dp_gradient_pairs, NULL },
};
static const JSRecordLayout DP_GRADIENT_LAYOUT = { sizeof(DisplayGradient), NULL, 0, DP_GRADIENT_FIELDS, 2, NULL };
static uint32_t dp_gradients(const void *r)
{
    const DocumentPaintFrame *f = r;
    DCHECK(f->dl.grad_cap == f->dl.grad_n,
           "a published frame's gradients hold spare capacity — document_paint_finish seals them");
    return (uint32_t)f->dl.grad_n;
}
static uint32_t dp_paths(const void *r)
{
    const DocumentPaintFrame *f = r;
    DCHECK(f->dl.path_cap == f->dl.path_n,
           "a published frame's paths hold spare capacity — document_paint_finish seals them");
    return (uint32_t)f->dl.path_n;
}
static uint32_t dp_marks(const void *r)
{
    const DocumentPaintFrame *f = r;
    DCHECK(f->dl.cap == f->dl.n, "a published frame's marks hold spare capacity — document_paint_finish seals them");
    return (uint32_t)f->dl.n;
}
static uint32_t dp_bitmaps(const void *r)
{
    const DocumentPaintFrame *f = r;
    DCHECK(f->dl.img_cap == f->dl.img_n,
           "a published frame's bitmaps hold spare capacity — document_paint_finish seals them");
    return (uint32_t)f->dl.img_n;
}
static uint32_t dp_rounded_clips(const void *r)
{
    const DocumentPaintFrame *f = r;
    DCHECK(f->dl.rrect_cap == f->dl.rrect_n,
           "a published frame's rounded clips hold spare capacity — document_paint_finish seals them");
    return (uint32_t)f->dl.rrect_n;
}
static uint32_t dp_tiles(const void *r)
{
    const DocumentPaintFrame *f = r;
    DCHECK(f->dl.tile_cap == f->dl.tile_n, "a published frame's tiles hold spare capacity — document_paint_finish seals them");
    return (uint32_t)f->dl.tile_n;
}
static uint32_t dp_effects(const void *r)
{
    const DocumentPaintFrame *f = r;
    DCHECK(f->dl.effect_cap == f->dl.effect_n, "a published frame's effects hold spare capacity — document_paint_finish seals them");
    return (uint32_t)f->dl.effect_n;
}
static uint32_t dp_matrices(const void *r)
{
    const DocumentPaintFrame *f = r;
    DCHECK(f->dl.matrix_cap == f->dl.matrix_n, "a published frame's matrices hold spare capacity — document_paint_finish seals them");
    return (uint32_t)f->dl.matrix_n;
}
static uint32_t dp_places(const void *r)
{
    const DocumentPaintFrame *f = r;
    DCHECK(f->dl.place_cap == f->dl.place_n, "a published frame's places hold spare capacity — document_paint_finish seals them");
    return (uint32_t)f->dl.place_n;
}
static uint32_t dp_sticky(const void *r)
{
    const DocumentPaintFrame *f = r;
    DCHECK(f->dl.sticky_cap == f->dl.sticky_n, "a published frame's sticky rules hold spare capacity — document_paint_finish seals them");
    return (uint32_t)f->dl.sticky_n;
}
static uint32_t dp_thumbs(const void *r)
{
    const DocumentPaintFrame *f = r;
    DCHECK(f->dl.thumb_cap == f->dl.thumb_n, "a published frame's thumbs hold spare capacity — document_paint_finish seals them");
    return (uint32_t)f->dl.thumb_n;
}
static uint32_t dp_clips(const void *r)
{
    const DocumentPaintFrame *f = r;
    DCHECK(f->dl.clip_cap == f->dl.clip_n, "a published frame's clips hold spare capacity — document_paint_finish seals them");
    return (uint32_t)f->dl.clip_n;
}
static uint32_t dp_scrollers(const void *r)
{
    const DocumentPaintFrame *f = r;

    return f->scroller != NULL ? f->dl.scroller_n : 0;
}
/* A display list's arrays are the twelve the fields below name; one more owes a field and a shrink in display_list_seal, or a
   copied frame keeps the original's. */
_Static_assert(offsetof(DisplayList, on_plane) == 12 * 3 * sizeof(size_t) + sizeof(size_t),
               "DisplayList's arrays changed and DP_FRAME_FIELDS did not");
static uint32_t dp_title_bytes(const void *r)
{
    return ((const DocumentPaintFrame *)r)->title_n;
}
static const JSRecordField DP_FRAME_FIELDS[] = {
    { offsetof(DocumentPaintFrame, title), JS_REC_POD_ARRAY, 1, dp_title_bytes, NULL },
    { offsetof(DocumentPaintFrame, dl) + offsetof(DisplayList, v), JS_REC_POD_ARRAY, sizeof(DisplayMark),
      dp_marks, NULL },
    { offsetof(DocumentPaintFrame, dl) + offsetof(DisplayList, img), JS_REC_INLINE_ARRAY, 0, dp_bitmaps,
      &DP_BITMAP_LAYOUT },
    { offsetof(DocumentPaintFrame, dl) + offsetof(DisplayList, path), JS_REC_INLINE_ARRAY, 0, dp_paths,
      &DP_PATH_LAYOUT },
    { offsetof(DocumentPaintFrame, dl) + offsetof(DisplayList, grad), JS_REC_INLINE_ARRAY, 0, dp_gradients,
      &DP_GRADIENT_LAYOUT },
    { offsetof(DocumentPaintFrame, dl) + offsetof(DisplayList, rrect), JS_REC_POD_ARRAY, sizeof(DisplayRRect),
      dp_rounded_clips, NULL },
    { offsetof(DocumentPaintFrame, dl) + offsetof(DisplayList, tile), JS_REC_POD_ARRAY, sizeof(DisplayTile), dp_tiles,
      NULL },
    { offsetof(DocumentPaintFrame, dl) + offsetof(DisplayList, effect), JS_REC_POD_ARRAY, sizeof(FilterEffect), dp_effects,
      NULL },
    { offsetof(DocumentPaintFrame, dl) + offsetof(DisplayList, matrix), JS_REC_POD_ARRAY, sizeof(DisplayMatrix), dp_matrices,
      NULL },
    { offsetof(DocumentPaintFrame, dl) + offsetof(DisplayList, place), JS_REC_POD_ARRAY, sizeof(DisplayPlace), dp_places,
      NULL },
    { offsetof(DocumentPaintFrame, dl) + offsetof(DisplayList, sticky), JS_REC_POD_ARRAY, sizeof(DisplaySticky), dp_sticky,
      NULL },
    { offsetof(DocumentPaintFrame, dl) + offsetof(DisplayList, thumb), JS_REC_POD_ARRAY, sizeof(DisplayThumb), dp_thumbs,
      NULL },
    { offsetof(DocumentPaintFrame, dl) + offsetof(DisplayList, clip), JS_REC_POD_ARRAY, sizeof(DisplayClip), dp_clips,
      NULL },
    { offsetof(DocumentPaintFrame, scroller), JS_REC_VALUE_ARRAY, 0, dp_scrollers, NULL },
    { offsetof(DocumentPaintFrame, walk), JS_REC_NULL, 0, NULL, NULL },
    { offsetof(DocumentPaintFrame, ctx), JS_REC_NULL, 0, NULL, NULL },
    { offsetof(DocumentPaintFrame, root), JS_REC_NULL, 0, NULL, NULL },
};
const JSRecordLayout DOCUMENT_PAINT_FRAME_LAYOUT = {
    sizeof(DocumentPaintFrame), NULL, 0, DP_FRAME_FIELDS,
    sizeof DP_FRAME_FIELDS / sizeof DP_FRAME_FIELDS[0], NULL
};

bool document_paint_finished(const DocumentPaintFrame *f)
{
    DCHECK(f != NULL, "a paint was asked whether it finished through nothing");
    return f->walk == NULL;
}

void document_paint_frame_free(JSContext *ctx, DocumentPaintFrame *f)
{
    DCHECK(f != NULL, "a paint frame was released through nothing");
    /* An abandoned paint (its step machine torn down or forked away mid-walk) releases its walk unread. */
    if (f->walk != NULL) (void)box_paint_end(f->walk);
    for (uint32_t i = 0; i < dp_scrollers(f); i++) JS_FreeValue(ctx, f->scroller[i]);
    lexbor_free(f->scroller);
    display_list_free(&f->dl);
    free(f->title);
    free(f);
}

const char *document_paint_title(const DocumentPaintFrame *f, size_t *n)
{
    DCHECK(f != NULL && n != NULL, "a frame's title was asked of no frame, or with nowhere to put its length");
    *n = f->title_n;
    /* A frame restored from its record holds no buffer for an empty title. */
    return f->title_n ? f->title : "";
}

const DisplayList *document_paint_list(const DocumentPaintFrame *f)
{
    DCHECK(f != NULL && f->walk == NULL, "a frame's display list was asked for while its paint is still walking");
    return &f->dl;
}

/* A same-instance child navigable's picture: the frame its own step 22 last published in the running world,
   rasterized at the embedder's ratio. A container document is ordered before its children in HTML §8.1.7.3
   update the rendering step 2, so the child's frame is read here, at the composite, and not copied at the
   embedder's paint, which would show the child's previous frame. A document no longer active in this world (a
   navigation replaced it or §7.5.10 destroyed it since the embedder painted) has no picture to show. */
static bool dp_surface_picture(const DisplaySurfaceSource *src, uint32_t doc, double s, RasterSurface *out)
{
    PaintedFrame shown;
    DisplayListRasterCount rc;
    int w, h;

    raster_surface_init(out, 0, 0);
    if (window_proxy_document_state(doc) != WP_DOC_ACTIVE) return false;
    if (!painted_frame_shown(window_proxy_realm_of_document(doc), &shown) || !shown.frame->region) return false;
    display_list_raster_region_size(shown.frame->rect, s, &w, &h);
    raster_surface_init(out, w, h);
    if (shown.frame->walked) display_list_raster_embedding(&shown.frame->dl, s, shown.scroll, src, out, &rc);
    return true;
}

/* The active document of the child navigable a surface mark names, in the running world. */
static uint32_t dp_surface_document(const DisplaySurfaceSource *src, uint32_t navigable)
{
    (void)src;
    return window_proxy_active_document_of_navigable(navigable);
}

/* A child whose active document a peer instance holds: only the zone composites its picture. */
static bool dp_surface_foreign(const DisplaySurfaceSource *src, uint32_t doc)
{
    (void)src;
    return window_proxy_document_state(doc) == WP_DOC_REMOTE;
}

static const DisplaySurfaceSource DP_SURFACES = { dp_surface_document, dp_surface_foreign, dp_surface_picture, NULL };

bool document_paint_raster(const DocumentPaintFrame *f, const double (*scroll)[2], RasterSurface *out,
                           DocumentPaintCount *count)
{
    DisplayListRasterCount rc;

    DCHECK(f != NULL && out != NULL && count != NULL,
           "a frame was rasterized from nothing, onto nothing, or with nowhere to write what the raster did");
    DCHECK(f->walk == NULL, "a frame was rasterized while its paint is still walking");
    memset(count, 0, sizeof *count);
    raster_surface_init(out, 0, 0);
    if (!f->region) return false;
    raster_surface_init(out, f->w, f->h);
    count->census = f->census;
    count->complete = f->complete;
    count->elements = f->elements;
    if (f->walked) {
        display_list_raster_embedding(&f->dl, f->dpr, scroll, &DP_SURFACES, out, &rc);
        count->marks = rc.marks;
        count->spans = rc.spans;
        count->pixels = rc.pixels;
    }
    DCHECKF(raster_surface_bytes(out) == (size_t)(f->w > 0 ? f->w : 0) * (size_t)(f->h > 0 ? f->h : 0) * 4u,
            "a %dx%d device surface rasterized for a %g x %g CSS-pixel region holds %zu bytes; the frame sized "
            "both by one call", f->w, f->h, f->rect[2].px, f->rect[3].px, raster_surface_bytes(out));
    return true;
}

bool document_paint_raster_layers(const DocumentPaintFrame *f, const double (*scroll)[2], DisplayLayers *out,
                                  DocumentPaintCount *count)
{
    DisplayListRasterCount rc;

    DCHECK(f != NULL && out != NULL && count != NULL && out->n == 0,
           "a frame's layers were asked of no frame, into no sequence or one already holding layers, or with "
           "nowhere to write what the raster did");
    DCHECK(f->walk == NULL, "a frame was rasterized while its paint is still walking");
    memset(count, 0, sizeof *count);
    if (!f->region) return false;
    count->census = f->census;
    count->complete = f->complete;
    count->elements = f->elements;
    memset(&rc, 0, sizeof rc);
    if (f->walked) {
        display_list_raster_layers(&f->dl, f->dpr, scroll, &DP_SURFACES, 0, 0, f->w, f->h, out, &rc);
    } else {
        DisplayList none;

        display_list_init(&none);
        display_list_raster_layers(&none, f->dpr, NULL, &DP_SURFACES, 0, 0, f->w, f->h, out, &rc);
    }
    count->marks = rc.marks;
    count->spans = rc.spans;
    count->pixels = rc.pixels;
    return true;
}
