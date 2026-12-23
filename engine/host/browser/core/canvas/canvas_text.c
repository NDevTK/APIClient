/* A canvas's font and text preparation — see canvas_text.h. */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include <unicode/ubidi.h>
#include <unicode/uchar.h>

#include "check.h"
#include "core/canvas/canvas_text.h"
#include "core/css/css_filter.h"
#include "core/css/css_shorthand.h"
#include "core/css/css_font_family.h"
#include "core/css/css_font_selector.h"
#include "core/css/css_font_shorthand.h"
#include "core/css/css_length.h"
#include "core/css/font_metrics.h"
#include "core/css/font_size_functions.h"
#include "core/dom/node.h"
#include "core/fonts/font_matching.h"
#include "core/fonts/harfbuzz_shaper.h"
#include "core/fonts/open_type_metrics.h"
#include "core/fonts/run_segmenter.h"
#include "core/graphics/affine.h"
#include "core/timing/thread_work.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

struct CanvasTextGlyph {
    FontId face;
    uint16_t      glyph;
    FontSynthesis synthesis;
    double        x, y;   /* the pen position, y down */
};

/* ---- the font ---------------------------------------------------------------------------------------------- */

/* The font-relative lengths of a `font` value are the canvas element's own font's. */
typedef struct {
    JSContext *realm;
    CssPx      em;
    double     size;      /* a filter's: the context's own font size */
    bool       relative;  /* the size was read of `em` */
    bool       monospace; /* the family list is `monospace` alone */
} CanvasFontBase;

static CssPx cf_metric(void *ctx, CssFontMetric which)
{
    CanvasFontBase *b = ctx;
    CssPx em = b->em;

    b->relative |= which != CSS_FONT_METRIC_REM;

    switch (which) {
    case CSS_FONT_METRIC_REM: return css_default_font_size(b->realm);
    case CSS_FONT_METRIC_EX:
    case CSS_FONT_METRIC_REX: return css_px_scale(em, font_metrics_assumed_x_height_em());
    case CSS_FONT_METRIC_CH:
    case CSS_FONT_METRIC_RCH: return css_px_scale(em, 0.5);
    default: return em;
    }
}

/* The size a `font-size` component computes to, or -1 for one outside the grammar. */
static double cf_size(CanvasFontBase *b, const char *value)
{
    CssFontMetrics metrics = { cf_metric, b, NULL, 1.0 };
    CssLength len;

    if (!css_length_parse(b->realm, &metrics, value, CSS_KEYWORDS_FONT_SIZE, &len)) return -1;
    if (len.kind == CSS_LENGTH_ABSOLUTE) return len.px.px;
    b->relative |= len.kind != CSS_LENGTH_KEYWORD || len.keyword == CSS_KEYWORD_LARGER ||
                   len.keyword == CSS_KEYWORD_SMALLER || len.keyword == CSS_KEYWORD_MATH;
    if (len.kind != CSS_LENGTH_KEYWORD) return css_length_resolve_pct(len, b->em).px;
    if (len.keyword == CSS_KEYWORD_LARGER || len.keyword == CSS_KEYWORD_SMALLER)
        return css_relative_size_px(b->em, len.keyword == CSS_KEYWORD_LARGER).px;
    if (len.keyword == CSS_KEYWORD_MATH) return b->em.px;
    return css_font_size_for_keyword(b->realm, len.keyword, b->monospace, false).px;
}

/* A computed weight: `bolder` and `lighter` are against the canvas's own, normal. */
static double cf_weight(const char *value)
{
    double weight;

    if (strcmp(value, "normal") == 0) return 400;
    if (strcmp(value, "bold") == 0 || strcmp(value, "bolder") == 0) return 700;
    if (strcmp(value, "lighter") == 0) return 100;
    return css_shorthand_number(value, strlen(value), &weight) ? weight : 400;
}

static bool cf_is_identifier(const char *s)
{
    const char *p;

    if (*s == '\0' || (*s >= '0' && *s <= '9') || (*s == '-' && (s[1] == '\0' || (s[1] >= '0' && s[1] <= '9'))))
        return false;
    for (p = s; *p != '\0'; p++)
        if (!((*p >= 'a' && *p <= 'z') || (*p >= 'A' && *p <= 'Z') || (*p >= '0' && *p <= '9') || *p == '-' ||
              *p == '_' || (unsigned char)*p >= 0x80))
            return false;
    return true;
}

typedef struct { char *s; size_t n; } CfText;

static void cf_add(CfText *t, const char *s, size_t n)
{
    t->s = realloc(t->s, t->n + n + 1);
    CHECK(t->s != NULL, "a canvas's font string could not be allocated");
    memcpy(t->s + t->n, s, n);
    t->n += n;
    t->s[t->n] = '\0';
}

/* The family list as Chrome writes it: a name that is one identifier unquoted. */
static void cf_add_families(CfText *t, const CssFontFamilyList *list)
{
    size_t i;
    const char *p;

    for (i = 0; i < list->n; i++) {
        const char *name = list->v[i].generic != NULL ? list->v[i].generic : list->v[i].name;

        if (i != 0) cf_add(t, ", ", 2);
        if (list->v[i].generic != NULL || cf_is_identifier(name)) {
            cf_add(t, name, strlen(name));
            continue;
        }
        cf_add(t, "\"", 1);
        for (p = name; *p != '\0'; p++) {
            if (*p == '"' || *p == '\\') cf_add(t, "\\", 1);
            cf_add(t, p, 1);
        }
        cf_add(t, "\"", 1);
    }
}

bool canvas_font_reads_style(const char *value)
{
    char *size = css_font_shorthand_is_system_font(value) ? NULL : css_font_shorthand_component(value, "font-size"), *unit;
    double n, px;
    bool reads = false;

    if (size != NULL) {
        n = strtod(size, &unit);
        reads = unit == size || !css_length_absolute_px(unit, strlen(unit), n, &px);
        free(size);
    }
    return reads;
}

char *canvas_font_specified(JSContext *realm, const CanvasComputedStyle *style, const char *value)
{
    static const char *const LONGHAND[4] = { "font-style", "font-weight", "font-size", "font-family" };
    CanvasFontBase base = { realm, style->font_size, 0, false, false };
    CssFontFamilyList families = { 0 };
    CfText t = { 0 };
    char *c[4], number[64];
    double size = -1, weight;
    int i;

    if (css_font_shorthand_is_system_font(value)) {
        cf_add(&t, "16px Arial", 10);   /* every system font of Chrome 159 on Linux with no desktop settings */
        return t.s;
    }
    for (i = 0; i < 4; i++) c[i] = css_font_shorthand_component(value, LONGHAND[i]);
    if (c[0] && c[1] && c[2] && c[3] && css_font_family_list(c[3], &families)) {
        base.monospace = families.n == 1 && families.v[0].generic != NULL && strcmp(families.v[0].generic, "monospace") == 0;
        size = cf_size(&base, c[2]);
    }
    /* FontBuilder::CheckForGenericFamilyChange: a size relative to one that is no absolute length, under `monospace` alone,
       is scaled as the default size of fixed-pitch text is to the default size. */
    if (base.relative && base.monospace && !style->font_size_absolute)
        size = size * css_default_fixed_font_size_px() / css_default_font_size_px();
    if (size >= 0 && isfinite(size)) {
        weight = cf_weight(c[1]);
        if (strcmp(c[0], "italic") == 0 || strcmp(c[0], "oblique") == 0) cf_add(&t, "italic ", 7);
        if (weight == 700) {
            cf_add(&t, "bold ", 5);
        } else if (weight != 400) {
            i = snprintf(number, sizeof number, "%d ", (int)weight);
            cf_add(&t, number, (size_t)i);
        }
        i = snprintf(number, sizeof number, "%.6gpx ", size);
        cf_add(&t, number, (size_t)i);
        cf_add_families(&t, &families);
    }
    css_font_family_list_free(&families);
    for (i = 0; i < 4; i++) free(c[i]);
    return t.s;
}

char *canvas_font_with_small_caps(const char *font)
{
    const char *px = strstr(font, "px "), *at = px;   /* the size is the string's only length, ahead of its families */
    CfText t = { 0 };

    DCHECK(px != NULL, "a context's font string has no size");
    while (at > font && at[-1] != ' ') at--;
    cf_add(&t, font, (size_t)(at - font));
    cf_add(&t, "small-caps ", 11);
    cf_add(&t, at, strlen(at));
    return t.s;
}

/* The font-relative lengths of a filter are the context's font's, whose size is the pixels before its families. */
static CssPx cf_filter_metric(void *ctx, CssFontMetric which)
{
    const CanvasFontBase *b = ctx;

    switch (which) {
    case CSS_FONT_METRIC_REM: return css_default_font_size(b->realm);
    case CSS_FONT_METRIC_EX:
    case CSS_FONT_METRIC_REX: return css_px(b->size * font_metrics_assumed_x_height_em());
    case CSS_FONT_METRIC_CH:
    case CSS_FONT_METRIC_RCH: return css_px(b->size * 0.5);
    default: return css_px(b->size);
    }
}

bool canvas_filter_effects(JSContext *realm, const char *value, const char *font, FilterEffect **out, uint32_t *n)
{
    CanvasFontBase base = { realm, css_px(10.0), 10, false, false };
    CssFontMetrics metrics = { cf_filter_metric, &base, NULL, 1.0 };
    char *specified = css_filter_specified(value), *size;

    if (specified == NULL) return false;
    size = css_font_shorthand_component(font, "font-size");
    DCHECK(size != NULL, "a context's font is no `font` value");
    base.size = cf_size(&base, size);
    free(size);
    *out = css_filter_effects(realm, &metrics, specified, NULL, n);
    free(specified);
    return true;
}

/* ---- the text -------------------------------------------------------------------------------------------------- */

/* Step 1's text: every ASCII white space character a space, an unpaired surrogate U+FFFD. */
static uint32_t *ct_code_points(const char *text, size_t len, size_t *n)
{
    uint32_t *v = lexbor_malloc(sizeof *v * (len + 1));
    size_t i = 0;

    CHECK(v != NULL, "a canvas's text could not be allocated");
    *n = 0;
    while (i < len) {
        unsigned char b = (unsigned char)text[i];
        int k = b < 0x80 ? 1 : b < 0xe0 ? 2 : b < 0xf0 ? 3 : 4, j;
        uint32_t cp = k == 1 ? b : b & (0xffu >> (k + 1));

        for (j = 1; j < k && i + (size_t)j < len; j++) cp = cp << 6 | ((unsigned char)text[i + (size_t)j] & 0x3f);
        i += (size_t)k;
        if (cp == '\t' || cp == '\n' || cp == '\f' || cp == '\r') cp = ' ';
        if ((cp >= 0xd800 && cp < 0xe000) || cp > 0x10ffff) cp = 0xfffd;
        v[(*n)++] = cp;
    }
    return v;
}

typedef struct {
    size_t        lo, hi;
    UBiDiLevel    level;
    UScriptCode   script;
    FontId face;
    FontSynthesis synthesis;
    double        width;
    HarfBuzzGlyph *glyphs;
    size_t        nglyphs;
} CtRun;

static UBiDiLevel *ct_levels(const uint32_t *cps, size_t n, bool rtl)
{
    UBiDiLevel *levels = lexbor_malloc(n + 1);
    UChar *u = lexbor_malloc(sizeof *u * (2 * n + 1));
    UErrorCode err = U_ZERO_ERROR;
    UBiDi *bidi;
    size_t i;
    int32_t at = 0;

    CHECK(levels != NULL && u != NULL && n <= INT32_MAX / 2, "a canvas's text's bidi levels could not be allocated");
    for (i = 0; i < n; i++) U16_APPEND_UNSAFE(u, at, cps[i]);
    bidi = ubidi_openSized(at, 0, &err);
    ubidi_setPara(bidi, u, at, rtl ? 1 : 0, NULL, &err);
    CHECK(U_SUCCESS(err), "ICU could not resolve a canvas text's bidi levels");
    for (i = 0, at = 0; i < n; i++) {
        levels[i] = ubidi_getLevelAt(bidi, at);
        at += U16_LENGTH(cps[i]);
    }
    ubidi_close(bidi);
    lexbor_free(u);
    return levels;
}

/* A character that joins the one before it takes its face: a combining mark, a joiner or a variation selector. */
static bool ct_extends(uint32_t cp)
{
    int8_t t = u_charType((UChar32)cp);

    return t == U_NON_SPACING_MARK || t == U_ENCLOSING_MARK || t == U_COMBINING_SPACING_MARK || cp == 0x200c || cp == 0x200d;
}

/* The runs of one level, script and face, in logical order. Owned. */
static CtRun *ct_runs(const FontFallbackList *faces, const uint32_t *cps, const UBiDiLevel *levels, size_t n, size_t *nruns)
{
    UScriptCode *scripts = lexbor_malloc(sizeof *scripts * (n + 1));
    CtRun *v = NULL, *r = NULL;
    size_t cap = 0, i;
    RunSegmenter s;

    CHECK(scripts != NULL, "a canvas's text's scripts could not be allocated");
    run_segmenter_begin(&s);
    while (!run_segmenter_done(&s, n)) run_segmenter_step(&s, cps, n, scripts);
    *nruns = 0;
    for (i = 0; i < n; i++) {
        FontSynthesis synthesis = { false, false };
        FontId face = r != NULL && ct_extends(cps[i]) ? r->face
                                                             : font_matching_font_for_character(faces, cps[i], &synthesis);

        if (r != NULL && ct_extends(cps[i])) synthesis = r->synthesis;
        if (r == NULL || r->level != levels[i] || r->script != scripts[i] || r->face != face || !font_synthesis_same(r->synthesis, synthesis)) {
            if (*nruns == cap) {
                cap = cap ? cap * 2 : 4;
                v = lexbor_realloc(v, sizeof *v * cap);
                CHECK(v != NULL, "a canvas's text's runs could not be allocated");
            }
            r = &v[(*nruns)++];
            *r = (CtRun){ i, i, levels[i], scripts[i], face, synthesis, 0, NULL, 0 };
        }
        r->hi = i + 1;
    }
    lexbor_free(scripts);
    return v;
}

double canvas_text_spacing(const char *value, double size)
{
    char *unit;
    double n = strtod(value, &unit), px;

    if (unit == value || !isfinite(n)) return -INFINITY;
    if (*unit == '\0') return n == 0 ? 0 : -INFINITY;
    if (css_length_absolute_px(unit, strlen(unit), n, &px)) return px;
    if (strcasecmp(unit, "em") == 0) return n * size;
    if (strcasecmp(unit, "rem") == 0) return n * 16;
    if (strcasecmp(unit, "ch") == 0) return n * size / 2;
    if (strcasecmp(unit, "ex") == 0) return n * size * font_metrics_assumed_x_height_em();
    return -INFINITY;
}

static double ct_spacing(JSContext *ctx, JSValueConst v, double size)
{
    const char *s = JS_ToCString(ctx, v);
    double px;

    CHECK(s != NULL, "a drawing state's spacing could not be read");
    px = canvas_text_spacing(s, size);
    JS_FreeCString(ctx, s);
    return px;
}

static void ct_shape(const CanvasState *s, double size, const uint32_t *cps, size_t n, CtRun *r, double letter, double word)
{
    static const hb_feature_t NO_KERN = { HB_TAG('k', 'e', 'r', 'n'), 0, HB_FEATURE_GLOBAL_START, HB_FEATURE_GLOBAL_END };
    HarfBuzzShapeRequest q = { .face = r->face, .font_size_px = size, .script = r->script, .rtl = r->level & 1,
                               .features = &NO_KERN, .feature_count = s->kerning == CANVAS_KERNING_NONE ? 1 : 0,
                               .map = SMALL_CAPS_KEEP_CASE };
    size_t i, k;

    r->nglyphs = harfbuzz_shaper_shape(&q, cps, n, r->lo, r->hi - r->lo, &r->glyphs);
    for (i = 0; i < r->nglyphs; i++) {
        HarfBuzzGlyph *g = &r->glyphs[i];
        size_t end = i + 1 < r->nglyphs ? r->glyphs[i + 1].cluster : r->hi;

        /* The spacing after a cluster's last glyph, once for each of its characters that is not joined to another. */
        if (end != g->cluster) {
            double more = 0;

            for (k = g->cluster; k < end; k++) {
                if (!ct_extends(cps[k])) more += letter;
                if (cps[k] == ' ' || cps[k] == 0xa0) more += word;
            }
            g->x_advance += (int32_t)lrint(more * 65536);
        }
        r->width += g->x_advance / 65536.0;
    }
}

/* SimpleFontData::NormalizedTypoAscent and Descent: the em divided as the face's typographic metrics are, in 1/64 px. */
static void ct_em_box(FontId face, double size, double *ascent, double *descent)
{
    const OpenTypeMetrics *m = font_data_metrics(face);
    double a = m->has_os2 ? m->os2_typo_ascender : m->hhea_ascender;
    double d = -(double)(m->has_os2 ? m->os2_typo_descender : m->hhea_descender);

    *ascent = a + d > 0 ? floor(a * size / (a + d) * 64) / 64 : size;
    *descent = size - *ascent;
}

/* TextMetrics::GetFontBaseline: how far the `textBaseline` is above the alphabetic one. */
static double ct_baseline(uint8_t baseline, const CanvasTextMetrics *m, double em_ascent, double em_descent)
{
    switch (baseline) {
    case CANVAS_BASELINE_TOP: return em_ascent;
    case CANVAS_BASELINE_HANGING: return m->font_ascent * 0.8;
    case CANVAS_BASELINE_MIDDLE: return (em_ascent - em_descent) / 2;
    case CANVAS_BASELINE_IDEOGRAPHIC: return -m->font_descent;
    case CANVAS_BASELINE_BOTTOM: return -em_descent;
    default: return 0;
    }
}

/* Grows the actual bounding box by one glyph, whose own box Chrome takes in whole pixels. */
static void ct_bound(CanvasTextMetrics *m, const CanvasTextGlyph *g, double size, bool *any)
{
    double b[4];
    RasterPath p;

    raster_path_init(&p);
    font_metrics_glyph_outline(g->face, g->glyph, size, 0, 0, g->synthesis, &p);
    if (raster_path_tight_bounds(&p, b)) {
        double x0 = g->x + floor(b[0]), x1 = g->x + ceil(b[2]), up = -(g->y + floor(b[1])), down = g->y + ceil(b[3]);

        m->left = *any ? fmax(m->left, -x0) : -x0;
        m->right = *any ? fmax(m->right, x1) : x1;
        m->ascent = *any ? fmax(m->ascent, up) : up;
        m->descent = *any ? fmax(m->descent, down) : down;
        *any = true;
    }
    raster_path_free(&p);
}

static void ct_place(CanvasText *t, CtRun *runs, size_t nruns, bool *any)
{
    UBiDiLevel *levels = lexbor_malloc(nruns + 1);
    int32_t *order = lexbor_malloc(sizeof *order * (nruns + 1));
    double x = 0;
    size_t total = 0, i, k;

    CHECK(levels != NULL && order != NULL && nruns <= INT32_MAX, "a canvas's text's order could not be allocated");
    for (i = 0; i < nruns; i++) {
        levels[i] = runs[i].level;
        total += runs[i].nglyphs;
    }
    ubidi_reorderVisual(levels, (int32_t)nruns, order);
    t->v = lexbor_malloc(sizeof *t->v * (total + 1));
    CHECK(t->v != NULL, "a canvas's text's glyphs could not be allocated");
    for (i = 0; i < nruns; i++) {
        const CtRun *r = &runs[order[i]];

        for (k = 0; k < r->nglyphs; k++) {
            /* The shaper answers an odd level's glyphs in logical order. */
            const HarfBuzzGlyph *g = &r->glyphs[r->level & 1 ? r->nglyphs - 1 - k : k];

            t->v[t->n] = (CanvasTextGlyph){ r->face, g->glyph, r->synthesis, x + g->x_offset / 65536.0, -g->y_offset / 65536.0 };
            ct_bound(&t->metrics, &t->v[t->n++], t->size, any);
            x += g->x_advance / 65536.0;
        }
    }
    t->metrics.width = x;
    lexbor_free(levels);
    lexbor_free(order);
}

void canvas_text_prepare(JSContext *ctx, const CanvasState *s, const char *text, size_t len, bool rtl, CanvasText *out)
{
    const char *font = JS_ToCString(ctx, s->font);
    char *family, *size, *weight, *style, *width;
    CanvasTextMetrics *m = &out->metrics;
    FontFallbackList faces;
    double em_ascent, em_descent, shift, up;
    UBiDiLevel *levels;
    uint32_t *cps;
    CtRun *runs;
    size_t n, nruns, i;
    bool any = false;

    CHECK(font != NULL, "a drawing state's font could not be read");
    memset(out, 0, sizeof *out);
    family = css_font_shorthand_component(font, "font-family");
    size = css_font_shorthand_component(font, "font-size");
    weight = css_font_shorthand_component(font, "font-weight");
    style = css_font_shorthand_component(font, "font-style");
    width = css_font_shorthand_component(font, "font-stretch");
    CHECK(family != NULL && size != NULL && weight != NULL && style != NULL && width != NULL,
          "a drawing state's font is no `font` value");
    JS_FreeCString(ctx, font);
    out->size = strtod(size, NULL);
    font_matching_resolve(family, NULL, 0,
                          (FontRequest){ fmin(fmax(cf_weight(weight), 1), 1000), css_font_stretch_percent(width),
                                         css_font_style_slope(style) }, &faces);
    if (s->direction != CANVAS_DIRECTION_INHERIT) rtl = s->direction == CANVAS_DIRECTION_RTL;
    cps = ct_code_points(text, len, &n);
    css_font_selector_context_faces(ctx, family, weight, style, width, out->size, cps, n, &faces);
    free(family);
    free(size);
    free(weight);
    free(style);
    free(width);
    if (n != 0) {
        levels = ct_levels(cps, n, rtl);
        runs = ct_runs(&faces, cps, levels, n, &nruns);
        for (i = 0; i < nruns; i++)
            ct_shape(s, out->size, cps, n, &runs[i], ct_spacing(ctx, s->letter_spacing, out->size),
                     ct_spacing(ctx, s->word_spacing, out->size));
        ct_place(out, runs, nruns, &any);
        for (i = 0; i < nruns; i++) free(runs[i].glyphs);
        lexbor_free(runs);
        lexbor_free(levels);
        thread_work_charge(THREAD_WORK_TEXT_SHAPE, n);
    }
    lexbor_free(cps);

    /* The anchor point: §4.12.5.1.12's textAlign and textBaseline. */
    m->font_ascent = round(font_metrics_ascent_em(font_matching_first_available(&faces)) * out->size);
    m->font_descent = round(font_metrics_descent_em(font_matching_first_available(&faces)) * out->size);
    ct_em_box(font_matching_first_available(&faces), out->size, &em_ascent, &em_descent);
    font_fallback_list_free(&faces);
    up = ct_baseline(s->baseline, m, em_ascent, em_descent);
    shift = s->align == CANVAS_ALIGN_CENTER ? -m->width / 2
            : s->align == CANVAS_ALIGN_RIGHT || s->align == (rtl ? CANVAS_ALIGN_START : CANVAS_ALIGN_END) ? -m->width : 0;
    for (i = 0; i < out->n; i++) {
        out->v[i].x += shift;
        out->v[i].y += up;
    }
    if (any) {
        m->left -= shift;
        m->right += shift;
        m->ascent -= up;
        m->descent += up;
    }
    m->hanging = m->font_ascent * 0.8 - up;
    m->alphabetic = -up;
    m->ideographic = -m->font_descent - up;
    m->font_ascent -= up;
    m->font_descent += up;
}

void canvas_text_outline(const CanvasText *t, double x, double y, double squeeze, RasterPath *out)
{
    const double place[6] = { squeeze, 0, 0, 1, x, y };
    RasterPath p;
    size_t i;

    raster_path_init(&p);
    for (i = 0; t->size > 0 && i < t->n; i++)
        font_metrics_glyph_outline(t->v[i].face, t->v[i].glyph, t->size, t->v[i].x, t->v[i].y, t->v[i].synthesis, &p);
    raster_path_append_mapped(out, p.v, p.n, place);
    raster_path_free(&p);
}

void canvas_text_free(CanvasText *t)
{
    lexbor_free(t->v);
    memset(t, 0, sizeof *t);
}
