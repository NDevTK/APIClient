/* WHAT A DOCUMENT LOOKS LIKE — HTML §8.1.7.3 update the rendering step 22's paint ("update the rendering or user
 * interface of doc and its node navigable to reflect the current state"), and the raster that turns what it left
 * into an RGBA bitmap.
 *
 * It is a component because the two halves below it each refuse the other's operand: core/paint/box_paint.h
 * paints one stacking context into a display list and takes no surface, and core/paint/display_list_raster.h
 * composites a list onto a surface the caller has already sized and reads no viewport. The root element, CSS
 * 2.1 §2.3.1 "The canvas"'s region and the device ratio are three operands neither assembles.
 *
 * The paint and the raster are two entries because they happen at two moments. The paint is step 22, run by
 * core/rendering/rendering.c inside a layout job it enters and resting between offers, and it reads the tree, the cascade and the viewport of
 * the world standing at that rendering opportunity; its frame is immutable and core/paint/painted_frame.h keeps
 * the document's last one. The raster reads the frame alone, so an image is of the frame the page's own event
 * loop painted and never of a tree read later.
 *
 * The region is read first. A document no navigable presents has none, and its frame holds no picture: the
 * raster answers false with a zero-area surface. A root that generates no box (css-display-3 §2.5's `none`; §2.8
 * computes `contents` to `block` on the root) or no document element at all is a whole, empty picture: the
 * region's surface with no mark, `complete` true and zero offers. A painter that stops is not a false answer:
 * box_paint keeps every mark it laid, so the frame is a partial picture with `complete` false. */
#ifndef ENGINE_HOST_BROWSER_CORE_PAINT_DOCUMENT_PAINT_H
#define ENGINE_HOST_BROWSER_CORE_PAINT_DOCUMENT_PAINT_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/dom.h>

#include "core/graphics/raster_surface.h"
#include "core/paint/box_paint.h"   /* `BoxPaintCensus` — what became of each of CSS 2.1 §E.2's offers, and
                                       why the ones that laid nothing laid nothing */
#include "core/paint/display_list_raster.h"   /* DisplayLayers */
#include "quickjs.h"

/* WHAT A PAINT DID, in the four numbers a bitmap cannot state and the one bit that says whether it is whole.
   `offers` is core/paint/box_paint.h's own — the steps CSS 2.1 §E.2 "Painting order"'s walk OFFERED, which
   separates a walk that reached no box from one whose boxes painted nothing. `marks`, `spans` and `pixels`
   are core/paint/display_list_raster.h's three, unchanged in meaning: a pixel is counted once per mark that
   covers it, so a document whose marks overlap reports more pixels than the surface holds.
   `complete` IS THE WALK'S OWN ANSWER AND IS NOT THIS ENTRY'S RETURN. False is a painter that met an operand
   it could not compute and stopped, which leaves a PARTIAL picture — every mark it had already laid is in the
   image — so a caller that treats it as a failure discards a rendering that is correct as far as it goes.
   It is TRUE for a root that generates no box, whose picture is whole and empty; `offers` is the field that
   separates that from a walk, because a walk over a root always offers at least one step. */
typedef struct {
    size_t   marks;
    size_t   spans;
    size_t   pixels;
    bool     complete;
    /* WHAT BECAME OF EACH OF THOSE OFFERS, and WHY the ones that laid nothing laid nothing —
       core/paint/box_paint.h's two populations, carried whole rather than summarised. Its own `offers` is the
       DENOMINATOR of both and is what a caller quoting any of these numbers quotes beside them; a decline
       reported without it is a numerator alone.
       THIS STRUCT USED TO CARRY ITS OWN `offers` FIELD BESIDE THE CENSUS AND IT IS DELETED RATHER THAN
       ASSERTED EQUAL. Two fields holding one fact is the pair that drifts, and an assert between them would
       have been the vacuous kind — this entry assigned one from the other on the line above it, so the two
       sides could not disagree under any state of the program. The field that survives is the census's,
       because the census is where the number is DERIVED. */
    BoxPaintCensus census;
    /* AND HOW BIG THE TREE WAS THAT THE WALK RAN OVER, which is the one fact `offers` cannot carry and the
       one a reader needs most.
       AN OFFER COUNT IS A STATEMENT ABOUT THE WALK AND THIS IS A STATEMENT ABOUT THE DOCUMENT, taken at the
       same instant, by the same walker, over the same subtree — the root element's flat-tree inclusive
       descendants (css-shadow-1 §4.1), which is the population CSS 2.1 §E.2's own walk advances through. Two readings of one moment: a walk offering seven steps over three elements is
       a document with nothing in it, and a walk offering seven over nine hundred is a walk that reached
       almost none of a document that HAS something in it, and those take opposite work. Nothing else this
       entry reports separates them, because every number beside it is the walk's own.
       IT IS NOT AN ASSERT AND CANNOT BE ONE, which is worth stating so the next reader does not spend a diff
       trying: no sound inequality holds between the two. Every element may legitimately generate no box
       (css-display-3 §2.5's `none`, which `po_box_generation` skips WITH its subtree), so the offers may be
       far below the elements; and CSS 2.1 §E.2's table arm offers SEVEN steps for one `display: table`
       element while its steps 4 and 7 offer two per in-flow block-level descendant, so the offers may be far
       above them. The pair is a COMPARISON a reader makes and not a bound this engine may assert. */
    unsigned elements;
} DocumentPaintCount;

/* Step 22's output for one document: the region it painted for, CSS 2.1 §E.2's list and its census. */
typedef struct DocumentPaintFrame DocumentPaintFrame;

/* Paint `doc` in its realm `ctx`, resting between CSS 2.1 §E.2's offers. `begin` answers a newly allocated frame
   the caller owns (document_paint_frame_free, which also releases a paint abandoned mid-walk); `step` paints one
   offer and answers whether another remains; `finish` closes the walk, after which the frame is immutable. Each
   of the three runs with the layout job the walk's questions are asked on entered (asserted at `begin`), so
   every computed value is held in that job's cascade record; the job outlives the walk. */
DocumentPaintFrame *document_paint_begin(JSContext *ctx, lxb_dom_document_t *doc);
/* The same for a document whose ink alone was written since its last frame (core/paint/kept_paint.h): a frame that paints what was
   written and takes every other mark from the last one painted whole. NULL where the document is painted whole: something else
   changed, the ink of anything may have, or something in a box on a plane of its own was written and the page is scrolled from
   where that paint found it.
   Named residual. Not covered: what is laid again is every offer of a written element, of what is above it and of what is below;
   and a plane's marks are of the scroll position they were painted at (display_list_lays_beside). Next: the offers a property
   that is not inherited reaches, its element's alone, and a plane's coordinates taken from its box's corner. Its absence shows as
   `_paintFramesPatched` standing for a hover inside a transformed box over a page that scrolls. */
DocumentPaintFrame *document_paint_begin_patch(JSContext *ctx);
bool document_paint_is_patched(const DocumentPaintFrame *f);
/* Whether the marks a finished patched frame took stand where the document lays them now, asked once the layout it was painted on
   was left: no scroll bar came or went since `kept`'s paint, and each box scrolls as far as it did. */
bool document_paint_patch_stands(const DocumentPaintFrame *f, const KeptPaint *kept);
bool document_paint_step(DocumentPaintFrame *f);
/* Whether the next offer's geometry is answered (core/paint/box_paint.h's box_paint_ready: its element's client
   rectangles and the offer's own asks, under a resting drive opened on the entered job), so the offer reads
   them from the job's memo. False ("not yet") when the activation must rest, its questions suspended on the
   job; true when no offer is left. Asked before each `step`, with no drive open. */
bool document_paint_ready(DocumentPaintFrame *f);
void document_paint_finish(DocumentPaintFrame *f);
bool document_paint_finished(const DocumentPaintFrame *f);
void document_paint_frame_free(JSContext *ctx, DocumentPaintFrame *f);
/* A finished frame's record layout, which the object that publishes it is declared with. */
extern const JSRecordLayout DOCUMENT_PAINT_FRAME_LAYOUT;

/* Which frame `f` is among every one this process painted, from 1: two reads that answer one serial are of one frame,
   which is immutable, so its reader need not rasterize it again. A name for the host and never page state. */
uint64_t document_paint_serial(const DocumentPaintFrame *f);

/* A finished frame's canvas colour as opaque 0xRRGGBB: CSS 2.1 §14.2's background colour over the canvas surface
   (css-color-adjust-1 §2.4), and none of the background's images. A window shows it wherever a frame has no pixel, as
   where the person makes the window larger than the last one: Chrome 159 paints rgb(34, 68, 102) there for
   `body { background: linear-gradient(red, red) #224466 }`. Named residual. Not covered: a frame that is a child
   navigable of an embedder of another used scheme, whose canvas css-color-adjust-1 §2.4 makes opaque. Next diff lays
   this colour beneath that child's picture. Absence shows as a dark frame's light text on its light embedder. */
uint32_t document_paint_canvas_color(const DocumentPaintFrame *f);

/* Whether a finished frame shows a child navigable. */
bool document_paint_embeds(const DocumentPaintFrame *f);

/* The marks a finished frame laid itself and the bitmaps they index, borrowed for the frame's lifetime, whatever part of them the
   rendered region shows: CSS 2.1 §E.2's of the document for one that is not patched. */
const DisplayList *document_paint_list(const DocumentPaintFrame *f);

/* How many scroll positions a frame is drawn at: its window's, and one for each scroll container its places name. */
size_t document_paint_scroll_n(const DocumentPaintFrame *f);
/* Where the document `f` was painted of is scrolled to now, in CSS pixels: its window, then each of those containers, `*n` of
   them, the caller's to free. NULL where `f` with only its scroll positions
   written is not what the document looks like there (display_list_draws_scroll), and it is painted again. */
double (*document_paint_scroll_ask(const DocumentPaintFrame *f, JSContext *docctx, size_t *n))[2];

/* A frame's serial (document_paint_serial) for one that is another at other scroll positions. */
uint64_t document_paint_serial_next(void);

/* Rasterize `f` into `out` at the scroll positions `scroll` (document_paint_scroll_ask's, or NULL for the ones it was painted
   at), writing what the paint and the raster did to `count`. False where the frame holds no
   rendered region, and then `out` is a zero-area surface and every field of `count` is zero. `out` is
   initialised on every arm and is the caller's to free on every arm; it may not already hold pixels. */
bool document_paint_raster(const DocumentPaintFrame *f, const double (*scroll)[2], RasterSurface *out,
                           DocumentPaintCount *count);
/* `document_paint_raster` as the zone composes it: `out` (empty on entry, the caller's to free with
   display_layers_free) holds the frame's pictures over its device region cut around each child a peer instance
   paints (core/paint/display_list_raster.h's layers). False, with `out` empty, where there is no region.
   Named residual. Not covered: both run to completion when the host reads a frame, and charge no flow, however large a
   blur, an image or the region is. Next diff builds: a raster job that rests at the work quantum and charges its pixels.
   Absence shows as: one read holding the thread for longer than a quantum on a page with a wide blurred shadow. */
bool document_paint_raster_layers(const DocumentPaintFrame *f, const double (*scroll)[2], DisplayLayers *out,
                                  DocumentPaintCount *count);

/* How far down the window is scrolled where `f` is shown, in CSS pixels. */
double document_paint_window_at(const DocumentPaintFrame *f, const double (*scroll)[2]);
int document_paint_window_device_at(const DocumentPaintFrame *f, const double (*scroll)[2]);
/* The device pixels a CSS one is in `f`. */
double document_paint_ratio(const DocumentPaintFrame *f);
/* What a frame has to say of the window's scroll, in device pixels: where it is shown at and how far the person's input
   scrolls it, 0 where it does not. */
typedef struct { int at, end; } DocumentPaintScroll;
/* `f` as whoever shows it scrolls it before the page is painted again (core/paint/display_list_raster.h's ahead), with `margin`
   device pixels of the page past the window's edges, as far as it has them. `out` is empty on entry and the caller's to free
   with display_ahead_free. False where there is nothing to scroll or layers cannot stand for the page. */
bool document_paint_raster_ahead(const DocumentPaintFrame *f, const double (*scroll)[2], int margin, DisplayAhead *out,
                                 DocumentPaintScroll *window);
/* A number that is the same for two shown frames only where they differ by the window's scroll alone, those of the child
   navigables of this instance with them. */
uint64_t document_paint_content(const DocumentPaintFrame *f, const double (*scroll)[2]);

#endif /* ENGINE_HOST_BROWSER_CORE_PAINT_DOCUMENT_PAINT_H */
