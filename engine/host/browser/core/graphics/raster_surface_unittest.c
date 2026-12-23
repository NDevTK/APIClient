#include <string.h>

#include "core/graphics/raster_surface.h"

#include "check.h"
#include "test_forced_selftest.h"

/* ------------------------------------------------------------------------------------------------------- *
 * core/graphics/raster_surface.h's BYTE EXTENT, and the one observation that says what the production ABI
 * cannot carry. Everything above this line is about COVERAGE and about a CHECKSUM; this is about the RUN of
 * bytes itself, which is what a rendered preview of a document is made of and what no host has ever been
 * handed.
 *
 * IT IS A SEPARATE FUNCTION FROM `raster_selftest` DELIBERATELY, on this file's own convention that a
 * statement about a different question gets a caller of its own: the fill's rows are about a rasterizer and
 * these are about an interface decision, so a lane widening either does not have to read the other.
 *
 * WHAT MAKES EVERY NUMBER BELOW DERIVABLE IS THAT NOTHING IS PAINTED. A fresh surface is transparent black,
 * which core/graphics/raster_surface.h fixes as all four components zero, so a surface this function never
 * fills holds `4 * width * height` bytes of which EVERY ONE is 0x00 — a fact about the initial bitmap and
 * not about anything the rasterizer computed. That is also exactly why it is the right operand for the
 * transport claim: the first byte is already the byte a NUL-terminated reader stops at.
 * ------------------------------------------------------------------------------------------------------- */
static void raster_bytes_selftest(void)
{
    RasterSurface s;
    RasterSurface zero_w, zero_h;
    RasterPath p;
    RasterEdges e;
    RasterPaint paint;
    size_t n, i, nul_run, painted_nuls;
    uint64_t sum_before, sum_after;

    /* 1. THE EXTENT IS THE AREA IN PIXELS TIMES FOUR, and the point of asserting it here is that this file
       derives the number from the two dimensions it PASSED IN while the component derives it from the two it
       STORED. A single statement of the arithmetic cannot be held to itself; two roads to it can. */
    raster_surface_init(&s, 7, 5);
    n = raster_surface_bytes(&s);
    CHECKF(n == (size_t)7 * (size_t)5 * 4,
           "a 7x5 surface reports %zu byte(s) of pixels where four bytes per pixel over its own area is 140. "
           "The dimensions were handed to raster_surface_init by this line, so a disagreement is the "
           "component and this file reading one allocation two ways",
           n);

    /* 2. AND IT AGREES WITH THE ONE-PIXEL READER, which is the other accessor this component already had.
       `raster_surface_get` indexes `(y * width + x) * 4` and is bounds-asserted, so walking every coordinate
       it admits reaches each byte exactly once — and the count of those bytes is the extent or the two
       accessors disagree about how large the same bitmap is. THE TWO ROADS ARE THE ASSERTION: nothing here
       re-derives the product a third time. */
    CHECKF(n == (size_t)s.width * (size_t)s.height * 4,
           "the extent (%zu) and the coordinate space raster_surface_get admits (%d x %d) describe different "
           "bitmaps — the per-pixel reader would then be addressable outside the run a bulk reader is given, "
           "which is the shape a transport turns into a read past the end",
           n, s.width, s.height);

    /* 3. A ZERO-AREA SURFACE IS ZERO BYTES AND NO ALLOCATION, ASKED FROM BOTH SIDES. Either dimension may be
       zero and HTML admits both, so the two are exercised separately rather than one standing in for the
       pair — a component that special-cased only a zero WIDTH would pass a test that only offered one. */
    raster_surface_init(&zero_w, 0, 5);
    raster_surface_init(&zero_h, 7, 0);
    CHECKF(raster_surface_bytes(&zero_w) == 0 && zero_w.px == NULL &&
           raster_surface_bytes(&zero_h) == 0 && zero_h.px == NULL,
           "a zero-area surface reports %zu and %zu byte(s) of pixels. The struct's own declaration makes an "
           "empty bitmap hold NULL rather than an empty allocation, so an extent and an allocation that "
           "disagree here are two names for one state drifting apart",
           raster_surface_bytes(&zero_w), raster_surface_bytes(&zero_h));
    raster_surface_free(&zero_w);
    raster_surface_free(&zero_h);

    /* 4. THE TRANSPORT OBSERVATION, WHICH IS THE ONE THIS BLOCK EXISTS FOR AND IS NOT ABOUT THE RASTERIZER.
       A fresh surface is transparent black, so every one of its bytes is 0x00 and the run a NUL-terminated
       reader would accept is EMPTY. This is not a statement about a bug in some other file: it is the
       measurement that says an interface returning a `const char *` cannot carry this value at all, and it
       is derivable from the initial bitmap rather than from anything composited. */
    nul_run = 0;
    while (nul_run < n && s.px[nul_run] != 0) nul_run++;
    CHECKF(nul_run == 0 && n == 140,
           "a transparent-black 7x5 surface offers %zu byte(s) before its first 0x00, of %zu it holds. Zero "
           "of 140 is the whole claim: the pixels of an unpainted bitmap are 0x00 by construction, so a "
           "reader that recovers a length by scanning to a terminator is handed NOTHING for a bitmap that "
           "exists — which is why an extent has to travel as a number beside the bytes",
           nul_run, n);

    /* 5. AND IT IS NOT AN ARTIFACT OF THE BITMAP BEING EMPTY, which is the objection the row above invites.
       An opaque fill over part of the surface leaves the UNCOVERED pixels transparent black and puts a 0x00
       in the green and blue channel of every covered one, so the interior byte count is unchanged and the
       run before the first terminator is still short of the whole. A painted document carries MORE zero
       bytes than a blank one, not fewer. */
    raster_path_init(&p);
    raster_path_rect(&p, 2.0, 1.0, 3.0, 3.0);
    raster_edges_init(&e);
    raster_path_flatten(&p, RASTER_FLATTEN_TOLERANCE_PX, &e);
    sum_before = raster_surface_checksum(&s);
    raster_paint_init(&paint, &s, 1.0, 0.0, 0.0, 1.0);   /* opaque red: green and blue quantize to 0 */
    raster_fill(&e, RASTER_FILL_NONZERO, 0, 0, s.width, s.height, raster_paint_span, &paint);
    sum_after = raster_surface_checksum(&s);
    raster_edges_free(&e);
    raster_path_free(&p);
    CHECKF(sum_before != sum_after,
           "compositing an opaque red rectangle over a transparent-black surface left its bytes unchanged "
           "(%llu twice) — every number below is about a bitmap that was painted, so a checksum that did not "
           "move means this block is measuring the initial allocation and reporting it as ink",
           (unsigned long long)sum_after);
    painted_nuls = 0;
    for (i = 0; i < n; i++) if (s.px[i] == 0) painted_nuls++;
    CHECKF(painted_nuls >= 2 * (size_t)3 * (size_t)3 && painted_nuls < n,
           "%zu of a painted surface's %zu bytes are 0x00. The rectangle covers nine pixels and opaque red "
           "quantizes to (255, 0, 0, 255), so its green and blue channels alone are eighteen of them and the "
           "opaque alpha of every covered pixel is not — a count at either extreme is a fill that reached no "
           "pixel or a colour whose components are all zero",
           painted_nuls, n);

    /* 6. THE EXTENT IS UNMOVED BY THE PAINT, which is the property that lets a transport state a length once
       for a surface rather than re-asking after every mark. It is an allocation's size and not a watermark. */
    CHECKF(raster_surface_bytes(&s) == n,
           "a surface's byte extent moved from %zu to %zu across a composite. The run is the allocation and "
           "compositing does not resize it, so an extent that tracks the ink is a length a reader would have "
           "to re-ask for between two marks",
           n, raster_surface_bytes(&s));

    /* THE ROW. `nul` is the observation in item 4 restated as something a reader can compare across two
       artifacts; `zeros` is item 5's. NEITHER IS A NUMBER THIS FILE PINS ELSEWHERE — what is asserted is
       above, and the row exists so that a change to the quantization, to the initial bitmap or to the fill
       is visible as a MOVE rather than as a verdict. ON AN ARTIFACT BUILT BEFORE THIS BLOCK EXISTED THE ROW
       IS ABSENT ENTIRELY — a grep for `@RASTER bytes` answers 0 rather than a row of zeros, which is this
       row's own control and is the same one `@RASTER circle` above carries.
       EVERY FIELD IS A CONSTANT OR DERIVED FROM ONE, WHICH IS WHAT MAKES THE ROW ABLE TO SPEAK AT ALL. The
       dimensions are literals this function writes and the rest are computed from them, so no field is
       viewport- or page-derived and none can become unknown — a witness whose payload an engine can make
       concolic is one that is never emitted, and its silence then reads as the arm not having run. It is
       also, until an artifact carrying this component is installed, the ONLY instrument in this tree that
       can say anything about the entry above: a binary built before core/graphics existed answers a zero
       that means NOT COMPILED IN, which no driver can tell from an engine that read nothing. */
    printf("@RASTER bytes w=%d h=%d extent=%zu nul=%zu zeros=%zu sum=%llu\n",
           s.width, s.height, n, nul_run, painted_nuls, (unsigned long long)sum_after);
    /* A shape of more rows than a fill accumulates at once has the ink it has cut into regions of a few rows. */
    {
        RasterSurface once, cut;
        RasterPath tall;
        RasterEdges te;

        raster_surface_init(&once, 300, 700);
        raster_surface_init(&cut, 300, 700);
        raster_path_init(&tall);
        raster_path_move_to(&tall, 3.3, 1.7);
        raster_path_line_to(&tall, 297.1, 340.2);
        raster_path_line_to(&tall, 11.9, 698.6);
        raster_path_line_to(&tall, 140.5, 351.4);
        raster_edges_init(&te);
        raster_path_flatten(&tall, RASTER_FLATTEN_TOLERANCE_PX, &te);
        raster_paint_init(&paint, &once, 0.2, 0.4, 0.6, 1.0);
        raster_fill(&te, RASTER_FILL_NONZERO, 0, 0, 300, 700, raster_paint_span, &paint);
        raster_paint_init(&paint, &cut, 0.2, 0.4, 0.6, 1.0);
        for (int y = 0; y < 700; y += 7) raster_fill(&te, RASTER_FILL_NONZERO, 0, y, 300, 7, raster_paint_span, &paint);
        CHECK(raster_surface_checksum(&once) == raster_surface_checksum(&cut),
              "a tall fill has other ink than the same fill cut into regions");
        raster_edges_free(&te);
        raster_path_free(&tall);
        raster_surface_free(&once);
        raster_surface_free(&cut);
    }
    /* Opaque ink keeps nothing of a translucent backdrop, and a coverage just below one composites to the same
       bytes by the arithmetic of the pixels it keeps. */
    {
        uint8_t whole[4], almost[4];

        raster_paint_init(&paint, &s, 0.2, 0.4, 0.6, 0.5);
        raster_paint_span(&paint, 4, 0, 2, 1.0);
        raster_paint_init(&paint, &s, 0.12, 0.52, 0.92, 1.0);
        raster_paint_span(&paint, 4, 0, 1, 1.0);
        raster_paint_span(&paint, 4, 1, 1, 1.0 - 1e-9);
        raster_surface_get(&s, 0, 4, whole);
        raster_surface_get(&s, 1, 4, almost);
        CHECKF(memcmp(whole, almost, 4) == 0 && whole[0] == 31 && whole[1] == 133 && whole[2] == 235 &&
                   whole[3] == 255,
               "an opaque span stored (%d, %d, %d, %d) and one of almost full coverage (%d, %d, %d, %d)",
               whole[0], whole[1], whole[2], whole[3], almost[0], almost[1], almost[2], almost[3]);
    }
    raster_surface_free(&s);
}

TF_SELFTEST(raster_bytes_selftest);
