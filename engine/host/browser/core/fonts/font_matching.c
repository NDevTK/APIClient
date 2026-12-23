/* See font_matching.h. */
#include <limits.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/base.h>

#include "check.h"
#include "core/css/css_code_point.h"
#include "core/css/css_font_family.h"
#include "core/fonts/font_matching.h"
#include "core/fonts/locale_to_script_mapping.h"

/* WHICH FACE EACH GENERIC FAMILY AND EACH ALIAS ANSWERS IS THIS HOST'S FONTCONFIG ANSWER AS CHROME RENDERS IT,
 * not a universal mapping: css-fonts-4 §2.1.2 "Syntax of <generic-font-family>" leaves every generic to the
 * user agent, and §5.2 lets it look a name up among "available installed fonts (this may include font
 * aliases)". Each row is the face Chrome on this project's hosts measures a 100-character string at for that
 * family (the scratch page and the commit that changes a row carry the measurement); a generic absent here
 * (`cursive`, `fantasy`, `math` and the `ui-*` four) is one Chrome falls through to the next family for.
 * Another host's fontconfig answers differently, which is the reader's own installed set and not this table's
 * concern. */
/* NAMED RESIDUAL. Not covered: Chrome's default fixed font size, which gives an element whose family list is
   exactly `monospace` a `medium` of 13px. Next diff builds: that size as a second picked default in
   core/css/font_size_functions.h, chosen by the computed family list. Absence shows as `<pre>` and `<code>`
   computing a 16px `font-size` here where Chrome computes 13px. */
static const struct { const char *generic; InstalledFont face; } GENERIC_FONT_FAMILY_SETTINGS[] = {
    { "serif",      INSTALLED_FONT_LIBERATION_SERIF },
    { "sans-serif", INSTALLED_FONT_LIBERATION_SANS },
    { "monospace",  INSTALLED_FONT_DEJAVU_SANS_MONO },
    { "system-ui",  INSTALLED_FONT_DEJAVU_SANS },
};

/* NAMED RESIDUAL. Not covered: the hosts' metric aliases whose face is not installed here, `Courier New` and
   `Courier` (Liberation Mono), and the host faces this user agent does not ship (DejaVu Serif among them).
   Next diff builds: Liberation Mono as an installed face and its two rows. Absence shows as a `"Courier New",
   monospace` run measuring at DejaVu Sans Mono's advances where Chrome measures Liberation Mono's. */
static const struct { const char *name; InstalledFont face; } FONT_ALIAS[] = {
    { "times new roman", INSTALLED_FONT_LIBERATION_SERIF },
    { "times",           INSTALLED_FONT_LIBERATION_SERIF },
    { "arial",           INSTALLED_FONT_LIBERATION_SANS },
    { "helvetica",       INSTALLED_FONT_LIBERATION_SANS },
};

/* §5.2's "user agent's default font if none are available": the face of this user agent's initial family
   (core/css/css_style_declaration.c's `font-family` initial value), which is Chrome's default font here. */
#define FONT_MATCHING_DEFAULT INSTALLED_FONT_LIBERATION_SERIF

/* The installed font fallback's order apart from the Noto Sans CJK face (font_matching.h places that one): the
   broadest repertoire first, then the rest. */
static const InstalledFont FONT_FALLBACK_ORDER[] = {
    INSTALLED_FONT_DEJAVU_SANS, INSTALLED_FONT_LIBERATION_SERIF, INSTALLED_FONT_LIBERATION_SANS,
    INSTALLED_FONT_DEJAVU_SANS_MONO,
};

/* Blink's kBoldThreshold: the weight from which the two fallback steps take a regular face (font_matching.h). */
#define FONT_MATCHING_BOLD_THRESHOLD 600.0

/* A CSS weight on fontconfig's FC_WEIGHT scale as Skia hands it to fontconfig: SkFontConfigInterface_direct.cpp's
   fcpattern_from_skfontstyle maps it piecewise-linearly through this table (fontconfig.h's FC_WEIGHT_* values) in
   float arithmetic and truncates to int. */
static int fm_fc_weight(double css)
{
    static const struct { float css, fc; } R[] = {
        { 100, 0 },   { 200, 40 },  { 300, 50 },  { 350, 55 },  { 380, 75 },  { 400, 80 },
        { 500, 100 }, { 600, 180 }, { 700, 200 }, { 800, 205 }, { 900, 210 }, { 1000, 215 },
    };
    float v = (float)css;
    size_t i;

    if (v < R[0].css) return (int)R[0].fc;
    for (i = 0; i + 1 < sizeof R / sizeof R[0]; i++)
        if (v < R[i + 1].css)
            return (int)(R[i].fc + (v - R[i].css) * (R[i + 1].fc - R[i].fc) / (R[i + 1].css - R[i].css));
    return (int)R[sizeof R / sizeof R[0] - 1].fc;
}

/* The face of `family`'s family (any of its faces names it) at `weight` and `slope`: of those slanted as asked, or of all
   where the family has none, the nearest on fontconfig's scale, the heavier of two equidistant faces (font_matching.h). The
   rule is measured over families of a 400 and a 700 face, which every installed family is (asserted). */
static InstalledFont fm_family_face(InstalledFont family, double weight, double slope)
{
    bool slanted = false;
    const char *name = installed_font_family(family);
    InstalledFont best = INSTALLED_FONT_COUNT;
    int want = fm_fc_weight(weight), best_d = INT_MAX, f;

    for (f = 0; slope > 0.0 && !slanted && f < INSTALLED_FONT_COUNT; f++)
        slanted = installed_font_italic((InstalledFont)f) && strcmp(installed_font_family((InstalledFont)f), name) == 0;
    for (f = 0; f < INSTALLED_FONT_COUNT; f++) {
        unsigned w = installed_font_weight((InstalledFont)f);
        int d;

        if (strcmp(installed_font_family((InstalledFont)f), name) != 0 ||
            installed_font_italic((InstalledFont)f) != slanted)
            continue;
        DCHECKF(w == 400 || w == 700, "installed font %s has weight %u, outside the 400 and 700 faces Chrome "
                "155's weight selection was measured over; measure the new face's family before installing it",
                installed_font_full_name((InstalledFont)f), w);
        d = abs(want - fm_fc_weight(w));
        if (d < best_d || (d == best_d && w > installed_font_weight(best))) { best = (InstalledFont)f; best_d = d; }
    }
    DCHECK(best != INSTALLED_FONT_COUNT, "an installed face's own family holds no face");
    return best;
}

/* The Noto Sans CJK face for content in `lang` (font_matching.h): true when the language's script is a CJK one. */
static bool fm_cjk_face(const char *lang, size_t len, InstalledFont *out)
{
    switch (locale_to_script_code_for_font_selection(lang, lang == NULL ? 0 : len)) {
    case USCRIPT_KATAKANA_OR_HIRAGANA: *out = INSTALLED_FONT_NOTO_SANS_CJK_JP; return true;
    case USCRIPT_HANGUL:               *out = INSTALLED_FONT_NOTO_SANS_CJK_KR; return true;
    case USCRIPT_SIMPLIFIED_HAN:       *out = INSTALLED_FONT_NOTO_SANS_CJK_SC; return true;
    case USCRIPT_TRADITIONAL_HAN:      *out = INSTALLED_FONT_NOTO_SANS_CJK_TC; return true;
    default:                           *out = INSTALLED_FONT_NOTO_SANS_CJK_JP; return false;
    }
}

/* Unicode's case folding (CaseFolding.txt, status C and F) for the non-ASCII code points whose folding is
   ASCII. §5.1 "Localized name matching" matches "using the "Default Caseless Matching" algorithm" with "the
   case mappings with status field "C" or "F"", "without normalizing the strings involved". Every installed
   name and alias is ASCII, so a name matches only if each of its code points folds to ASCII: these rows, the
   ASCII letters, and nothing else. Re-derived from the UCD file by keeping the C and F rows whose mapping is
   all below U+0080 and whose code point is not. */
static const struct { uint32_t cp; const char *fold; } CASE_FOLD_TO_ASCII[] = {
    { 0x00DF, "ss" }, { 0x017F, "s" }, { 0x1E9E, "ss" }, { 0x212A, "k" },
    { 0xFB00, "ff" }, { 0xFB01, "fi" }, { 0xFB02, "fl" }, { 0xFB03, "ffi" }, { 0xFB04, "ffl" },
    { 0xFB05, "st" }, { 0xFB06, "st" }, { 0x1DF95, "ss" },
};

/* `name`'s full case folding into `out` (NUL-terminated, `cap` bytes), true when every code point folds to
   ASCII. A name that does not is no installed name, so false is a non-match and not an error. */
static bool fm_fold_ascii(const char *name, char *out, size_t cap)
{
    const char *p = name, *end = name + strlen(name);
    size_t n = 0;

    while (p < end) {
        size_t len = 0, i;
        uint32_t cp = css_cp_at(p, end, &len);
        const char *fold = NULL;
        char one[2] = { 0, 0 };

        p += len;
        if (cp < 0x80) {
            one[0] = (char)(cp >= 'A' && cp <= 'Z' ? cp - 'A' + 'a' : cp);
            fold = one;
        } else {
            for (i = 0; i < sizeof(CASE_FOLD_TO_ASCII) / sizeof(CASE_FOLD_TO_ASCII[0]); i++)
                if (CASE_FOLD_TO_ASCII[i].cp == cp) fold = CASE_FOLD_TO_ASCII[i].fold;
            if (fold == NULL) return false;
        }
        if (n + strlen(fold) + 1 > cap) return false;   /* longer than every installed name */
        memcpy(out + n, fold, strlen(fold));
        n += strlen(fold);
    }
    out[n] = '\0';
    return true;
}

/* Whether `folded`, a name fm_fold_ascii folded, is the name `installed`, whose full case folding is its ASCII one: every installed
   name is ASCII. */
static bool fm_is_name(const char *installed, const char *folded)
{
    size_t i;

    for (i = 0; installed[i] != '\0'; i++) {
        const char c = installed[i];

        DCHECKF((unsigned char)c < 0x80, "the installed name `%s` is not ASCII, which §5.1's match here assumes", installed);
        if ((c >= 'A' && c <= 'Z' ? c - 'A' + 'a' : c) != folded[i]) return false;
    }
    return folded[i] == '\0';
}

/* One family name of the list against the installed set by §5.1, its own family names first and then the
   aliases. False when it names no installed face, which §5.2 answers by moving to the next family. */
static bool fm_match_name(const char *name, InstalledFont *out)
{
    char folded[64];
    size_t i;
    int f;

    if (!fm_fold_ascii(name, folded, sizeof folded)) return false;
    for (f = 0; f < INSTALLED_FONT_COUNT; f++)
        if (fm_is_name(installed_font_family((InstalledFont)f), folded)) { *out = (InstalledFont)f; return true; }
    for (i = 0; i < sizeof(FONT_ALIAS) / sizeof(FONT_ALIAS[0]); i++)
        if (strcmp(folded, FONT_ALIAS[i].name) == 0) { *out = FONT_ALIAS[i].face; return true; }
    return false;
}

static bool fm_match_generic(const char *generic, const FontFallbackList *l, InstalledFont *out)
{
    size_t i;

    if (l->cjk_language && strcmp(generic, "sans-serif") == 0) { *out = l->cjk; return true; }
    if (l->cjk == INSTALLED_FONT_NOTO_SANS_CJK_JP && l->cjk_language && strcmp(generic, "monospace") == 0) {
        *out = INSTALLED_FONT_NOTO_SANS_MONO_CJK_JP;
        return true;
    }
    for (i = 0; i < sizeof(GENERIC_FONT_FAMILY_SETTINGS) / sizeof(GENERIC_FONT_FAMILY_SETTINGS[0]); i++)
        if (strcmp(generic, GENERIC_FONT_FAMILY_SETTINGS[i].generic) == 0) {
            *out = GENERIC_FONT_FAMILY_SETTINGS[i].face;
            return true;
        }
    return false;
}

/* The CJK face of content in `lang` (font_matching.h) into `l`. */
static void fm_language(FontFallbackList *l, const char *lang, size_t lang_len)
{
    l->cjk_language = fm_cjk_face(lang, lang_len, &l->cjk);
}

bool font_matching_installed_family(const char *generic, const char *name, const char *lang, size_t lang_len,
                                    double weight, double slope, InstalledFont *out)
{
    FontFallbackList l;
    InstalledFont family;

    DCHECK((generic != NULL) != (name != NULL) && out != NULL,
           "css-fonts-4 §2.1's list item is exactly one of a generic family and a family name");
    DCHECKF(weight >= 1.0 && weight <= 1000.0, "a computed font-weight %g is outside css-fonts-4 §2.2's [1, 1000]",
            weight);
    fm_language(&l, lang, lang_len);
    if (!(generic != NULL ? fm_match_generic(generic, &l, &family) : fm_match_name(name, &family))) return false;
    *out = fm_family_face(family, weight, slope);
    return true;
}

bool font_matching_installed_face_named(const char *name, InstalledFont *out)
{
    char folded[64];
    int f;

    DCHECK(name != NULL && out != NULL, "css-fonts-4 §4.3.3.1's local face was asked for no name");
    if (!fm_fold_ascii(name, folded, sizeof folded)) return false;
    for (f = 0; f < INSTALLED_FONT_COUNT; f++)
        if (fm_is_name(installed_font_full_name((InstalledFont)f), folded)) { *out = (InstalledFont)f; return true; }
    return false;
}

void font_matching_resolve(const char *computed_family, const char *lang, size_t lang_len, double weight, double slope,
                           FontFallbackList *out)
{
    CssFontFamilyList list = { 0 };
    bool parsed;
    size_t i;

    DCHECK(computed_family != NULL && out != NULL, "css-fonts-4 §5.2's family walk was asked of no value");
    DCHECKF(weight >= 1.0 && weight <= 1000.0, "a computed font-weight %g is outside css-fonts-4 §2.2's [1, 1000]",
            weight);
    out->n = 0;
    out->web = NULL;
    out->nweb = 0;
    out->weight = weight;
    out->slope = slope;
    out->allowed = (FontSynthesis){ true, true };
    out->standard = INSTALLED_FONT_COUNT;
    fm_language(out, lang, lang_len);
    parsed = css_font_family_list(computed_family, &list);
    DCHECKF(parsed, "an element's computed `font-family` `%s` is outside css-fonts-4 §2.1's grammar. Its "
            "computed value is its specified value, which the cascade parsed by that grammar, so this is a "
            "derivation that let a value through which it should have refused", computed_family);
    for (i = 0; i < list.n; i++) {
        InstalledFont face;
        bool found = list.v[i].generic ? fm_match_generic(list.v[i].generic, out, &face)
                                       : fm_match_name(list.v[i].name, &face);
        unsigned k;

        if (!found) continue;
        if (i == 0) out->standard = fm_family_face(face, 400.0, 0.0);
        face = fm_family_face(face, weight, slope);
        for (k = 0; k < out->n && out->face[k] != face; k++) {}
        if (k == out->n) out->face[out->n++] = face;
    }
    css_font_family_list_free(&list);
    /* §5.2's "user agent's default font if none are available": a list that matched nothing renders with the
       default font, its characters included, before the installed font fallback is asked. */
    out->named = out->n != 0;
    if (!out->named) out->face[out->n++] = fm_family_face(FONT_MATCHING_DEFAULT, weight, slope);
}

void font_fallback_list_free(FontFallbackList *l)
{
    size_t i;

    for (i = 0; i < l->nweb; i++) css_unicode_range_free(&l->web[i].range);
    lexbor_free(l->web);
    l->web = NULL;
    l->nweb = 0;
    l->n = 0;
}

void font_matching_add_web_face(FontFallbackList *l, FontId id, unsigned before, FontSynthesis synthesis,
                                CssUnicodeRangeSet *range)
{
    FontFallbackWebFace *grown = lexbor_realloc(l->web, (l->nweb + 1) * sizeof *grown), *f;

    CHECK(grown != NULL, "out of memory holding a fallback list's web faces");
    DCHECK(before <= l->n && (l->nweb == 0 || grown[l->nweb - 1].before <= before),
           "a web face was added ahead of one already in the list; the families are walked in the list's order");
    l->web = grown;
    f = &grown[l->nweb++];
    *f = (FontFallbackWebFace){ .id = id, .before = before, .synthesis = synthesis, .all = range == NULL };
    if (range != NULL) {
        f->range = *range;
        *range = (CssUnicodeRangeSet){ 0 };
    }
}

static bool fm_web_has(const FontFallbackWebFace *f, uint32_t cp)
{
    return f->all || css_unicode_range_includes(&f->range, cp);
}

/* The web face that is `l`'s first available font, or NULL where an installed one is. */
static const FontFallbackWebFace *fm_first_web(const FontFallbackList *l)
{
    size_t i;

    /* A list of web faces alone has the default font at its end, after every one of them. */
    for (i = 0; i < l->nweb && (l->web[i].before == 0 || !l->named); i++)
        if (fm_web_has(&l->web[i], 0x20)) return &l->web[i];
    return NULL;
}

FontId font_matching_first_available(const FontFallbackList *l)
{
    const FontFallbackWebFace *w;

    DCHECK(l != NULL && l->n > 0 && l->n <= INSTALLED_FONT_COUNT,
           "a fallback list holds no face, or more than are installed — font_matching_resolve gives a list that "
           "matched nothing the default font");
    w = fm_first_web(l);
    return w != NULL ? w->id : l->face[0];
}

/* `face` answered by the family walk: synthetic bold where its weight is more than 200 below the element's, a synthetic
   slant where it is upright and the element's `italic`. */
static InstalledFont fm_family_answer(const FontFallbackList *l, InstalledFont face, FontSynthesis *synthesis)
{
    if (synthesis != NULL)
        *synthesis = (FontSynthesis){ l->weight > 200.0 + (double)installed_font_weight(face),
                                      l->slope == FONT_ITALIC_SLOPE && !installed_font_italic(face) };
    return face;
}

/* `face`, an upright regular one, answered by a fallback step: synthetic bold from the bold threshold. */
static InstalledFont fm_fallback_answer(const FontFallbackList *l, InstalledFont face, FontSynthesis *synthesis)
{
    if (synthesis != NULL)
        *synthesis = (FontSynthesis){ l->weight >= FONT_MATCHING_BOLD_THRESHOLD, l->slope == FONT_ITALIC_SLOPE };
    return face;
}

static FontId fm_font_for_character(const FontFallbackList *l, uint32_t cp, FontSynthesis *synthesis)
{
    unsigned i;
    size_t w = 0;

    DCHECK(cp <= 0x10FFFF && !(cp >= 0xD800 && cp <= 0xDFFF),
           "css-fonts-4 §5.2 was asked for a face for something that is not a Unicode scalar value");
    for (i = 0; i <= l->n; i++) {
        for (; w < l->nweb && (l->web[w].before <= i || !l->named); w++)
            if (fm_web_has(&l->web[w], cp) && open_type_metrics_covers(font_data_metrics(l->web[w].id), cp)) {
                if (synthesis != NULL) *synthesis = l->web[w].synthesis;
                return l->web[w].id;
            }
        if (i < l->n && open_type_metrics_covers(installed_font_metrics(l->face[i]), cp))
            return fm_family_answer(l, l->face[i], synthesis);
    }
    /* Blink's FallbackOnStandardFontStyle: the first family's upright regular face, for a bold or an italic one. */
    if ((l->weight >= FONT_MATCHING_BOLD_THRESHOLD || l->slope == FONT_ITALIC_SLOPE) && l->standard != INSTALLED_FONT_COUNT &&
        open_type_metrics_covers(installed_font_metrics(l->standard), cp))
        return fm_fallback_answer(l, l->standard, synthesis);
    /* §5.2: "If there are no more font families to be evaluated and no matching face has been found, then the
       user agent performs an installed font fallback procedure to find the best match for the character". The
       Noto Sans CJK face goes first for a CJK language and last otherwise (font_matching.h). */
    if (l->cjk_language && open_type_metrics_covers(installed_font_metrics(l->cjk), cp))
        return fm_fallback_answer(l, l->cjk, synthesis);
    for (i = 0; i < sizeof(FONT_FALLBACK_ORDER) / sizeof(FONT_FALLBACK_ORDER[0]); i++)
        if (open_type_metrics_covers(installed_font_metrics(FONT_FALLBACK_ORDER[i]), cp))
            return fm_fallback_answer(l, FONT_FALLBACK_ORDER[i], synthesis);
    if (open_type_metrics_covers(installed_font_metrics(l->cjk), cp))
        return fm_fallback_answer(l, l->cjk, synthesis);
    /* No face has it: the primary font draws its .notdef. */
    if (fm_first_web(l) == NULL) return fm_family_answer(l, l->face[0], synthesis);
    if (synthesis != NULL) *synthesis = fm_first_web(l)->synthesis;
    return fm_first_web(l)->id;
}

FontId font_matching_font_for_character(const FontFallbackList *l, uint32_t cp, FontSynthesis *synthesis)
{
    FontId f = fm_font_for_character(l, cp, synthesis);

    if (synthesis != NULL) {
        synthesis->bold &= l->allowed.bold;
        synthesis->italic &= l->allowed.italic;
    }
    return f;
}
