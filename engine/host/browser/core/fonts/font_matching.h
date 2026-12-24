/* css-fonts-4 §5 "Font Matching Algorithm" over the installed fonts (core/fonts/font_platform.h), as Blink's FontFallbackList,
 * FontSelector and FontCache run it.
 *
 * §5.2 "Matching font styles" iterates "over the font families named by the font-family property", resolving a generic family to
 * "the appropriate font family name to be used" (Chrome's settings for the content language's script) and any other name "among
 * fonts defined via @font-face rules and then among available installed fonts". The `@font-face` half and the load it starts are
 * core/css/css_font_selector.h's, which adds a loaded web face to the list at its family's place. Each installed family gives the
 * one face the platform has nearest the element's weight, width and slope, which is not §5.2's narrowing. A character takes the
 * first face of the list whose character map contains it, the standard font being its last, then for a bold or an italic element
 * the first family's upright regular face, then the platform's font for the character, then the missing glyph of the first
 * available font. */
/* Chrome's synthetic bold (Blink's FontPlatformData synthetic_bold) applies to a family face whose weight is more than 200 below
 * the element's (font_cache_skia.cc CreateFontPlatformData), and to a regular face either fallback step answers when the weight is
 * 600 or more (FallbackOnStandardFontStyle, font_cache_linux.cc PlatformFallbackFontForCharacter). A family without a slanted face
 * is slanted for the slope of `italic` alone, and so is an upright face either fallback step answers. */
/* Named residual. Not covered: Chrome's per-script standard font, which makes the default family (and a family list that matches
 * nothing) the region face for a CJK script. Next diff builds: the initial `font-family` as the standard-font generic rather than
 * the name "Times New Roman", resolved per script here.
 * Absence shows as: Latin text of a `lang="ja"` element with no `font-family` in Liberation Serif where Chrome draws it in Noto
 * Sans CJK JP. */
/* Named residual. Not covered: a character a variation selector asks to be shown as text, which Chrome passes a font of pictures
 * over for. Next diff builds: core/layout/text_run.c's tr_emoji_step asking here for that kind too. Absence shows as: U+231A U+FE0E in
 * colour under a `font-family` that names Noto Color Emoji. */
#ifndef ENGINE_HOST_BROWSER_CORE_FONTS_FONT_MATCHING_H
#define ENGINE_HOST_BROWSER_CORE_FONTS_FONT_MATCHING_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "core/css/css_unicode_range.h"
#include "core/fonts/font_data.h"

/* What an element asks of a family: its computed `font-weight` in [1, 1000] and `font-stretch` in percent, and its `font-style`
   as an angle, 0 for `normal`, FONT_ITALIC_SLOPE for `italic` and an `oblique`'s in degrees. */
typedef struct {
    double weight, width, slope;
} FontRequest;
#define FONT_ITALIC_SLOPE 14.0   /* Blink's kItalicSlopeValue */
#define FONT_REQUEST_NORMAL ((FontRequest){ 400.0, 100.0, 0.0 })

/* A face and how Chrome draws it. */
typedef struct {
    FontId id;
    FontSynthesis synthesis;
} FontFallbackFace;

/* A loaded face of an `@font-face` family of the list, for the characters its rule gives it. */
typedef struct {
    FontId id;
    unsigned before;             /* how many of the list's installed faces come ahead of it */
    FontSynthesis synthesis;
    bool all;                    /* the rule has no unicode-range: every character */
    CssUnicodeRangeSet range;    /* owned; unread where `all` */
} FontFallbackWebFace;

/* The faces a computed `font-family` names, in list order: the distinct installed ones, then the default font, and
   between them the web faces loaded, which font_matching_add_web_face adds. font_fallback_list_free releases it. */
typedef struct {
    unsigned n, cap;
    FontFallbackFace *face;
    bool named;                  /* `face` holds families the list names, not the default font in their absence */
    FontFallbackWebFace *web;
    size_t nweb;
    char *locale;                /* the content language, "" for none */
    FontRequest want;
    FontSynthesis allowed;       /* css-fonts-4 §2.8's `font-synthesis-weight` and -style, which the caller of the walk sets */
    FontId standard;             /* the upright regular face of the list's first family; FONT_ID_NONE where that names none */
} FontFallbackList;

/* §5.2's family walk over `computed_family`, an element's computed `font-family` (css-fonts-4 §2.1, "as specified"), into `*out`,
   for content in language `lang[0, lang_len)` (NULL when unknown) at `want`. A value outside §2.1's grammar is this codebase's
   computed value having gone wrong, and crashes. */
void font_matching_resolve(const char *computed_family, const char *lang, size_t lang_len, FontRequest want,
                           FontFallbackList *out);
void font_fallback_list_free(FontFallbackList *l);
/* Adds the web face `id` after those of `l` already added and after its first `before` installed ones; `range` is moved out of,
   or NULL for every character. */
void font_matching_add_web_face(FontFallbackList *l, FontId id, unsigned before, FontSynthesis synthesis,
                                CssUnicodeRangeSet *range);

/* §5.2's installed half for one item of the family list: the face at `want` of the family a generic family resolves to or a name
   names, for content in `lang`. Exactly one of `generic` and `name` is non-NULL (asserted). False when it names none. */
bool font_matching_installed_family(const char *generic, const char *name, const char *lang, size_t lang_len, FontRequest want,
                                    FontFallbackFace *out);

/* §5.2's first available font: "the first font for which the character U+0020 (space) is not excluded by a unicode-range, given
   the font families in the font-family list (or a user agent's default font if none are available)". A web face still loading is
   not available (Blink's DeterminePrimarySimpleFontData passes it over), and is not in the list. */
FontId font_matching_first_available(const FontFallbackList *l);

/* The face §5.2 renders `cp`, a Unicode scalar value (asserted), with, as the head of this file states. `*synthesis` receives how
   Chrome draws it; NULL for a caller that reads only advances. */
FontId font_matching_font_for_character(const FontFallbackList *l, uint32_t cp, FontSynthesis *synthesis);
/* The face Chrome draws `cps[0, n)` with, one emoji of UTS #51's: the first of the list that has all its characters, with pictures
   of them where a variation selector asks for the emoji (`selected`), then the platform's emoji font. False where neither has
   them, and each character is drawn for itself. */
bool font_matching_font_for_emoji(const FontFallbackList *l, const uint32_t *cps, size_t n, bool selected, FontFallbackFace *out);

#endif
