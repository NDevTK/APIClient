/* What css-text-4 §6 "Line Breaking and Word Boundaries"' properties do to [UAX14]'s answer: `line-break`,
 * `word-break`, `hyphens` and `overflow-wrap` with its alias `word-wrap`. core/layout/line_break.h answers the
 * annex's rules over the classes `line_break_tailored_class` gives, and `line_break_tailor` then decides each
 * boundary the properties move. UAX14 §8 "Customization" is the annex's side of the same statement.
 * The section leaves which characters break to the user agent, so each choice is Chrome 159.0.8154.112's, measured
 * there over every pair of a set of characters of each class (engine/host/fixture/linebreaks.h).
 *
 * Named residual. Not covered: `hyphens: auto` is `manual`, as in a Chrome with no hyphenation dictionary for the
 * language; `word-break: auto-phrase` is `normal`, as Chrome's is outside Japanese; css-text-4 §6.3.2's
 * `hyphenate-character` is `auto`. Next diff builds: hyphenation patterns, a Japanese phrase model and that
 * property. Absence shows as: an English word Chrome hyphenates staying whole, or Japanese breaking inside a phrase. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_LINE_BREAK_TAILORING_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_LINE_BREAK_TAILORING_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "core/layout/line_break.h"

/* css-text-4 §6.2 "Line Breaking Strictness: the line-break property". */
typedef enum {
    LINE_BREAK_AUTO = 0,
    LINE_BREAK_LOOSE,
    LINE_BREAK_NORMAL,
    LINE_BREAK_STRICT,
    LINE_BREAK_ANYWHERE
} LineBreakStrictness;

/* css-text-4 §6.1 "Breaking Rules for Letters: the word-break property", less `break-word`, which is
   `overflow-wrap: anywhere`. */
typedef enum { WORD_BREAK_NORMAL = 0, WORD_BREAK_BREAK_ALL, WORD_BREAK_KEEP_ALL } WordBreakRule;

/* css-text-4 §6.4 "Overflow Wrapping: the overflow-wrap (word-wrap) property": whether a line with no other break may
   break anywhere, and whether those places are breaks for the min-content size ("Soft wrap opportunities introduced
   by anywhere are considered when calculating min-content intrinsic sizes", those by `break-word` are not). */
typedef enum { OVERFLOW_WRAP_NORMAL = 0, OVERFLOW_WRAP_BREAK_WORD, OVERFLOW_WRAP_ANYWHERE } OverflowWrapRule;

/* The content languages §6.2 names its Chinese and Japanese rules for. OTHER is every other and none. */
typedef enum { LINE_BREAK_LANGUAGE_OTHER = 0, LINE_BREAK_LANGUAGE_ZH, LINE_BREAK_LANGUAGE_JA, LINE_BREAK_LANGUAGE_KO } LineBreakLanguage;

/* One inline box's answers, held on each of its characters: a LineBreakStrictness, a WordBreakRule, an
   OverflowWrapRule, a LineBreakLanguage and whether `hyphens` lets U+00AD be a break. */
typedef struct {
    uint8_t strictness, word, overflow, language;
    bool soft_hyphens;
} LineBreakStyle;

/* The language of a BCP 47 tag's `len` bytes, by its primary subtag. */
LineBreakLanguage line_break_language(const char *tag, size_t len);

/* `cp`'s class under `s`: the annex's LB1 leaves CJ to such "criteria", and §6.2 moves others. */
LineBreakClass line_break_tailored_class(const LineBreakStyle *s, uint32_t cp);
/* Whether that class, or the boundaries beside `cp`, depend on `language`, so a caller resolves it only for them. */
bool line_break_reads_language(uint32_t cp);

/* The action before `cps[i]`, 0 < i < count, given the annex's over those classes. `s` is the style of `cps[i - 1]`.
   A mandatory break stays one. */
LineBreakAction line_break_tailor(const LineBreakStyle *s, const uint32_t *cps, size_t count, size_t i,
                                  LineBreakAction action);

#endif
