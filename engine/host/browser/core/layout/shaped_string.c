/* See core/layout/shaped_string.h. */
#include <math.h>
#include <stdlib.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_font_selector.h"
#include "core/fonts/font_features.h"
#include "core/fonts/font_matching.h"
#include "core/fonts/harfbuzz_shaper.h"
#include "core/layout/shaped_string.h"
#include <lexbor/core/base.h>

void shaped_string(lxb_dom_element_t *style, const uint32_t *cps, size_t n, ShapedString *out)
{
    const bool rtl = css_computed_keyword_is(style, "direction", CSS_KEYWORD_RTL);
    const CssPx size = css_font_size_px(style);
    hb_feature_t *features;
    HarfBuzzShapeRequest q = { .font_size_px = size.px, .script = USCRIPT_COMMON, .rtl = rtl, .map = SMALL_CAPS_KEEP_CASE,
                               .case_locale = "" };
    FontFallbackList faces;
    double pen = 0.0, raw = 0.0;
    size_t i, j, runs = 0;

    DCHECK(style != NULL && out != NULL && (cps != NULL || n == 0), "a string was shaped with no style or nowhere");
    *out = (ShapedString){ .width = css_px(0.0) };
    if (n == 0 || size.px == 0.0) return;
    q.features = features = font_features_of(style, CSS_KEYWORD_NORMAL, &q.feature_count);
    css_font_fallback_list(style, &faces);
    for (i = 0; i < n; i = j) {
        /* The runs of one face, laid from the left: in the string's order, or from its end where it is right to left. */
        size_t at = rtl ? n - 1 - i : i, lo = at, hi = at + 1, k, m;
        FontSynthesis synthesis;
        FontId face = font_matching_font_for_character(&faces, cps[at], &synthesis);
        HarfBuzzGlyph *g;
        ShapedStringGlyph *grown;
        double start = pen;

        for (j = i + 1; j < n; j++) {
            FontSynthesis b;
            size_t next = rtl ? n - 1 - j : j;

            if (font_matching_font_for_character(&faces, cps[next], &b) != face || !font_synthesis_same(b, synthesis)) break;
            if (rtl) lo = next;
            else hi = next + 1;
        }
        q.face = face;
        m = harfbuzz_shaper_shape(&q, cps, n, lo, hi - lo, &g);
        grown = lexbor_realloc(out->v, (out->n + m) * sizeof *grown);
        CHECK(grown != NULL || out->n + m == 0, "out of memory shaping a string a line is marked with");
        out->v = grown;
        /* The shaper's glyphs are in logical order. */
        for (k = 0; k < m; k++) {
            const HarfBuzzGlyph *h = &g[rtl ? m - 1 - k : k];

            out->v[out->n++] = (ShapedStringGlyph){ h->glyph, face, synthesis, pen + h->x_offset / 65536.0,
                                                    h->y_offset / 65536.0 };
            pen += h->x_advance / 65536.0;
        }
        raw += pen - start;
        pen = start + ceil((pen - start) * 64.0) / 64.0;
        runs++;
        free(g);
    }
    font_fallback_list_free(&faces);
    lexbor_free(features);
    /* Each run's snap rounds up by less than 1/64 px. */
    out->width = css_px_atom_enclosed("Blink ShapeResult::SnappedWidth of each run", css_px_scale(size, raw / size.px), 0.0,
                                      (double)runs / 64.0, pen);
}

static bool ss_first_font_has(lxb_dom_element_t *style, uint32_t cp)
{
    FontFallbackList faces;
    bool has;

    css_font_fallback_list(style, &faces);
    has = open_type_metrics_covers(font_data_metrics(font_matching_first_available(&faces)), cp);
    font_fallback_list_free(&faces);
    return has;
}

void shaped_string_hyphen(lxb_dom_element_t *style, ShapedString *out)
{
    const uint32_t cp = ss_first_font_has(style, 0x2010) ? 0x2010 : 0x002D;

    shaped_string(style, &cp, 1, out);
}

void shaped_string_ellipsis(lxb_dom_element_t *style, ShapedString *out)
{
    static const uint32_t ELLIPSIS[] = { 0x2026 }, STOPS[] = { 0x2E, 0x2E, 0x2E };
    const bool has = ss_first_font_has(style, 0x2026);

    shaped_string(style, has ? ELLIPSIS : STOPS, has ? 1 : 3, out);
}
