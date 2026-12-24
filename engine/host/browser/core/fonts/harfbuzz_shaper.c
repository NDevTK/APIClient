/* See harfbuzz_shaper.h. */
#include <limits.h>
#include <math.h>
#include <stdlib.h>

#include <harfbuzz/hb.h>
#include <harfbuzz/hb-icu.h>
#include <unicode/utf16.h>

#include "check.h"
#include "core/fonts/harfbuzz_shaper.h"
#include "core/fonts/open_type_metrics.h"
#include "core/image/image_host.h"
#include "core/intl/case_map.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* One HarfBuzz font per installed face, made immutable at init. A module static for installed_font.c's reason:
   the bytes are the binary's and no flow writes them; a shape takes a sub-font scaled to its run. */
static hb_font_t *g_fonts[INSTALLED_FONT_COUNT];
/* The shape's font funcs, made immutable at init: a sub-font answers every query through its parent except the
   horizontal advance (hbs_h_advance). */
static hb_font_funcs_t *g_funcs;

/* Blink's SkiaScalarToHarfBuzzPosition: 16.16 fixed point, clamped to int (base::ClampTo truncates). */
static int hbs_position(double px)
{
    double v = px * 65536.0;

    if (v >= (double)INT_MAX) return INT_MAX;
    return (int)v;
}

/* What hbs_h_advance scales a design-unit advance by: the size FreeType was set to, in 26.6 pixels. */
typedef struct {
    int32_t size_fdot6;
    float size;
    const uint8_t *pictures;   /* font_data_pictures's */
    size_t len;
    unsigned index;
} HbsAdvanceScale;

/* Blink's glyph advance on Linux: Skia's FreeType scaler sets the face to SkScalarToFDot6 of the text size
   (`(SkFDot6)(x * 64)`, truncated; SkFontHost_FreeType.cpp and SkFDot6.h at Chromium 155.0.8059.84's Skia
   29ed1e87a), and reads the unhinted advance FreeType leaves in `linearHoriAdvance`: the design advance times
   FT_DivFix(size, units_per_EM), in 16.16 pixels, each step rounded. That is the position HarfBuzz takes. */
static hb_position_t hbs_h_advance(hb_font_t *font, void *data, hb_codepoint_t glyph, void *user)
{
    const HbsAdvanceScale *k = data;
    hb_font_t *parent = hb_font_get_parent(font);
    int64_t units = hb_font_get_glyph_h_advance(parent, glyph), upem = hb_face_get_upem(hb_font_get_face(parent));
    int64_t x_scale = (((int64_t)k->size_fdot6 << 16) + upem / 2) / upem;   /* FT_DivFix */
    int64_t advance = (units * x_scale + 32) / 64;                          /* FT_MulDiv */
    float picture = -1;

    (void)user;
    if (k->pictures != NULL && k->size > 0) picture = image_host_glyph_advance(k->pictures, k->len, k->index, glyph, k->size);
    if (picture >= 0) return hbs_position(picture);
    DCHECK(units >= 0 && upem > 0, "a face's horizontal advance is negative, which 'hmtx' cannot state");
    return advance > INT_MAX ? INT_MAX : (hb_position_t)advance;
}

void harfbuzz_shaper_init(void)
{
    int f;

    if (g_fonts[0] != NULL) return;   /* a later runtime's declare column: the faces are the binary's */
    g_funcs = hb_font_funcs_create();
    hb_font_funcs_set_glyph_h_advance_func(g_funcs, hbs_h_advance, NULL, NULL);
    hb_font_funcs_make_immutable(g_funcs);
    CHECK(g_funcs != hb_font_funcs_get_empty(), "out of memory making HarfBuzz's shape font funcs");
    for (f = 0; f < INSTALLED_FONT_COUNT; f++) {
        g_fonts[f] = harfbuzz_shaper_font_new(installed_font_metrics((InstalledFont)f),
                                              installed_font_face_index((InstalledFont)f));
        CHECKF(g_fonts[f] != NULL, "HarfBuzz read installed font %s otherwise than its own parse did; the two readers of "
               "one face's bytes disagree", installed_font_family((InstalledFont)f));
    }
}

hb_font_t *harfbuzz_shaper_font_new(const OpenTypeMetrics *m, unsigned index)
{
    hb_blob_t *blob = hb_blob_create((const char *)m->sfnt, (unsigned)m->len, HB_MEMORY_MODE_READONLY, NULL, NULL);
    hb_face_t *face = hb_face_create(blob, index);
    hb_font_t *font = NULL;

    DCHECK(m->sfnt != NULL && m->len <= UINT_MAX, "a HarfBuzz font was asked for no face");
    hb_blob_destroy(blob);
    if (hb_face_get_glyph_count(face) == m->num_glyphs && hb_face_get_upem(face) == m->units_per_em) {
        font = hb_font_create(face);
        hb_font_make_immutable(font);
    }
    hb_face_destroy(face);
    return font;
}

hb_font_t *harfbuzz_shaper_installed_font(InstalledFont face)
{
    DCHECK((unsigned)face < (unsigned)INSTALLED_FONT_COUNT && g_fonts[face] != NULL,
           "a HarfBuzz font was asked for no installed face, or before harfbuzz_shaper_init");
    return g_fonts[face];
}

/* The run's characters case-mapped, each to one cluster, between their own context. */
static void hbs_add_mapped(hb_buffer_t *buf, const HarfBuzzShapeRequest *r, const uint32_t *text, size_t text_len,
                           size_t start, size_t len)
{
    size_t i, k, n;

    hb_buffer_add_utf32(buf, text, (int)text_len, (unsigned)start, 0);
    for (i = start; i < start + len; i++) {
        uint16_t u[2];
        CaseMapChar *c;
        size_t units = 0;

        U16_APPEND_UNSAFE(u, units, text[i]);
        n = case_map_apply(r->map == SMALL_CAPS_TO_UPPER ? CASE_MAP_UPPER : CASE_MAP_LOWER, r->case_locale, u, units,
                           false, &c);
        for (k = 0; k < n; k++) hb_buffer_add(buf, c[k].cp, (unsigned)i);
        free(c);
    }
    hb_buffer_add_utf32(buf, text, (int)text_len, (unsigned)(start + len), 0);
}

size_t harfbuzz_shaper_shape(const HarfBuzzShapeRequest *r, const uint32_t *text, size_t text_len, size_t start,
                             size_t len, HarfBuzzGlyph **out)
{
    hb_buffer_t *buf;
    hb_font_t *font;
    const hb_glyph_info_t *info;
    const hb_glyph_position_t *pos;
    unsigned n, i;
    HarfBuzzGlyph *g;
    int scale;
    HbsAdvanceScale advance_scale;

    DCHECK(r != NULL && text != NULL && out != NULL, "a shape was asked with no request, text or answer");
    DCHECKF(len > 0 && start + len <= text_len && text_len <= UINT_MAX,
            "a shape of [%zu, %zu) was asked over a text of %zu code points", start, start + len, text_len);
    DCHECK(r->font_size_px >= 0.0 && isfinite(r->font_size_px),
           "a shape was asked at a font size that is not a finite non-negative length; a used `font-size` is one");
    for (i = 0; i < text_len; i++)
        DCHECKF(text[i] <= 0x10FFFF && !(text[i] >= 0xD800 && text[i] <= 0xDFFF),
                "code point %u of a shaped text is U+%04X, not a Unicode scalar value", i, (unsigned)text[i]);
    scale = hbs_position(r->font_size_px);
    advance_scale.size = (float)r->font_size_px;
    advance_scale.size_fdot6 = (int32_t)(advance_scale.size * 64.0f);
    advance_scale.pictures = font_data_pictures(r->face, &advance_scale.len, &advance_scale.index);
    font = hb_font_create_sub_font(font_data_harfbuzz(r->face));
    hb_font_set_scale(font, scale, scale);
    hb_font_set_funcs(font, g_funcs, &advance_scale, NULL);
    buf = hb_buffer_create();
    if (r->map == SMALL_CAPS_KEEP_CASE) hb_buffer_add_utf32(buf, text, (int)text_len, (unsigned)start, (int)len);
    else hbs_add_mapped(buf, r, text, text_len, start, len);
    hb_buffer_set_script(buf, hb_icu_script_to_script(r->script));
    hb_buffer_set_direction(buf, r->rtl ? HB_DIRECTION_RTL : HB_DIRECTION_LTR);
    /* One fixed language, so every host shapes alike; the header's residual names the content language. */
    hb_buffer_set_language(buf, hb_language_from_string("en-us", -1));
    hb_shape(font, buf, r->features, r->feature_count);
    CHECK(hb_buffer_allocation_successful(buf), "out of memory shaping one run of text with HarfBuzz");
    if (r->rtl) hb_buffer_reverse(buf);
    info = hb_buffer_get_glyph_infos(buf, &n);
    pos = hb_buffer_get_glyph_positions(buf, NULL);
    DCHECK(n > 0, "HarfBuzz shaped a non-empty run into no glyphs; every code point keeps at least one");
    g = lexbor_malloc(n * sizeof *g);
    CHECK(g != NULL, "out of memory holding one shaped run's glyphs");
    for (i = 0; i < n; i++) {
        DCHECKF(info[i].codepoint < 0x10000 && info[i].cluster >= start && info[i].cluster < start + len &&
                    (i == 0 || info[i].cluster >= info[i - 1].cluster),
                "HarfBuzz answered glyph %u as id %u in cluster %u of a run [%zu, %zu); a glyph id is 16-bit and "
                "logical-order clusters lie in the run and ascend", i, info[i].codepoint, info[i].cluster, start,
                start + len);
        g[i].glyph = (uint16_t)info[i].codepoint;
        g[i].cluster = info[i].cluster;
        g[i].unsafe_to_break = (hb_glyph_info_get_glyph_flags(&info[i]) & HB_GLYPH_FLAG_UNSAFE_TO_BREAK) != 0;
        g[i].x_advance = pos[i].x_advance;
        g[i].x_offset = pos[i].x_offset;
        g[i].y_offset = pos[i].y_offset;
    }
    hb_buffer_destroy(buf);
    hb_font_destroy(font);
    *out = g;
    return n;
}
