/* See font_matching.h. */
#include <stdbool.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include <lexbor/core/base.h>
#include <unicode/uchar.h>

#include "check.h"
#include "core/css/css_font_family.h"
#include "core/fonts/font_matching.h"
#include "core/fonts/font_platform.h"
#include "core/fonts/locale_to_script_mapping.h"
#include "core/intl/intl_environment.h"

/* Chrome's font settings on Linux (chrome/app/resources/locale_settings_linux.grd at 159.0.8154.112): the family each generic
   names for content of a script, one of a list the first the platform has, or the first of all where it has none. A script with
   no row of its own takes USCRIPT_COMMON's, as GenericFontFamilySettings::GenericFontFamilyForScript has it. A generic with no
   setting (`emoji`, `ui-serif` and its kin) is asked of the platform by its keyword, which fontconfig may know as an alias. */
static const struct { const char *generic; UScriptCode script; const char *family[4]; } FM_SETTINGS[] = {
    { "serif", USCRIPT_COMMON, { "Times New Roman" } },
    { "sans-serif", USCRIPT_COMMON, { "Arial" } },
    { "monospace", USCRIPT_COMMON, { "Monospace" } },
    { "cursive", USCRIPT_COMMON, { "Comic Sans MS" } },
    { "fantasy", USCRIPT_COMMON, { "Impact" } },
    { "math", USCRIPT_COMMON, { "Latin Modern Math" } },
    { "monospace", USCRIPT_KATAKANA_OR_HIRAGANA, { "Noto Sans Mono CJK JP" } },
    { "serif", USCRIPT_KATAKANA_OR_HIRAGANA, { "Noto Serif JP", "Noto Serif CJK JP", "Times New Roman" } },
    { "sans-serif", USCRIPT_KATAKANA_OR_HIRAGANA, { "Noto Sans JP", "Noto Sans CJK JP", "Arial" } },
    { "serif", USCRIPT_HANGUL, { "Noto Serif KR", "Noto Serif CJK KR", "Times New Roman" } },
    { "sans-serif", USCRIPT_HANGUL, { "Noto Sans KR", "Noto Sans CJK KR", "Arial" } },
    { "serif", USCRIPT_SIMPLIFIED_HAN, { "Noto Serif SC", "Noto Serif CJK SC", "Times New Roman" } },
    { "sans-serif", USCRIPT_SIMPLIFIED_HAN, { "Noto Sans SC", "Noto Sans CJK SC", "Arial" } },
    { "serif", USCRIPT_TRADITIONAL_HAN, { "Noto Serif TC", "Noto Serif CJK TC", "Times New Roman" } },
    { "sans-serif", USCRIPT_TRADITIONAL_HAN, { "Noto Sans TC", "Noto Sans CJK TC", "Arial" } },
    { "monospace", USCRIPT_DEVANAGARI, { "Noto Sans Mono" } },
    { "serif", USCRIPT_DEVANAGARI, { "Noto Serif Devanagari" } },
    { "sans-serif", USCRIPT_DEVANAGARI, { "Noto Sans Devanagari" } },
};

/* The standard font's setting, §5.2's "user agent's default font if none are available". */
#define FM_STANDARD "Times New Roman"

/* Blink's kBoldThreshold: the weight from which the two fallback steps take a regular face (font_matching.h), and the most its
   kItalicThreshold leaves an italic. */
#define FM_BOLD_THRESHOLD 600
#define FM_ITALIC_THRESHOLD 20.0

/* FontDescription::SkiaFontStyle: a condensed width of any degree asks for a semi-condensed face there. */
static FontPlatformStyle fm_style(FontRequest q)
{
    FontPlatformStyle s = { (int)q.weight, FONT_WIDTH_NORMAL, FONT_SLANT_UPRIGHT };

    DCHECKF(q.weight >= 1.0 && q.weight <= 1000.0, "a computed font-weight %g is outside css-fonts-4 §2.2's [1, 1000]", q.weight);
    if (q.width <= 87.5) s.width = 4;
    if (q.width >= 112.5) s.width = 6;
    if (q.width >= 125.0) s.width = 7;
    if (q.width >= 150.0) s.width = 8;
    if (q.width >= 200.0) s.width = 9;
    if (q.slope > 0.0) s.slant = q.slope <= FM_ITALIC_THRESHOLD ? FONT_SLANT_ITALIC : FONT_SLANT_OBLIQUE;
    return s;
}

/* Blink's AlternateFamilyName: the name a family the platform has not is asked for by instead, NULL for none. */
static const char *fm_alternate(const char *name)
{
    static const char *const PAIR[][2] = { { "Courier", "Courier New" }, { "Times", "Times New Roman" }, { "Arial", "Helvetica" } };

    for (size_t i = 0; i < sizeof PAIR / sizeof PAIR[0]; i++)
        for (int k = 0; k < 2; k++)
            if (strcasecmp(name, PAIR[i][k]) == 0) return PAIR[i][1 - k];
    return NULL;
}

static bool fm_platform_family(const char *name, FontPlatformStyle style, FontPlatformFace *out)
{
    const char *other;

    if (font_platform_match(name, style, out)) return true;
    other = fm_alternate(name);
    return other != NULL && font_platform_match(other, style, out);
}

/* The family `generic` names for content of `script`. */
static const char *fm_generic(const char *generic, UScriptCode script)
{
    static const FontPlatformStyle REGULAR = { 400, FONT_WIDTH_NORMAL, FONT_SLANT_UPRIGHT };
    FontPlatformFace unused;

    if (strcmp(generic, "system-ui") == 0) return font_platform_system_family();
    for (int own = 1; own >= 0; own--)
        for (size_t i = 0; i < sizeof FM_SETTINGS / sizeof FM_SETTINGS[0]; i++) {
            const char *const *family = FM_SETTINGS[i].family;

            if (FM_SETTINGS[i].script != (own ? script : USCRIPT_COMMON) || strcmp(FM_SETTINGS[i].generic, generic) != 0) continue;
            for (int k = 0; family[1] != NULL && family[k] != NULL; k++)
                if (font_platform_match(family[k], REGULAR, &unused)) return family[k];
            return family[0];
        }
    return generic;
}

/* One item of the list: exactly one of `generic` and `name` is non-NULL. A generic whose setting names no family there is is asked by
   its keyword, as FontFallbackList::GetFontData asks FontCache after its FontSelector. */
static bool fm_item(const char *generic, const char *name, UScriptCode script, FontPlatformStyle style, FontPlatformFace *out)
{
    if (generic != NULL && fm_platform_family(fm_generic(generic, script), style, out)) return true;
    return fm_platform_family(generic != NULL ? generic : name, style, out);
}

/* `face` as the family walk answers it (CreateFontPlatformData). */
static FontFallbackFace fm_family_face(FontPlatformFace face, FontRequest want)
{
    return (FontFallbackFace){ face.id, { want.weight > 200.0 + face.style.weight,
                                          want.slope == FONT_ITALIC_SLOPE && face.style.slant == FONT_SLANT_UPRIGHT } };
}

static UScriptCode fm_script(const char *lang, size_t len)
{
    return locale_to_script_code_for_font_selection(lang, lang == NULL ? 0 : len);
}

bool font_matching_installed_family(const char *generic, const char *name, const char *lang, size_t lang_len, FontRequest want,
                                    FontFallbackFace *out)
{
    FontPlatformFace face;

    DCHECK((generic != NULL) != (name != NULL) && out != NULL,
           "css-fonts-4 §2.1's list item is exactly one of a generic family and a family name");
    if (!fm_item(generic, name, fm_script(lang, lang_len), fm_style(want), &face)) return false;
    *out = fm_family_face(face, want);
    return true;
}

static void fm_push(FontFallbackList *l, FontFallbackFace face)
{
    for (unsigned k = 0; k < l->n; k++)
        if (l->face[k].id == face.id) return;
    if (l->n == l->cap) {
        l->cap = l->cap ? 2 * l->cap : 4;
        l->face = lexbor_realloc(l->face, l->cap * sizeof *l->face);
        CHECK(l->face != NULL, "out of memory holding a fallback list");
    }
    l->face[l->n++] = face;
}

void font_matching_resolve(const char *computed_family, const char *lang, size_t lang_len, FontRequest want,
                           FontFallbackList *out)
{
    const FontPlatformStyle style = fm_style(want), regular = fm_style(FONT_REQUEST_NORMAL);
    const UScriptCode script = fm_script(lang, lang_len);
    CssFontFamilyList list = { 0 };
    FontPlatformFace face;
    bool parsed;

    DCHECK(computed_family != NULL && out != NULL, "css-fonts-4 §5.2's family walk was asked of no value");
    *out = (FontFallbackList){ .want = want, .allowed = { true, true }, .standard = FONT_ID_NONE };
    if (lang == NULL) lang_len = 0;
    out->locale = lexbor_malloc(lang_len + 1);
    CHECK(out->locale != NULL, "out of memory holding a fallback list's language");
    if (lang_len != 0) memcpy(out->locale, lang, lang_len);
    out->locale[lang_len] = '\0';
    parsed = css_font_family_list(computed_family, &list);
    DCHECKF(parsed, "an element's computed `font-family` `%s` is outside css-fonts-4 §2.1's grammar. Its "
            "computed value is its specified value, which the cascade parsed by that grammar, so this is a "
            "derivation that let a value through which it should have refused", computed_family);
    for (size_t i = 0; i < list.n; i++) {
        if (i == 0 && fm_item(list.v[i].generic, list.v[i].name, script, regular, &face)) out->standard = face.id;
        if (fm_item(list.v[i].generic, list.v[i].name, script, style, &face)) fm_push(out, fm_family_face(face, want));
    }
    css_font_family_list_free(&list);
    /* The standard font ends every list, before the platform is asked for a character, and is all of one that matched nothing. */
    out->named = out->n != 0;
    if (fm_platform_family(FM_STANDARD, style, &face) || (!out->named && font_platform_match("sans", style, &face)))
        fm_push(out, fm_family_face(face, want));
    CHECK(out->n != 0, "the platform has no font at all: neither the standard one nor the one it gives any name");
}

void font_fallback_list_free(FontFallbackList *l)
{
    for (size_t i = 0; i < l->nweb; i++) css_unicode_range_free(&l->web[i].range);
    lexbor_free(l->web);
    lexbor_free(l->face);
    lexbor_free(l->locale);
    l->web = NULL;
    l->face = NULL;
    l->locale = NULL;
    l->nweb = 0;
    l->n = l->cap = 0;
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

    DCHECK(l != NULL && l->n > 0, "a fallback list holds no face, where font_matching_resolve gives one that matched nothing the "
                                  "default font");
    w = fm_first_web(l);
    return w != NULL ? w->id : l->face[0].id;
}

static bool fm_covers(FontId f, uint32_t cp) { return open_type_metrics_covers(font_data_metrics(f), cp); }

/* The face for `cp` after every one of the list, false for none (FontCache::FallbackFontForCharacter): a private use character
   and a noncharacter are asked of no other font. */
static bool fm_fallback(const FontFallbackList *l, uint32_t cp, FontFallbackFace *out)
{
    const bool bold = l->want.weight >= FM_BOLD_THRESHOLD, italic = l->want.slope == FONT_ITALIC_SLOPE;
    FontPlatformFace face;

    if (u_charType((UChar32)cp) == U_PRIVATE_USE_CHAR || U_IS_UNICODE_NONCHAR(cp)) return false;
    /* FallbackOnStandardFontStyle. */
    if ((bold || italic) && l->standard != FONT_ID_NONE && fm_covers(l->standard, cp)) {
        *out = (FontFallbackFace){ l->standard, { bold, italic } };
        return true;
    }
    /* FontDescription::LocaleOrDefault, and font_fallback_linux.cc's IsFontBold. */
    if (!font_platform_fallback(cp, l->locale[0] != '\0' ? l->locale : INTL_DEFAULT_LOCALE, &face)) return false;
    *out = (FontFallbackFace){ face.id, { bold && face.style.weight < 700, italic && face.style.slant == FONT_SLANT_UPRIGHT } };
    return true;
}

/* Whether `f`, the web face `web` where it is one, draws `cps[0, n)`, an emoji's joiner, selectors and tags aside, with pictures
   where `pictures`. */
static bool fm_draws(FontId f, const FontFallbackWebFace *web, const uint32_t *cps, size_t n, bool pictures)
{
    size_t len;
    unsigned index;

    if (pictures && font_data_pictures(f, &len, &index) == NULL) return false;
    for (size_t i = 0; i < n; i++) {
        if (n > 1 && (cps[i] == 0x200D || cps[i] == 0xFE0F || (cps[i] >= 0xE0020 && cps[i] <= 0xE007F))) continue;
        if ((web != NULL && !fm_web_has(web, cps[i])) || !fm_covers(f, cps[i])) return false;
    }
    return true;
}

/* The first face of the list that does. */
static bool fm_listed(const FontFallbackList *l, const uint32_t *cps, size_t n, bool pictures, FontFallbackFace *out)
{
    size_t w = 0;

    for (unsigned i = 0; i <= l->n; i++) {
        for (; w < l->nweb && (l->web[w].before <= i || !l->named); w++) {
            *out = (FontFallbackFace){ l->web[w].id, l->web[w].synthesis };
            if (fm_draws(out->id, &l->web[w], cps, n, pictures)) return true;
        }
        if (i < l->n && fm_draws((*out = l->face[i]).id, NULL, cps, n, pictures)) return true;
    }
    return false;
}

static FontFallbackFace fm_font_for_character(const FontFallbackList *l, uint32_t cp)
{
    FontFallbackFace out;

    DCHECK(cp <= 0x10FFFF && !(cp >= 0xD800 && cp <= 0xDFFF),
           "css-fonts-4 §5.2 was asked for a face for something that is not a Unicode scalar value");
    if (fm_listed(l, &cp, 1, false, &out)) return out;
    if (fm_fallback(l, cp, &out)) return out;
    /* No font has it: the primary one draws its .notdef. */
    if (fm_first_web(l) == NULL) return l->face[0];
    return (FontFallbackFace){ fm_first_web(l)->id, fm_first_web(l)->synthesis };
}

FontId font_matching_font_for_character(const FontFallbackList *l, uint32_t cp, FontSynthesis *synthesis)
{
    const FontFallbackFace f = fm_font_for_character(l, cp);

    if (synthesis != NULL) *synthesis = (FontSynthesis){ f.synthesis.bold && l->allowed.bold, f.synthesis.italic && l->allowed.italic };
    return f.id;
}

bool font_matching_font_for_emoji(const FontFallbackList *l, const uint32_t *cps, size_t n, bool selected, FontFallbackFace *out)
{
    FontPlatformFace face;

    if (!fm_listed(l, cps, n, selected, out)) {
        /* PlatformFallbackFontForCharacter asks for uchar::kFamily whatever the emoji is. */
        if (!font_platform_fallback(0x1F46A, "und-Zsye", &face) || !fm_draws(face.id, NULL, cps, n, true)) return false;
        *out = (FontFallbackFace){ face.id, { false, l->want.slope == FONT_ITALIC_SLOPE && face.style.slant == FONT_SLANT_UPRIGHT } };
    }
    out->synthesis.bold &= l->allowed.bold;
    out->synthesis.italic &= l->allowed.italic;
    return true;
}
