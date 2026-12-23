/* One installed face's metrics. See font_metrics.h for which of §6.1.1's metrics are the spec's own numbers
   rather than a face's, for why the ascent is the other kind of answer, and for what is deliberately absent.
   The faces and their parsed tables are core/fonts/installed_font.h's; which face an element has is
   core/fonts/font_matching.h's. */
#include <math.h>

#include "check.h"
#include "core/css/css_length.h"
#include "core/css/font_metrics.h"
#include "core/fonts/glyph_outline.h"
#include "core/fonts/harfbuzz_shaper.h"
#include "core/fonts/font_data.h"
#include "core/fonts/installed_font.h"
#include "core/fonts/open_type_metrics.h"

/* Each face's two environment facts, CSS 2.1 §10.8.1's `A` and `D` (core/css/css_length.h's rows). */
static const struct { CssEnvFact ascent, descent, line_gap; } FONT_METRICS_FACT[INSTALLED_FONT_COUNT] = {
#define FONT_METRICS_FACT_ROW(id, family, full, fact, bytes, index) \
    { CSS_ENV_FONT_ASCENT_##id, CSS_ENV_FONT_DESCENT_##id, CSS_ENV_FONT_LINE_GAP_##id },
    INSTALLED_FONT_LIST(FONT_METRICS_FACT_ROW)
#undef FONT_METRICS_FACT_ROW
};

/* `em` of the face `font` at `font_size`: for an installed face the environment's fact, which this user agent picked, and
   for a web font's the number its file states. */
static CssPx font_metrics_face_px(JSContext *realm, FontId font, CssPx font_size, FontMetricsFaceFact which, double em)
{
    CssEnvFact fact;

    if (!font_data_is_installed(font)) return css_px_scale(font_size, em);
    fact = which == FONT_METRICS_FACE_ASCENT    ? FONT_METRICS_FACT[font].ascent
           : which == FONT_METRICS_FACE_DESCENT ? FONT_METRICS_FACT[font].descent : FONT_METRICS_FACT[font].line_gap;
    return css_px_mul(font_size, css_px_fact(fact, realm));
}

bool font_metrics_fact_face(CssEnvFact fact, FontId *face, FontMetricsFaceFact *which)
{
    int f;

    for (f = 0; f < INSTALLED_FONT_COUNT; f++) {
        if (FONT_METRICS_FACT[f].ascent == fact) *which = FONT_METRICS_FACE_ASCENT;
        else if (FONT_METRICS_FACT[f].descent == fact) *which = FONT_METRICS_FACE_DESCENT;
        else if (FONT_METRICS_FACT[f].line_gap == fact) *which = FONT_METRICS_FACE_LINE_GAP;
        else continue;
        *face = (FontId)f;
        return true;
    }
    return false;
}

/* Real Chrome's line metrics, which are this user agent's `normal`: CSS 2.2 §10.8 leaves its used value to the
   user agent ("a 'reasonable' value based on the font of the element"), and real Chrome is the oracle for which.
   Chromium 0842759f third_party/blink/renderer/platform/fonts/font_metrics.cc's
   FontMetrics::AscentDescentWithHacks rounds the face's ascent and descent at the used size to whole pixels
   (`SkScalarRoundToScalar`), and simple_font_data.cc's SimpleFontData::PlatformInit makes the line spacing
   `lroundf(ascent) + lroundf(descent) + lroundf(line_gap)`. Its Linux arm moving a pixel from the ascent to the
   descent applies only under subpixel glyph positioning, which this host's Chrome does not use: 16px Liberation
   Serif puts its baseline 14px down an 18px line, not 13px. Each rounding is an atom over the unrounded
   product, so a branch on it still forks over the face and the size. */
static CssPx font_metrics_blink_round(const char *op, CssPx v)
{
    return css_px_atom(op, &v, 1, floor(v.px + 0.5));
}

/* §6.1.1's assumed x-height: "in the cases where it is impossible or impractical to determine the x-height, a
   value of 0.5em must be assumed". It is not the "0" glyph's advance, which the face measures.
   Named residual. Not covered: the face's own x-height, which Chrome's scaler takes from 'OS/2'.sxHeight or else
   the 'x' glyph's bounding box (SkScalerContext_FreeType::generateFontMetrics). Next diff builds: that rule per
   installed face, the bounding box from HarfBuzz's glyph extents. Absence shows as: `1ex` resolving to half the
   em where Chrome 155 resolves the face's own x-height. */
double font_metrics_x_height_em(void)
{
    return 0.5;
}

/* THE ADVANCE MEASURE OF THE GLYPH THE FACE ACTUALLY USES — css-values-4 §6.1.1's own defined term, "its
   advance width or height, whichever is in the inline axis of the element", answered off the face's OpenType
   tables and divided by the em the face states.
   A CODEPOINT THE FACE DOES NOT COVER IS NOT AN ERROR AND IS NOT ZERO. OpenType 'cmap' — Character to Glyph
   Index Mapping Table §Table overview reserves glyph 0 for exactly this — "character codes that do not
   correspond to any glyph in the font should be mapped to glyph index 0. The glyph at this location must be a
   special glyph representing a missing character, commonly known as .notdef" — and css-fonts-4 §5.2 "Matching
   font styles" says what a user agent with nothing else does with it: "If a particular character cannot be
   displayed using any font, the user agent should indicate by some means that a character is not being
   displayed, displaying either a symbolic representation of the missing glyph (e.g. using a Last Resort Font)
   or using the missing character glyph from a default font". core/fonts/font_matching.h hands a character the
   face that draws it, .notdef included when no installed face covers it, and its advance is a real
   measurement of the glyph that is really there, which is the number a line break has to be computed from.
   THAT IS A DIFFERENT QUESTION FROM §6.1.1's `ch` AND `ic`, and the entry below is the other one. */
double font_metrics_advance_measure_em(FontId font, uint32_t codepoint,
                                       FontMetricsAdvanceDirection direction)
{
    const OpenTypeMetrics *face = font_data_metrics(font);
    uint16_t glyph;

    DCHECK(direction == FONT_METRICS_ADVANCE_HORIZONTAL || direction == FONT_METRICS_ADVANCE_VERTICAL,
           "css-values-4 §6.1.1's advance measure was asked for in neither of the two directions a glyph has "
           "an advance in. The enum is OpenType's own pair — 'hmtx' — Horizontal Metrics Table's advanceWidth "
           "and 'vmtx' — Vertical Metrics Table's advanceHeight — so a third value is a caller that resolved "
           "the element's `writing-mode` and `text-orientation` into something that is not an answer");
    DCHECK(codepoint <= 0x10FFFF && !(codepoint >= 0xD800 && codepoint <= 0xDFFF),
           "css-values-4 §6.1.1's advance measure was asked for something that is not a Unicode scalar value — "
           "a surrogate code point or one past U+10FFFF. A glyph is selected for a SCALAR VALUE, and OpenType "
           "'cmap' — Character to Glyph Index Mapping Table maps nothing else, so a lone surrogate here is a "
           "caller that split a string between its two halves");
    DCHECK(face->units_per_em >= 16 && face->units_per_em <= 16384,
           "an installed face's unitsPerEm is outside the range OpenType 'head' — Font Header Table "
           "fixes for it (\"Set to a value from 16 to 16384\"). open_type_metrics_read rejects a face where it "
           "is, so a face in hand with a bad divisor is a struct written after the read rather than by it — "
           "and it is the DIVISOR of every length below, so a zero here is every font-relative length on every "
           "page becoming infinite at once");

    glyph = open_type_metrics_glyph_id(face, codepoint);
    /* THE DIVISION IS WHERE THE DESIGN UNIT BECOMES THE EM, and it is the whole reason this entry can keep
       returning a ratio across a change of face: OpenType states every advance "in font design units" and
       'head'.unitsPerEm is what the em is worth in them. */
    if (direction == FONT_METRICS_ADVANCE_HORIZONTAL)
        return (double)font_data_advance_width(font, glyph) / face->units_per_em;
    return (double)open_type_metrics_advance_height(face, glyph) / face->units_per_em;
}

/* §6.1.1's MUST-ASSUME ADVANCE MEASURES, one row per (GLYPH, DIRECTION) because that is the shape a face's own
   metrics have and because the section states one of them per direction and the other over both:
     "0"  — "in the cases where it is impossible or impractical to determine the measure of the '0' glyph, it
            must be assumed to be 0.5em WIDE BY 1em TALL", which the section then restates as a consequence
            about the unit: "the ch unit falls back to 0.5em in the general case, and to 1em when it would be
            typeset upright". TWO NUMBERS, and which one is the advance measure is the direction.
     "水" — "in the cases where it is impossible or impractical to determine the IDEOGRAPHIC ADVANCE MEASURE,
            it must be assumed to be 1em". The sentence is stated over the advance measure ITSELF, which is
            already the direction-selected quantity, so it fixes the same number whichever direction selects
            it — and the two identical rows below say that on purpose rather than by a missing row.
   WRITING THE `水` ROWS OUT TWICE IS THE POINT, NOT REDUNDANCY. A single direction-independent entry would
   make the caller's obligation to resolve the direction disappear for one glyph and remain for the other,
   which is exactly how the two units came apart before this entry existed. */
static const struct { uint32_t cp; FontMetricsAdvanceDirection dir; double em; } FONT_METRICS_ASSUMED_ADVANCE[] = {
    { 0x0030, FONT_METRICS_ADVANCE_HORIZONTAL, 0.5 },
    { 0x0030, FONT_METRICS_ADVANCE_VERTICAL,   1.0 },
    { 0x6C34, FONT_METRICS_ADVANCE_HORIZONTAL, 1.0 },
    { 0x6C34, FONT_METRICS_ADVANCE_VERTICAL,   1.0 },
};

/* §6.1.1's `ch` AND `ic` — "the TYPICAL advance measure of European alphanumeric characters" and "the TYPICAL
   advance measure of CJK letters", which the section measures as the advance of one named glyph "in the font
   used to render it" and then, for the case where that cannot be done, FIXES.
   WHY THIS IS A SECOND ENTRY AND NOT A ROW IN THE ONE ABOVE. The two are the same measurement under different
   ANTECEDENTS, and conflating them is wrong in both directions. §6.1.1 states its assumed value over "the
   cases where it is impossible or impractical to determine the measure of the '0' glyph"; a face with no such
   glyph is that case, and answering the unit with .notdef's advance would report a measurement of the tofu box
   as the width of a digit. Going the other way, answering a LINE BREAK's advance with 1em because §6.1.1 says
   to assume that for the `ic` unit would make every uncovered character in a run exactly one em wide, which is
   the length-alone failure the whole face exists to prevent. So: the entry above measures the glyph that gets
   drawn, this one answers the unit, and each is stated where its own antecedent is true.
   THE ANTECEDENT HAS TWO WAYS TO HOLD and both are the face's own doing, which is why it is asked of the face
   rather than assumed once. The face may have no glyph for the codepoint at all — open_type_metrics_covers is
   OpenType's reserved glyph 0 read as the negative answer it is. Or the face may have the glyph and no metric
   for the axis: 'vhea'/'vmtx' are optional in OpenType and most Latin faces omit them, so a VERTICAL advance
   measure is undeterminable for exactly the reason §6.1.1's clause describes. That second arm narrows the day
   css-writing-modes-4 §5.1.1 "Vertical Typesetting and Font Features"'s synthesis is built — "the UA must
   synthesize vertical font metrics for fonts that lack them. (This specification does not define heuristics
   for synthesizing such metrics.)" — at which point the measure becomes determinable and the assumption stops
   applying. Until then the crash that names that work lives at the entry above, where a line break asks. */
double font_metrics_typical_advance_measure_em(FontId font, uint32_t codepoint,
                                               FontMetricsAdvanceDirection direction)
{
    const OpenTypeMetrics *face = font_data_metrics(font);
    unsigned i;

    DCHECK(direction == FONT_METRICS_ADVANCE_HORIZONTAL || direction == FONT_METRICS_ADVANCE_VERTICAL,
           "css-values-4 §6.1.1's `ch` or `ic` was asked for in neither of the two directions a glyph has an "
           "advance in — see the entry above, whose enum this is");
    if (open_type_metrics_covers(face, codepoint) &&
        (direction == FONT_METRICS_ADVANCE_HORIZONTAL || face->has_vertical))
        return font_metrics_advance_measure_em(font, codepoint, direction);

    for (i = 0; i < sizeof(FONT_METRICS_ASSUMED_ADVANCE) / sizeof(FONT_METRICS_ASSUMED_ADVANCE[0]); i++)
        if (FONT_METRICS_ASSUMED_ADVANCE[i].cp == codepoint && FONT_METRICS_ASSUMED_ADVANCE[i].dir == direction)
            return FONT_METRICS_ASSUMED_ADVANCE[i].em;
    DFAIL("css-values-4 §6.1.1 \"Font-relative Lengths: the em, rem, ex, rex, cap, rcap, ch, rch, ic, ric, lh, "
          "rlh units\" states a MUST-ASSUME advance measure for the \"0\" (U+0030) glyph of `ch` and the \"水\" "
          "(U+6C34) glyph of `ic` and for NO OTHER, and this entry answers those two units and nothing else. A "
          "third row would be an assumption the section never made, on behalf of a unit that does not exist. "
          "WHAT THE CALLER ALMOST CERTAINLY WANTS IS `font_metrics_advance_measure_em` — the advance of the "
          "glyph the face actually uses, which answers for EVERY Unicode scalar value and needs no assumption "
          "because it is a measurement. The only callers that belong here are the ones resolving §6.1.1's own "
          "`ch`/`rch` and `ic`/`ric`");
    return 0.0;
}

double font_metrics_avg_char_width_em(FontId font)
{
    const OpenTypeMetrics *face = font_data_metrics(font);

    /* SimpleFontData::PlatformInit: Skia's fAvgCharWidth, 'OS/2'.xAvgCharWidth over the em, where it is not
       zero; otherwise the advance of 'x'. */
    if (face->has_os2 && face->os2_avg_char_width != 0) {
        DCHECKF(!font_data_is_installed(font) || face->os2_avg_char_width > 0, "installed face %s states a negative xAvgCharWidth (%d)",
                font_data_name(font), face->os2_avg_char_width);
        return (double)face->os2_avg_char_width / face->units_per_em;
    }
    if (open_type_metrics_covers(face, 'x'))
        return font_metrics_advance_measure_em(font, 'x', FONT_METRICS_ADVANCE_HORIZONTAL);
    DFAILF("installed face %s has no 'OS/2'.xAvgCharWidth and no 'x', where Blink's SimpleFontData answers the "
           "face's x-height. Build the face's own x-height ('OS/2'.sxHeight, else the 'x' bounds)",
           font_data_name(font));
    return font_metrics_x_height_em();
}

double font_metrics_x_extent_em(FontId font)
{
    const OpenTypeMetrics *face = font_data_metrics(font);

    DCHECKF(!font_data_is_installed(font) || face->head_x_max >= face->head_x_min, "installed face %s's 'head' box has xMax %d below xMin %d",
            font_data_name(font), face->head_x_max, face->head_x_min);
    return (double)(face->head_x_max - face->head_x_min) / face->units_per_em;
}

/* The face's underline position and thickness ('post'), in ems; false when the face has no 'post'. */
bool font_metrics_underline_em(FontId font, double *offset, double *thickness)
{
    const OpenTypeMetrics *face = font_data_metrics(font);

    DCHECK(offset != NULL && thickness != NULL, "a face's underline was asked with nowhere to put it");
    if (!face->has_post) return false;
    *offset = -(double)face->underline_position / face->units_per_em;
    *thickness = (double)face->underline_thickness / face->units_per_em;
    return true;
}

/* A face's ascender, descender (negative below the baseline) and line gap in design units, as the followed
   Chrome's scaler takes them: Skia's SkScalerContext_FreeType::generateFontMetrics uses 'OS/2'.sTypo* when
   fsSelection's USE_TYPO_METRICS bit (7) is set and FreeType's face->ascender, descender and height otherwise,
   which FreeType's sfnt_load_face (sfobjs.c) takes from 'hhea' and, when both 'hhea' values are zero, from
   'OS/2'.sTypo* if either is non-zero, else from usWinAscent/usWinDescent with no gap. CSS 2.2 §10.8.1's note
   recommends sTypo* first; Chrome 155 differs measurably (Noto Sans CJK JP's `normal` line is 24px at 16px,
   'hhea''s 1160 + 288 per 1000, where sTypo*'s 880 + 120 would give 16px), and the engine follows Chrome. */
typedef struct { int ascender, descender, line_gap; } FontVerticalMetrics;

static FontVerticalMetrics font_vertical_metrics(const OpenTypeMetrics *face)
{
    FontVerticalMetrics v = { face->hhea_ascender, face->hhea_descender, face->hhea_line_gap };

    if (face->has_os2 && (face->os2_fs_selection & 0x80u)) {
        v.ascender = face->os2_typo_ascender;
        v.descender = face->os2_typo_descender;
        v.line_gap = face->os2_typo_line_gap;
    } else if (v.ascender == 0 && v.descender == 0 && face->has_os2) {
        if (face->os2_typo_ascender != 0 || face->os2_typo_descender != 0) {
            v.ascender = face->os2_typo_ascender;
            v.descender = face->os2_typo_descender;
            v.line_gap = face->os2_typo_line_gap;
        } else {
            v.ascender = face->os2_win_ascent;
            v.descender = -(int)face->os2_win_descent;
            v.line_gap = 0;
        }
    }
    return v;
}

double font_metrics_ascent_em(FontId font)
{
    const OpenTypeMetrics *face = font_data_metrics(font);

    return (double)font_vertical_metrics(face).ascender / face->units_per_em;
}

double font_metrics_descent_em(FontId font)
{
    const OpenTypeMetrics *face = font_data_metrics(font);

    /* Negated: a descender measured up from the baseline becomes §10.8.1's depth below it. */
    return (double)-font_vertical_metrics(face).descender / face->units_per_em;
}

double font_metrics_line_gap_em(FontId font)
{
    const OpenTypeMetrics *face = font_data_metrics(font);
    int gap = font_vertical_metrics(face).line_gap;

    DCHECKF(!font_data_is_installed(font) || gap >= 0,
            "installed face %s has a negative line gap (%d design units); the line spacing adds it, so lines "
            "would be set closer than their own ascent and descent", font_data_name(font), gap);
    return (double)gap / face->units_per_em;
}

CssPx font_metrics_ascent_px(JSContext *realm, FontId font, CssPx font_size)
{
    if (realm == NULL)
        DFAIL("CSS 2.1 §10.8.1 (Leading and half-leading)'s `A` was asked for with no realm. The NUMBER needs "
              "none — this user agent's installed face is the same face whether or not the document is being "
              "presented, which is why its row in core/frame/viewport.c's seam is not a presented one — but "
              "the SOURCE KEY the fact is minted under is keyed on the document that read it, so a child "
              "navigable's environment and its parent's stay two questions rather than one. The caller is a "
              "css-values-4 §6.1.1 unit resolving on an element, and every element has a node document; one "
              "that is no navigable's ACTIVE document reaches this exactly as core/css/font_size_functions.c's "
              "`medium` does and takes the same answer");
    DCHECK(!font_data_is_installed(font) || font_metrics_ascent_em(font) >= font_metrics_x_height_em(),
           "an installed face's ascent is below the x-height css-values-4 §6.1.1 assumes for it, so a `1cap` "
           "box (an undeterminable cap-height falls back to the ascent) would be shorter than a `1ex` one");
    /* THE PRODUCT IS FORMED HERE so the two facts are unioned by css_length.h's arithmetic rather than by
       whichever caller remembered to: the answer is a joint function of the reader's font size, which the
       operand already carries, and of this user agent's face. */
    return font_metrics_blink_round("Blink SimpleFontData ascent: round(size * ascent)",
                                    font_metrics_face_px(realm, font, font_size, FONT_METRICS_FACE_ASCENT, font_metrics_ascent_em(font)));
}

CssPx font_metrics_normal_line_height_px(JSContext *realm, FontId font, CssPx font_size)
{
    CssPx descent;

    if (realm == NULL)
        DFAIL("CSS 2.1 §10.8.1 (Leading and half-leading)'s `AD` was asked for with no realm — the same "
              "question the ascent above answers, for the same reason: the two metrics are a source key each, "
              "and a key is keyed on the document that read it");
    /* §10.8.1's "AD = A + D, the distance from the top to the bottom", plus the face's line gap, each rounded
       as font_metrics_blink_round says. The sum is formed over lengths rather than ratios so that every fact
       reaches the result — a page reads the ascent through `1cap` and the sum through `1lh`, and a domain
       naming only one of them would leave the arm where the other reader's face differs unexplored. */
    descent = font_metrics_descent_px(realm, font, font_size);
    return css_px_add(css_px_add(font_metrics_ascent_px(realm, font, font_size), descent),
                      font_metrics_blink_round("Blink SimpleFontData line gap: round(size * lineGap)",
                                               font_metrics_face_px(realm, font, font_size, FONT_METRICS_FACE_LINE_GAP,
                                                                    font_metrics_line_gap_em(font))));
}

CssPx font_metrics_descent_px(JSContext *realm, FontId font, CssPx font_size)
{
    if (realm == NULL)
        DFAIL("CSS 2.2 §10.8.1 (Leading and half-leading)'s `D` was asked for with no realm — the same "
              "question the ascent above answers, for the same reason: the two metrics are a source key each, "
              "and a key is keyed on the document that read it");
    /* §10.8.1's `D` is a depth below the baseline. */
    DCHECK(!font_data_is_installed(font) || font_metrics_descent_em(font) >= 0.0,
           "an installed face's `D` is NEGATIVE. CSS 2.2 §10.8.1 defines it as \"a depth below\" "
           "the baseline, so a negative one puts the baseline below the bottom of the face and makes every "
           "half-leading split in core/layout/line_box.c place a box above a line it sits below");
    return font_metrics_blink_round("Blink SimpleFontData descent: round(size * descent)",
                                    font_metrics_face_px(realm, font, font_size, FONT_METRICS_FACE_DESCENT, font_metrics_descent_em(font)));
}

/* ---- the SHAPE of a glyph, out of the same face -------------------------------------------------------- */

/* Chrome's synthetic bold strength at `em_px` pixels per em, in pixels: Skia's FreeType scaler sets the face's
   size to the em in 26.6 truncated (SkScalarToFDot6), and SkScalerContext_FreeType::emboldenIfNeeded passes
   FT_Outline_Embolden `FT_MulFix(units_per_EM, y_scale) / 24` (SK_OUTLINE_EMBOLDEN_DIVISOR), which Chromium's
   SkUserConfig.h selects with SK_USE_FREETYPE_EMBOLDEN. FreeType's y_scale is FT_DivFix(size, units_per_EM). */
static double font_metrics_embolden_px(const OpenTypeMetrics *face, double em_px)
{
    int64_t size = (int64_t)(em_px * 64.0), upem = face->units_per_em;
    int64_t y_scale = ((size << 16) + upem / 2) / upem;   /* FT_DivFix */
    int64_t em = (upem * y_scale + 0x8000) >> 16;         /* FT_MulFix */

    return (double)(em / 24) / 64.0;
}

void font_metrics_glyph_outline(FontId font, uint16_t glyph, double em_px, double origin_x, double origin_y,
                                FontSynthesis synthesis, RasterPath *out)
{
    const OpenTypeMetrics *face = font_data_metrics(font);
    bool drawn;

    DCHECKF(glyph < face->num_glyphs,
            "a glyph outline was asked for glyph %u of installed face %s, which has %u; the glyph came from "
            "HarfBuzz shaping this face, which answers only its own glyph ids", (unsigned)glyph,
            font_data_name(font), (unsigned)face->num_glyphs);
    DCHECKF(em_px > 0.0 && isfinite(em_px),
            "a glyph outline was asked for at %g device pixels per em; a used `font-size` is a finite "
            "non-negative length (css-fonts-4 §2.5) and a zero one lays no glyph", em_px);
    drawn = glyph_outline_append(font_data_harfbuzz(font), glyph, origin_x, origin_y,
                                 em_px / (double)face->units_per_em,
                                 synthesis.bold ? font_metrics_embolden_px(face, em_px) : 0.0,
                                 synthesis.italic ? FONT_SYNTHETIC_SLANT : 0.0, out);
    DCHECKF(drawn || !font_data_is_installed(font),
            "glyph %u of installed face %s has no outline HarfBuzz draws; every installed face carries "
            "TrueType or CFF outlines for every glyph", (unsigned)glyph, font_data_name(font));
}
