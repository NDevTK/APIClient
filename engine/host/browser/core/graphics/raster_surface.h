/* THE DESTINATION — an RGBA bitmap and the one operation that puts a fill's coverage into it.
 *
 * IT IS A SEPARATE COMPONENT FROM THE FILL BECAUSE IT HAS CONSUMERS THE FILL DOES NOT. core/paint/
 * display_list.h's `DISPLAY_MARK_FILL_RECT` and `DISPLAY_MARK_FILL_CANVAS` are areas with no path in them at
 * all, so the display-list road reaches a surface through a rectangle it can state directly; and a fill has
 * sinks that are not surfaces, which is what `RasterSpanFn` exists for. Splitting them is also what makes
 * each one exercisable alone: a fill can be held to a span count with no bitmap under it, and a surface can
 * be held to a composited byte with no path over it.
 *
 * THE COMPONENTS ARE NON-PREMULTIPLIED, AND THE REASON IS A STANDARD RATHER THAN A PREFERENCE. HTML §4.12.5.7
 * "Premultiplied alpha and the 2D rendering context" defines the two representations by what the components
 * MEAN — "Under non-premultiplied alpha, the red, green, and blue components of a pixel represent that
 * pixel's color, and its alpha component represents that pixel's opacity" — and its own table settles the
 * choice for any surface a page reads back component by component: `rgba(255, 127, 0, 0)` and
 * `rgba(0, 127, 255, 0)` are BOTH `0, 0, 0, 0` premultiplied and are distinct non-premultiplied, so eight-bit
 * premultiplied storage is a lossy round trip for exactly the colours a page can set and then read. The
 * arithmetic below pays for that in a division; a surface that composites and is never read back could
 * reasonably choose otherwise, and none exists.
 *
 * THE CLAMP AND THE QUANTIZATION ARE THIS COMPONENT'S BY ITS CONSUMER'S OWN INSTRUCTION. core/css/
 * css_color.h keeps a colour's components unclamped and says why — a colour "can legitimately lie outside the
 * destination's gamut" — and core/paint/display_list.h says where that is resolved: "The clip and the 8-bit
 * quantization belong to whichever surface finally rasterizes". So an out-of-range component here is a
 * LEGITIMATE VALUE a cascade computed and never an invariant to assert on; clamping it is the answer, and a
 * `DCHECK` over it would hand any page that writes `rgb(300 -5 999)` an abort switch. What this may assert is
 * what the FILL handed it, because that is this codebase's own arithmetic.
 *
 * ROUNDING IS `floor(v * 255 + 0.5)` AND IS STATED BECAUSE IT IS OBSERVABLE. Two renderings of one document
 * must agree byte for byte (rasterizer.h), and a rounding mode that differed between two builds would break
 * that without breaking anything a reader could point at; this one is arithmetic on doubles with no library
 * call and no rounding-mode dependence in it. */
#ifndef ENGINE_HOST_BROWSER_CORE_GRAPHICS_RASTER_SURFACE_H
#define ENGINE_HOST_BROWSER_CORE_GRAPHICS_RASTER_SURFACE_H

#include <stddef.h>
#include <stdint.h>

#include "core/graphics/rasterizer.h"

/* `px` is four bytes per pixel, R G B A, row-major, `4 * width * height` of them. A zero-area surface holds
   NULL rather than an empty allocation, which is a state rather than an absence: `width` and `height` say
   which, and HTML admits a canvas of either dimension zero.
   The surface covers device pixels [x, x + width) x [y, y + height): a fill reports spans and a reader asks
   pixels in device coordinates, so a layer smaller than the target it composites into (Skia's saveLayer
   bounds) is addressed in the target's own space. */
typedef struct {
    uint8_t *px;
    int      width;
    int      height;
    int      x;
    int      y;
} RasterSurface;

/* §4.12.5.1.22 "Drawing model"'s own starting bitmap — "Render the shape or image onto an infinite
   transparent black bitmap" — so a new surface is transparent black and not opaque white. `raster_surface_init`
   places it at the device origin. */
void raster_surface_init(RasterSurface *s, int width, int height);
void raster_surface_init_at(RasterSurface *s, int x, int y, int width, int height);

/* The first byte of device pixel (x, y), which the caller has checked lies on `s` and that `s` holds pixels. */
static inline uint8_t *raster_surface_at(const RasterSurface *s, int x, int y)
{
    return s->px + ((size_t)(y - s->y) * (size_t)s->width + (size_t)(x - s->x)) * 4;
}
void raster_surface_free(RasterSurface *s);

/* ONE SOLID PAINT OVER ONE SURFACE, and the counters that make a fill through it checkable. `r`, `g`, `b` are
   sRGB components and `a` is a straight alpha; all four are a cascade's or a page's numbers and are clamped
   at the quantization rather than asserted. `spans` and `pixels` count what this sink was HANDED, which is
   the half `raster_fill`'s return value cannot state: a fill that emitted runs nobody received and a fill
   that emitted none are the same number at the caller, and two counts that must agree are not. */
typedef struct {
    RasterSurface *surface;
    double         r, g, b, a;
    size_t         spans;
    size_t         pixels;
} RasterPaint;

void raster_paint_init(RasterPaint *p, RasterSurface *s, double r, double g, double b, double a);

/* A `RasterSpanFn`. Source-over, which is HTML §4.12.5.1.17 "Compositing"'s default `globalCompositeOperation`
   and the only operator this component has; a second operator is a second landing and there is nothing here
   that pretends otherwise. */
void raster_paint_span(void *user, int y, int x, int len, double coverage);

/* One pixel's four components at device (x, y), for a fixture or a comparison. Out-of-range coordinates are
   this codebase's own indexing error and are asserted. */
void raster_surface_get(const RasterSurface *s, int x, int y, uint8_t rgba[4]);

/* `src` composited onto the pixels of `dst` it covers, with every source alpha scaled by `alpha`, source-over
   as raster_paint_span composites: the step css-color-4 §3.3 "Transparency: the opacity property" describes,
   an offscreen rendering blended "into the current composite rendering". `src` lies inside `dst`. */
void raster_surface_composite(RasterSurface *dst, const RasterSurface *src, double alpha);

/* `src`'s alpha `a` onto `dst`'s alpha `b` at every pixel of `dst`, one outside `src` having none (css-masking-1 §7.8's
   operators and §7.10's masking). `dst`'s colours are kept. `src` lies inside `dst`. */
typedef enum {
    RASTER_ALPHA_ADD = 1,    /* a + b - ab */
    RASTER_ALPHA_SUBTRACT,   /* a(1 - b) */
    RASTER_ALPHA_INTERSECT,  /* ab, which is also what a mask leaves of what it masks */
    RASTER_ALPHA_EXCLUDE     /* a + b - 2ab */
} RasterAlphaOp;
void raster_surface_combine_alpha(RasterSurface *dst, const RasterSurface *src, RasterAlphaOp op);

/* Each pixel's alpha times its colour's luminance (css-masking-1 §7.10.1 "Mask processing"'s luminance mask, over sRGB
   components as Chrome 159.0.8154.112 takes them). */
void raster_surface_luminance_to_alpha(RasterSurface *s);

/* THE ONE QUANTIZATION — a component in [0, 1] to the byte this surface stores, clamped and rounded half up.
   IT IS EXPORTED SO THERE IS ONE ANSWER AND NOT TWO. A second compositor — core/paint/display_list_raster.c's
   image sink is the first — has to turn the same doubles into the same bytes, and a private copy of
   `floor(v * 255 + 0.5)` beside this one is two right answers to one question, which is the shape that drifts:
   the day either grows a dither, a gamma step or a different rounding, one compositor would quietly disagree
   with the other about a colour and nothing would say so.
   IT IS TOTAL AND A NaN GOES TO ZERO, which the clamp behind it states in its own words — a component is a
   cascade's number and may legitimately be out of gamut, so this is the answer and an assert is not. */
uint8_t raster_surface_quantize(double v);

/* HOW MANY BYTES `px` IS, WHICH IS THE ONE THING A CONSUMER OF THE WHOLE BITMAP NEEDS AND THE ONE THING THIS
   COMPONENT DID NOT STATE. A reader of a single pixel is served above and a reader of a HASH below; a reader
   of the RUN had only the three public fields and the arithmetic, so every such reader is a second copy of
   `raster_surface_init`'s allocation size — and the second copy is the one with no overflow refusal in front
   of it, safe only because a surface that exists was allocated by a line in another function. That is a
   property held by convention, so this is the assert that makes it hold by construction, and
   `raster_surface_checksum` reads its loop bound from here rather than deriving it again.

   THE ZERO IS TWO-SIDED AGAINST THE ALLOCATION, and that is what this entry buys beyond one multiply. The
   struct above states that a zero-area surface holds NULL rather than an empty allocation; this asserts it
   from both ends, so an extent of zero and an absent `px` are one fact rather than two that may drift. The
   NULL test `raster_surface_checksum` used to open with is DELETED by that assert rather than kept beside it:
   a bound of zero runs no loop, so there is nothing left for the test to protect.

   IT IS A LENGTH AND NOT A TERMINATOR, WHICH IS THE WHOLE POINT FOR ANY TRANSPORT. Non-premultiplied RGBA8
   contains 0x00 by construction — every fully transparent pixel is four of them, and every black channel is
   one — so a byte run of pixels has no spelling as a C string and its extent can be carried only as a number
   beside it. A consumer that recovers a length with `strlen` ends at the first transparent pixel.

   NAMED RESIDUAL — WHAT IS NOT COVERED: this states the extent of a surface's pixels and NOT a value that
   owns a copy of them. A surface is a local of whatever composed the display list and dies with it, so a
   caller that must hand the bytes to something outliving that pass has nothing here to hold them in; and no
   entry of the production ABI (`engine/host/qjs_abi.h`) carries bytes OUTWARD at all — every returning entry
   there answers a scalar or a NUL-terminated `const char *`.
   WHAT THE NEXT DIFF BUILDS: a record owning a copied pixel run with this length beside it, and the paired
   ABI entries that hand a host the pointer and that length as two first-class answers rather than one
   pointer a reader measures for itself. Both halves land together with the renderer binding that carries
   them, because the binding reads a C return as a number or as a NUL-terminated string and has no third arm.
   HOW ITS ABSENCE WOULD SHOW: a consumer outside this component that wants a rendered document's pixels can
   ask this codebase for their EXTENT and for no byte of them, so nothing anywhere renders an image of a
   document; the observation is that no host artifact and no popup surface presents one on any run.
   WHO MAY RETIRE IT, AND IT IS TWO ACTS RATHER THAN ONE. The next diff is a cross-boundary landing whose
   engine half is live only once the renderer artifact has been BUILT and then INSTALLED, and in this project
   the COORDINATOR is the actor for BOTH. They are separate acts and the gap between them is not small: an
   artifact can be built and never installed, so the installed one legitimately trails the tree by a hundred
   commits or more while every check in front of it passes. A lane may write that diff and may make neither
   act happen, so this residual is a REQUEST addressed to that actor and never work somebody is waiting on.

   AND A STAMP IS NOT EVIDENCE THAT THIS COMPONENT IS IN THE BINARY, WHICH IS THE DEFECT SHAPE THIS ROAD IS
   MOST EXPOSED TO. An artifact's stamp can name a revision, report a clean cone and be an ancestor of the
   tip — every artifact check this project prescribes passing — at a revision where this whole directory has
   NO FILES AT ALL, because the component is younger than the artifact. A driver that then asks the shipped
   binary about a surface reads a zero that means NOT COMPILED IN and is indistinguishable from the engine
   having answered nothing. So the observation that settles it is over the artifact's own FILE LIST at its
   stamp and never over the stamp, and a lane that cannot make that observation may not quote the binary about
   anything here.

   WHICH IS WHY THE FIXTURE ROW IS THE INSTRUMENT AND NOT SCAFFOLDING. Until an install lands, the only thing
   in this tree that can speak about this entry is `test_forced.c`'s own row, and its payload is CONSTANTS
   ONLY by construction: the dimensions are literals this file writes and every other number is derived from
   them, so nothing in it is viewport- or page-derived and nothing in it can become unknown and silently fail
   to be written. Its control is its own ABSENCE against an older artifact. */
size_t raster_surface_bytes(const RasterSurface *s);

/* A CHECKSUM OF THE WHOLE BITMAP, which is the one number a reftest oracle is actually made of: two documents
   render identically or they do not, and a comparison inside one engine needs no agreement with any other.
   FNV-1a over the bytes in row-major order — an established construction rather than a coined one, and one
   whose value is a function of the bytes alone, so it means the same thing in the native host and in the wasm
   one. A zero-area surface answers the empty FNV-1a basis, which is a value and not an absence. */
uint64_t raster_surface_checksum(const RasterSurface *s);

#endif /* ENGINE_HOST_BROWSER_CORE_GRAPHICS_RASTER_SURFACE_H */
