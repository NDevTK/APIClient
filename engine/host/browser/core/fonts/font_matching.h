/* css-fonts-4 §5 "Font Matching Algorithm" over this user agent's installed fonts (core/fonts/installed_font.h).
 *
 * §5.2 "Matching font styles" iterates "over the font families named by the font-family property", resolving
 * a generic family to "the appropriate font family name to be used" and any other name "among fonts defined
 * via @font-face rules and then among available installed fonts (this may include font aliases)" by §5.1
 * "Localized name matching". The `@font-face` half and the load it starts are core/css/css_font_selector.h's,
 * which adds a loaded web face to the list at its family's place. Each matched family is narrowed to one face by
 * the element's computed `font-weight`, so the family walk gives an ordered set of faces: FontFallbackList,
 * Blink's name for it. A character takes the first face whose character map contains it, then §5.2's "installed
 * font fallback procedure", then the missing glyph of the first available font. */
/* An installed family's face is the one Chrome 155's font manager returns, not §5.2's narrowing, which differs
 * where a page can see it. §5.2 checks weights above a desired weight over 500 first, so a family of a 400 and a
 * 700 face answers 501 with the 700 face. Chrome on Linux asks fontconfig for the nearest weight on fontconfig's
 * scale, onto which Skia maps the CSS weight piecewise-linearly and truncates (SkFontConfigInterface_direct.cpp
 * fcpattern_from_skfontstyle): Liberation Sans, Liberation Serif and DejaVu Sans draw their regular face through
 * weight 549.75 and their bold face from 550, where the two are equidistant (Chrome for Testing 155.0.8059.84,
 * paint6-chrome/weight.html under the oracle fontconfig). For a weight of at least Blink's kBoldThreshold, 600,
 * a character the family faces lack takes the first family's regular face, and character fallback takes the
 * fallback family's regular face whatever the weight (Chrome 155 draws U+2031 in a bold Liberation Sans run at
 * DejaVu Sans's regular advance; paint6-chrome/fallback.html). */
/* The content language (core/dom/element_language.h) takes part as Chrome 155's does on Linux, measured with the
 * pinned Noto Sans CJK collection as its only face for these scripts: Blink's LocaleToScriptCodeForFontSelection
 * (core/fonts/locale_to_script_mapping.h) gives the script, and Japanese, Korean, Simplified or Traditional Han
 * picks the matching region face (the Hong Kong one is reached only by name). That face answers `sans-serif`, the
 * Japanese Mono face answers `monospace` for Japanese, and the installed fallback asks the region face first; for
 * any other language it asks the Japanese face last. */
/* Named residual. Not covered: Chrome's per-script standard font, which makes the default family (and a family
 * list that matches nothing, such as `fantasy`) the region face for a CJK script. Next diff builds: the initial
 * `font-family` as the standard-font generic rather than the name "Times New Roman", resolved per script here.
 * Absence shows as: Latin text of a `lang="ja"` element with no `font-family` drawn in Liberation Serif where
 * Chrome draws it in Noto Sans CJK JP. */
/* Chrome's synthetic bold (Blink's FontPlatformData synthetic_bold) applies to a family face whose weight is
 * more than 200 below the element's (font_cache_skia.cc CreateFontPlatformData), and to the face either fallback
 * step answers when the weight is 600 or more (font_cache_skia.cc FallbackOnStandardFontStyle,
 * font_cache_linux.cc). It thickens the outline and leaves every advance as the face's (Chrome 155 draws a
 * Noto Sans CJK run at weights 400 and 700 at one width). */
/* A slope over 0 asks fontconfig for a slanted face, which counts ahead of the weight, so a family of upright and italic
 * faces answers `oblique 1deg` with an italic one and an angle under 0 with an upright one. A family without one is slanted
 * for the slope of `italic` alone (font_cache_skia.cc CreateFontPlatformData), and so is what either fallback step
 * answers, whose first asks the family's upright regular face for that slope as for a bold weight. */
/* Named residual. Not covered: `font-width` selection, since no installed family has a condensed or expanded face. Next
 * diff builds: the width in the family's face choice with the first such face. Absence shows as: nothing today, and with
 * such a face installed, text of `font-stretch: condensed` in the normal one. */
#ifndef ENGINE_HOST_BROWSER_CORE_FONTS_FONT_MATCHING_H
#define ENGINE_HOST_BROWSER_CORE_FONTS_FONT_MATCHING_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "core/css/css_unicode_range.h"
#include "core/fonts/font_data.h"
#include "core/fonts/installed_font.h"

/* A loaded face of an `@font-face` family of the list, for the characters its rule gives it. */
typedef struct {
    FontId id;
    unsigned before;             /* how many of the list's installed faces come ahead of it */
    FontSynthesis synthesis;
    bool all;                    /* the rule has no unicode-range: every character */
    CssUnicodeRangeSet range;    /* owned; unread where `all` */
} FontFallbackWebFace;

/* The faces a computed `font-family` names, in list order: the distinct installed ones, or the default font alone when
   it names none, and between them the web faces loaded, which font_matching_add_web_face adds. An installed face appears
   once, so `face` is bounded by the installed set, not by the family list. font_fallback_list_free releases it. */
typedef struct {
    unsigned n;
    InstalledFont face[INSTALLED_FONT_COUNT];
    bool named;   /* `face` holds families the list names, not the default font in their absence */
    FontFallbackWebFace *web;
    size_t nweb;
    /* The Noto Sans CJK face of the content language's script, and whether that script is a CJK one (which
       puts the face first in the installed fallback). */
    InstalledFont cjk;
    bool cjk_language;
    /* The computed `font-weight` the families were narrowed by, and the regular face of the list's first
       family, which a weight of at least 600 and the slope of `italic` ask before character fallback (INSTALLED_FONT_COUNT when the
       first item names no installed family). */
    double weight;
    double slope;             /* the computed `font-style` as an angle (font_matching_resolve) */
    FontSynthesis allowed;    /* css-fonts-4 §2.8's `font-synthesis-weight` and -style, which the caller of the walk sets */
    InstalledFont standard;
} FontFallbackList;

/* §5.2's family walk over `computed_family`, an element's computed `font-family` (css-fonts-4 §2.1, "as
   specified"), into `*out`, for content in language `lang[0, lang_len)` (NULL when unknown) at computed
   `font-weight` `weight` (§2.2, [1, 1000], asserted) and `font-style` `slope`: 0 for `normal`, FONT_ITALIC_SLOPE for
   `italic`, an `oblique`'s angle in degrees. A value outside §2.1's grammar is this codebase's
   computed value having gone wrong, and crashes. */
#define FONT_ITALIC_SLOPE 14.0   /* Blink's kItalicSlopeValue */
void font_matching_resolve(const char *computed_family, const char *lang, size_t lang_len, double weight, double slope,
                           FontFallbackList *out);
void font_fallback_list_free(FontFallbackList *l);
/* Adds the web face `id` after those of `l` already added and after its first `before` installed ones; `range` is moved
   out of, or NULL for every character. */
void font_matching_add_web_face(FontFallbackList *l, FontId id, unsigned before, FontSynthesis synthesis,
                                CssUnicodeRangeSet *range);

/* §5.2's installed half for one item of the family list: the face, at `weight` and `slope` (as font_matching_resolve's),
   of the family a generic family resolves to or a family name or alias names by §5.1, for content in `lang`.
   Exactly one of `generic` and `name` is non-NULL (asserted). False when the item names no installed family. */
bool font_matching_installed_family(const char *generic, const char *name, const char *lang, size_t lang_len,
                                    double weight, double slope, InstalledFont *out);

/* css-fonts-4 §4.3.3.1 "Local font fallback": the installed face a `local()` item names. A face's full name
   only, by §5.1's caseless match; an alias is a `font-family` substitution and names no face. */
bool font_matching_installed_face_named(const char *name, InstalledFont *out);

/* §5.2's first available font: "the first font for which the character U+0020 (space) is not excluded by a
   unicode-range, given the font families in the font-family list (or a user agent's default font if none are
   available)". A web face still loading is not available (Blink's DeterminePrimarySimpleFontData passes it over), and
   is not in the list. */
FontId font_matching_first_available(const FontFallbackList *l);

/* The face §5.2 renders `cp` with: the first face of `l` whose character map contains it, else at a weight of
   600 or more or the slope of `italic` `l`'s standard face if it does, else the installed font fallback, else the first available font,
   whose .notdef is §5.2's "missing character glyph from a default font". `*synthesis` receives how
   Chrome draws it; NULL for a caller that reads only advances, which it leaves unchanged.
   `cp` is a Unicode scalar value (asserted). */
FontId font_matching_font_for_character(const FontFallbackList *l, uint32_t cp, FontSynthesis *synthesis);

#endif
