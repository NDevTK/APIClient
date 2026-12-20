#include "core/graphics/raster_stroke.h"

#include "check.h"
#include "core/graphics/raster_surface.h"
#include "core/graphics/rasterizer.h"
#include "test_forced_selftest.h"

/* SVG 2 §13.5.7 "Computing the shape of the stroke": each path of paint2-chrome/stroke.html (lane scratchpad),
   stroked black over white at one device pixel per user unit. Chrome for Testing 155.0.8059.84 gives every sample
   (headless, 400x300, device scale 1); each is at least a pixel from an edge, so anti-aliasing does not decide it. */
static void raster_stroke_selftest(void)
{
    static const double ID[6] = { 1, 0, 0, 1, 0, 0 };
    static const double DASH[2] = { 20, 10 }, DOTS[2] = { 0, 16 };
    static const struct {
        int x, y, ink;
        const char *why;
    } SAMPLE[] = {
        { 124, 16, 1, "§13.5.5: a right-angle miter join does not fill its corner" },
        { 194, 16, 0, "§13.5.5: a round join reaches past half the width from its vertex" },
        { 193, 17, 1, "§13.5.5: a round join does not fill its sector" },
        { 274, 16, 0, "§13.5.5: a bevel join fills past its triangle" },
        { 136, 20, 1, "§13.5.4: a round cap is not a half circle past the start" },
        { 17, 20, 0, "§13.5.4: a butt cap extends past the start" },
        { 216, 18, 1, "§13.5.4: a square cap does not extend half the width" },
        { 297, 17, 1, "§9.3.4: a closepath does not join its last segment to its first" },
        { 340, 50, 0, "a closed subpath's stroke fills its interior" },
        { 70, 90, 1, "a quadratic curve's stroke is not on the curve" },
        { 70, 84, 0, "a quadratic curve's stroke is wider than its width" },
        { 160, 130, 1, "§13.5.6: the first dash is not painted" },
        { 175, 130, 0, "§13.5.6: the first gap is painted" },
        { 337, 180, 1, "§13.5.4: a zero-length subpath under a round cap is not a circle" },
        { 338, 188, 0, "§13.5.4: a zero-length subpath's circle is larger than the width" },
        { 272, 185, 0, "§13.5.5: a miter past stroke-miterlimit is not a bevel" },
        { 272, 235, 1, "§13.5.5: a miter within stroke-miterlimit is not drawn" },
        { 338, 222, 1, "§13.5.4: a zero-length subpath under a square cap is not a square" },
        { 150, 280, 1, "§13.5.6: a zero-length dash under a round cap is not a dot" },
        { 158, 280, 0, "§13.5.6: a gap between zero-length dashes is painted" },
        { 166, 280, 1, "§13.5.6: the second zero-length dash is not a dot" },
        { 120, 250, 1, "a cubic curve's stroke is not on the curve" },
    };
    RasterSurface s;
    RasterPath p;
    RasterEdges e;
    RasterPaint paint;

    raster_surface_init(&s, 400, 300);
    raster_path_init(&p);
    raster_path_rect(&p, 0, 0, 400, 300);
    raster_edges_init(&e);
    raster_path_flatten(&p, RASTER_FLATTEN_TOLERANCE_PX, &e);
    raster_paint_init(&paint, &s, 1, 1, 1, 1);
    raster_fill(&e, RASTER_FILL_NONZERO, 0, 0, 400, 300, raster_paint_span, &paint);
    raster_edges_free(&e);
    raster_path_free(&p);
#define TF_STROKE(build, w, cap, join, ml, dash, dn)                                                               \
    do {                                                                                                         \
        RasterStroke st = { (w), (cap), (join), (ml), (dash), (dn), 0 };                                         \
        raster_path_init(&p);                                                                                    \
        build;                                                                                                   \
        raster_edges_init(&e);                                                                                   \
        raster_path_stroke(&p, ID, &st, RASTER_FLATTEN_TOLERANCE_PX, &e);                                        \
        raster_paint_init(&paint, &s, 0, 0, 0, 1);                                                               \
        raster_fill(&e, RASTER_FILL_NONZERO, 0, 0, 400, 300, raster_paint_span, &paint);                               \
        raster_edges_free(&e);                                                                                   \
        raster_path_free(&p);                                                                                    \
    } while (0)
    TF_STROKE((raster_path_move_to(&p, 20, 20), raster_path_line_to(&p, 120, 20), raster_path_line_to(&p, 120, 80)),
              10, RASTER_LINE_CAP_BUTT, RASTER_LINE_JOIN_MITER, 4, NULL, 0);
    TF_STROKE((raster_path_move_to(&p, 140, 20), raster_path_line_to(&p, 190, 20), raster_path_line_to(&p, 190, 80)),
              10, RASTER_LINE_CAP_ROUND, RASTER_LINE_JOIN_ROUND, 4, NULL, 0);
    TF_STROKE((raster_path_move_to(&p, 220, 20), raster_path_line_to(&p, 270, 20), raster_path_line_to(&p, 270, 80)),
              10, RASTER_LINE_CAP_SQUARE, RASTER_LINE_JOIN_BEVEL, 4, NULL, 0);
    TF_STROKE((raster_path_move_to(&p, 300, 20), raster_path_line_to(&p, 380, 20), raster_path_line_to(&p, 380, 80),
               raster_path_line_to(&p, 300, 80), raster_path_close_path(&p)),
              8, RASTER_LINE_CAP_BUTT, RASTER_LINE_JOIN_MITER, 4, NULL, 0);
    TF_STROKE((raster_path_move_to(&p, 20, 120), raster_path_quadratic_curve_to(&p, 70, 60, 120, 120)),
              6, RASTER_LINE_CAP_ROUND, RASTER_LINE_JOIN_MITER, 4, NULL, 0);
    TF_STROKE((raster_path_move_to(&p, 150, 130), raster_path_line_to(&p, 380, 130)),
              6, RASTER_LINE_CAP_BUTT, RASTER_LINE_JOIN_MITER, 4, DASH, 2);
    TF_STROKE((raster_path_move_to(&p, 330, 180), raster_path_close_path(&p)),
              20, RASTER_LINE_CAP_ROUND, RASTER_LINE_JOIN_MITER, 4, NULL, 0);
    TF_STROKE((raster_path_move_to(&p, 200, 170), raster_path_line_to(&p, 260, 185), raster_path_line_to(&p, 200, 200)),
              10, RASTER_LINE_CAP_BUTT, RASTER_LINE_JOIN_MITER, 4, NULL, 0);
    TF_STROKE((raster_path_move_to(&p, 200, 220), raster_path_line_to(&p, 260, 235), raster_path_line_to(&p, 200, 250)),
              10, RASTER_LINE_CAP_BUTT, RASTER_LINE_JOIN_MITER, 10, NULL, 0);
    TF_STROKE((raster_path_move_to(&p, 20, 200), raster_path_bezier_curve_to(&p, 20, 280, 120, 160, 120, 260)),
              4, RASTER_LINE_CAP_BUTT, RASTER_LINE_JOIN_MITER, 4, NULL, 0);
    TF_STROKE((raster_path_move_to(&p, 330, 230), raster_path_close_path(&p)),
              20, RASTER_LINE_CAP_SQUARE, RASTER_LINE_JOIN_MITER, 4, NULL, 0);
    TF_STROKE((raster_path_move_to(&p, 150, 280), raster_path_line_to(&p, 380, 280)),
              8, RASTER_LINE_CAP_ROUND, RASTER_LINE_JOIN_MITER, 4, DOTS, 2);
#undef TF_STROKE
    for (size_t i = 0; i < COUNTOF(SAMPLE); i++) {
        uint8_t got[4];
        int want = SAMPLE[i].ink ? 0 : 255;

        raster_surface_get(&s, SAMPLE[i].x, SAMPLE[i].y, got);
        printf("@STROKE {\"x\":%d,\"y\":%d,\"got\":%u,\"want\":%d}\n", SAMPLE[i].x, SAMPLE[i].y, got[0], want);
        CHECKF(abs((int)got[0] - want) <= 8 && got[3] == 255, "pixel (%d, %d) is %u where Chrome paints %d: %s",
               SAMPLE[i].x, SAMPLE[i].y, got[0], want, SAMPLE[i].why);
    }
    raster_surface_free(&s);
}

TF_SELFTEST(raster_stroke_selftest);
