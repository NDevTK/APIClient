/* See glyph_outline.h. */
#include <math.h>

#include "check.h"
#include "core/fonts/glyph_outline.h"

/* `budget` is HarfBuzz's live work budget for the draw, which HarfBuzz otherwise sets to a finite default
   (HB_BUDGET_GLYPH) and stops at; this engine bounds no decode, so it is HB_BUDGET_UNLIMITED. */
typedef struct {
    RasterPath *out;
    double origin_x, origin_y, scale;
    int64_t budget;
} GlyphOutlineSink;

static double go_x(const GlyphOutlineSink *s, float x) { return s->origin_x + (double)x * s->scale; }
static double go_y(const GlyphOutlineSink *s, float y) { return s->origin_y - (double)y * s->scale; }

static void go_move_to(hb_draw_funcs_t *f, void *data, hb_draw_state_t *st, float x, float y, void *u)
{
    const GlyphOutlineSink *s = data;

    (void)f; (void)st; (void)u;
    raster_path_move_to(s->out, go_x(s, x), go_y(s, y));
}

static void go_line_to(hb_draw_funcs_t *f, void *data, hb_draw_state_t *st, float x, float y, void *u)
{
    const GlyphOutlineSink *s = data;

    (void)f; (void)st; (void)u;
    raster_path_line_to(s->out, go_x(s, x), go_y(s, y));
}

static void go_quadratic_to(hb_draw_funcs_t *f, void *data, hb_draw_state_t *st, float cx, float cy, float x,
                            float y, void *u)
{
    const GlyphOutlineSink *s = data;

    (void)f; (void)st; (void)u;
    raster_path_quadratic_curve_to(s->out, go_x(s, cx), go_y(s, cy), go_x(s, x), go_y(s, y));
}

static void go_cubic_to(hb_draw_funcs_t *f, void *data, hb_draw_state_t *st, float c1x, float c1y, float c2x,
                        float c2y, float x, float y, void *u)
{
    const GlyphOutlineSink *s = data;

    (void)f; (void)st; (void)u;
    raster_path_bezier_curve_to(s->out, go_x(s, c1x), go_y(s, c1y), go_x(s, c2x), go_y(s, c2y), go_x(s, x),
                                go_y(s, y));
}

static void go_close_path(hb_draw_funcs_t *f, void *data, hb_draw_state_t *st, void *u)
{
    const GlyphOutlineSink *s = data;

    (void)f; (void)st; (void)u;
    raster_path_close_path(s->out);
}

static int64_t *go_budget_remaining(hb_draw_funcs_t *f, void *data, void *u)
{
    GlyphOutlineSink *s = data;

    (void)f; (void)u;
    return &s->budget;
}

/* The callbacks hold no state of their own, so one immutable table serves every draw; HarfBuzz's static
   lazy initialization is not used because the wasm64 instance is built with HB_NO_MT. Made once per process at
   init, before any flow runs, and never freed, as the installed faces' HarfBuzz fonts are. */
static hb_draw_funcs_t *g_funcs;

void glyph_outline_init(void)
{
    if (g_funcs != NULL) return;   /* a later runtime's declare column: the table is the process's */
    g_funcs = hb_draw_funcs_create();
    hb_draw_funcs_set_move_to_func(g_funcs, go_move_to, NULL, NULL);
    hb_draw_funcs_set_line_to_func(g_funcs, go_line_to, NULL, NULL);
    hb_draw_funcs_set_quadratic_to_func(g_funcs, go_quadratic_to, NULL, NULL);
    hb_draw_funcs_set_cubic_to_func(g_funcs, go_cubic_to, NULL, NULL);
    hb_draw_funcs_set_close_path_func(g_funcs, go_close_path, NULL, NULL);
    hb_draw_funcs_set_get_budget_remaining_func(g_funcs, go_budget_remaining, NULL, NULL);
    hb_draw_funcs_make_immutable(g_funcs);
    CHECK(g_funcs != hb_draw_funcs_get_empty(), "out of memory making HarfBuzz's draw callback table");
}

static hb_draw_funcs_t *glyph_outline_funcs(void)
{
    DCHECK(g_funcs != NULL, "a glyph outline was drawn before glyph_outline_init made the draw callback table");
    return g_funcs;
}

bool glyph_outline_append(hb_font_t *font, uint16_t glyph, double origin_x, double origin_y, double scale,
                          double embolden_px, double slant, RasterPath *out)
{
    GlyphOutlineSink sink = { out, origin_x, origin_y, scale, HB_BUDGET_UNLIMITED };
    hb_font_t *styled;
    bool drawn;
    int xs, ys;

    DCHECK(font != NULL && out != NULL, "a glyph outline was asked of no font or into no path");
    hb_font_get_scale(font, &xs, &ys);
    DCHECKF(xs == ys && (unsigned)xs == hb_face_get_upem(hb_font_get_face(font)),
            "a glyph outline was drawn from a font scaled to %d x %d where its face has %u units per em; the "
            "outline's scale argument converts design units, so the font must be at its default scale",
            xs, ys, hb_face_get_upem(hb_font_get_face(font)));
    DCHECKF(isfinite(origin_x) && isfinite(origin_y) && isfinite(scale) && scale > 0.0,
            "a glyph outline was placed at (%g, %g) at %g device pixels per design unit; the placement is "
            "finite and the scale positive, and the path builders drop a non-finite coordinate silently",
            origin_x, origin_y, scale);
    DCHECKF(embolden_px >= 0.0 && isfinite(embolden_px), "a glyph outline was emboldened by %g pixels",
            embolden_px);
    if (embolden_px == 0.0 && slant == 0.0) return hb_font_draw_glyph_or_fail(font, glyph, glyph_outline_funcs(), &sink) != 0;
    /* A sub-font at the same default scale, so the strength is in design units (HarfBuzz rounds it to one). */
    styled = hb_font_create_sub_font(font);
    CHECK(styled != hb_font_get_empty(), "out of memory making a synthetic HarfBuzz font");
    if (embolden_px != 0.0)
        hb_font_set_synthetic_bold(styled, (float)(embolden_px / scale / xs), (float)(embolden_px / scale / ys), false);
    if (slant != 0.0) hb_font_set_synthetic_slant(styled, (float)slant);
    drawn = hb_font_draw_glyph_or_fail(styled, glyph, glyph_outline_funcs(), &sink) != 0;
    hb_font_destroy(styled);
    return drawn;
}
