/* css-counter-styles-3 §2.2's counter representation. See counter_style.h. */
#include <limits.h>
#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/base.h>
#include <lexbor/css/value.h>
#include <lexbor/css/value/const.h>

#include "check.h"
#include "core/css/counter_style.h"
#include "core/css/css_author_sheets.h"
#include "core/css/css_counter_style_descriptors.h"
#include "core/css/css_layer_order.h"
#include "core/css/css_style_declaration.h"   /* cssom_author_sheets, the descriptor block reader */
#include "core/dom/pseudo_element.h"
#include "core/dom/shadow_root.h"

/* §3.1 "Counter algorithms: the system descriptor"'s systems, and the algorithms Chrome's user-agent styles
   name with an `-internal-` system: §7's complex styles, and Chrome's own extension of `armenian`,
   `lower-armenian` and `hebrew` past §6's ranges. */
typedef enum {
    CS_SYSTEM_CYCLIC,
    CS_SYSTEM_FIXED,
    CS_SYSTEM_SYMBOLIC,
    CS_SYSTEM_ALPHABETIC,
    CS_SYSTEM_NUMERIC,
    CS_SYSTEM_ADDITIVE,
    CS_SYSTEM_UPPER_ARMENIAN,
    CS_SYSTEM_LOWER_ARMENIAN,
    CS_SYSTEM_HEBREW,
    CS_SYSTEM_SIMP_CHINESE_INFORMAL,
    CS_SYSTEM_SIMP_CHINESE_FORMAL,
    CS_SYSTEM_TRAD_CHINESE_INFORMAL,
    CS_SYSTEM_TRAD_CHINESE_FORMAL,
    CS_SYSTEM_KOREAN_HANGUL_FORMAL,
    CS_SYSTEM_KOREAN_HANJA_INFORMAL,
    CS_SYSTEM_KOREAN_HANJA_FORMAL,
    CS_SYSTEM_ETHIOPIC_NUMERIC
} CounterStyleSystem;

/* §3.8's additive tuple. */
typedef struct {
    unsigned weight;
    const char *symbol;
} CounterStyleAdditive;

/* A counter style's descriptors with every `extends` resolved (§3.1.7): §3.1's system with its `symbols` or
   `additive-symbols` and fixed's first symbol value, §3.2's negative, §3.3 and §3.4's prefix and suffix, §3.5's
   range (`ranged` false for `auto`), §3.6's pad and §3.7's fallback, by name. */
typedef struct {
    const char *name;
    CounterStyleSystem system;
    const char *const *symbols;
    size_t n_symbols;
    const CounterStyleAdditive *additive;
    size_t n_additive;
    int first_symbol_value;
    const char *negative_prefix, *negative_suffix;
    const char *prefix, *suffix;
    bool ranged;
    int range_lo, range_hi;
    unsigned pad_length;
    const char *pad_symbol;
    const char *fallback;
} CounterStyle;

/* Chrome 155.0.8059.84's user-agent counter styles, ua_counter_style_map.cc's descriptors with each `extends`
   resolved, sorted by name. They are §6's and §7's styles with Chrome's departures: `armenian`,
   `lower-armenian` and `hebrew` run Chrome's own algorithms over wider ranges, the Korean and Chinese styles
   take every integer, `square` is U+25A0, and seven styles of Chrome's own are added (ethiopic-halehame and its
   three variants, hangul, hangul-consonant, urdu). */
static const char *const CS_SYM_ARABIC_INDIC[] = { "\xd9\xa0", "\xd9\xa1", "\xd9\xa2", "\xd9\xa3", "\xd9\xa4", "\xd9\xa5", "\xd9\xa6", "\xd9\xa7", "\xd9\xa8", "\xd9\xa9" };
static const char *const CS_SYM_BENGALI[] = { "\xe0\xa7\xa6", "\xe0\xa7\xa7", "\xe0\xa7\xa8", "\xe0\xa7\xa9", "\xe0\xa7\xaa", "\xe0\xa7\xab", "\xe0\xa7\xac", "\xe0\xa7\xad", "\xe0\xa7\xae", "\xe0\xa7\xaf" };
static const char *const CS_SYM_CAMBODIAN[] = { "\xe1\x9f\xa0", "\xe1\x9f\xa1", "\xe1\x9f\xa2", "\xe1\x9f\xa3", "\xe1\x9f\xa4", "\xe1\x9f\xa5", "\xe1\x9f\xa6", "\xe1\x9f\xa7", "\xe1\x9f\xa8", "\xe1\x9f\xa9" };
static const char *const CS_SYM_CIRCLE[] = { "\xe2\x97\xa6" };
static const char *const CS_SYM_CJK_DECIMAL[] = { "\xe3\x80\x87", "\xe4\xb8\x80", "\xe4\xba\x8c", "\xe4\xb8\x89", "\xe5\x9b\x9b", "\xe4\xba\x94", "\xe5\x85\xad", "\xe4\xb8\x83", "\xe5\x85\xab", "\xe4\xb9\x9d" };
static const char *const CS_SYM_CJK_EARTHLY_BRANCH[] = { "\xe5\xad\x90", "\xe4\xb8\x91", "\xe5\xaf\x85", "\xe5\x8d\xaf", "\xe8\xbe\xb0", "\xe5\xb7\xb3", "\xe5\x8d\x88", "\xe6\x9c\xaa", "\xe7\x94\xb3", "\xe9\x85\x89", "\xe6\x88\x8c", "\xe4\xba\xa5" };
static const char *const CS_SYM_CJK_HEAVENLY_STEM[] = { "\xe7\x94\xb2", "\xe4\xb9\x99", "\xe4\xb8\x99", "\xe4\xb8\x81", "\xe6\x88\x8a", "\xe5\xb7\xb1", "\xe5\xba\x9a", "\xe8\xbe\x9b", "\xe5\xa3\xac", "\xe7\x99\xb8" };
static const char *const CS_SYM_DECIMAL[] = { "0", "1", "2", "3", "4", "5", "6", "7", "8", "9" };
static const char *const CS_SYM_DEVANAGARI[] = { "\xe0\xa5\xa6", "\xe0\xa5\xa7", "\xe0\xa5\xa8", "\xe0\xa5\xa9", "\xe0\xa5\xaa", "\xe0\xa5\xab", "\xe0\xa5\xac", "\xe0\xa5\xad", "\xe0\xa5\xae", "\xe0\xa5\xaf" };
static const char *const CS_SYM_DISC[] = { "\xe2\x80\xa2" };
static const char *const CS_SYM_DISCLOSURE_CLOSED[] = { "\xe2\x96\xb8" };
static const char *const CS_SYM_DISCLOSURE_OPEN[] = { "\xe2\x96\xbe" };
static const char *const CS_SYM_ETHIOPIC_HALEHAME[] = { "\xe1\x88\x80", "\xe1\x88\x88", "\xe1\x88\x90", "\xe1\x88\x98", "\xe1\x88\xa0", "\xe1\x88\xa8", "\xe1\x88\xb0", "\xe1\x89\x80", "\xe1\x89\xa0", "\xe1\x89\xb0", "\xe1\x8a\x80", "\xe1\x8a\x90", "\xe1\x8a\xa0", "\xe1\x8a\xa8", "\xe1\x8b\x88", "\xe1\x8b\x90", "\xe1\x8b\x98", "\xe1\x8b\xa8", "\xe1\x8b\xb0", "\xe1\x8c\x88", "\xe1\x8c\xa0", "\xe1\x8c\xb0", "\xe1\x8c\xb8", "\xe1\x8d\x80", "\xe1\x8d\x88", "\xe1\x8d\x90" };
static const char *const CS_SYM_ETHIOPIC_HALEHAME_AM[] = { "\xe1\x88\x80", "\xe1\x88\x88", "\xe1\x88\x90", "\xe1\x88\x98", "\xe1\x88\xa0", "\xe1\x88\xa8", "\xe1\x88\xb0", "\xe1\x88\xb8", "\xe1\x89\x80", "\xe1\x89\xa0", "\xe1\x89\xb0", "\xe1\x89\xb8", "\xe1\x8a\x80", "\xe1\x8a\x90", "\xe1\x8a\x98", "\xe1\x8a\xa0", "\xe1\x8a\xa8", "\xe1\x8a\xb8", "\xe1\x8b\x88", "\xe1\x8b\x90", "\xe1\x8b\x98", "\xe1\x8b\xa0", "\xe1\x8b\xa8", "\xe1\x8b\xb0", "\xe1\x8c\x80", "\xe1\x8c\x88", "\xe1\x8c\xa0", "\xe1\x8c\xa8", "\xe1\x8c\xb0", "\xe1\x8c\xb8", "\xe1\x8d\x80", "\xe1\x8d\x88", "\xe1\x8d\x90" };
static const char *const CS_SYM_ETHIOPIC_HALEHAME_TI_ER[] = { "\xe1\x88\x80", "\xe1\x88\x88", "\xe1\x88\x90", "\xe1\x88\x98", "\xe1\x88\xa8", "\xe1\x88\xb0", "\xe1\x88\xb8", "\xe1\x89\x80", "\xe1\x89\x90", "\xe1\x89\xa0", "\xe1\x89\xb0", "\xe1\x89\xb8", "\xe1\x8a\x90", "\xe1\x8a\x98", "\xe1\x8a\xa0", "\xe1\x8a\xa8", "\xe1\x8a\xb8", "\xe1\x8b\x88", "\xe1\x8b\x90", "\xe1\x8b\x98", "\xe1\x8b\xa0", "\xe1\x8b\xa8", "\xe1\x8b\xb0", "\xe1\x8c\x80", "\xe1\x8c\x88", "\xe1\x8c\xa0", "\xe1\x8c\xa8", "\xe1\x8c\xb0", "\xe1\x8c\xb8", "\xe1\x8d\x88", "\xe1\x8d\x90" };
static const char *const CS_SYM_ETHIOPIC_HALEHAME_TI_ET[] = { "\xe1\x88\x80", "\xe1\x88\x88", "\xe1\x88\x90", "\xe1\x88\x98", "\xe1\x88\xa0", "\xe1\x88\xa8", "\xe1\x88\xb0", "\xe1\x88\xb8", "\xe1\x89\x80", "\xe1\x89\x90", "\xe1\x89\xa0", "\xe1\x89\xb0", "\xe1\x89\xb8", "\xe1\x8a\x80", "\xe1\x8a\x90", "\xe1\x8a\x98", "\xe1\x8a\xa0", "\xe1\x8a\xa8", "\xe1\x8a\xb8", "\xe1\x8b\x88", "\xe1\x8b\x90", "\xe1\x8b\x98", "\xe1\x8b\xa0", "\xe1\x8b\xa8", "\xe1\x8b\xb0", "\xe1\x8c\x80", "\xe1\x8c\x88", "\xe1\x8c\xa0", "\xe1\x8c\xa8", "\xe1\x8c\xb0", "\xe1\x8c\xb8", "\xe1\x8d\x80", "\xe1\x8d\x88", "\xe1\x8d\x90" };
static const CounterStyleAdditive CS_ADD_GEORGIAN[] = { { 10000, "\xe1\x83\xb5" }, { 9000, "\xe1\x83\xb0" }, { 8000, "\xe1\x83\xaf" }, { 7000, "\xe1\x83\xb4" }, { 6000, "\xe1\x83\xae" }, { 5000, "\xe1\x83\xad" }, { 4000, "\xe1\x83\xac" }, { 3000, "\xe1\x83\xab" }, { 2000, "\xe1\x83\xaa" }, { 1000, "\xe1\x83\xa9" }, { 900, "\xe1\x83\xa8" }, { 800, "\xe1\x83\xa7" }, { 700, "\xe1\x83\xa6" }, { 600, "\xe1\x83\xa5" }, { 500, "\xe1\x83\xa4" }, { 400, "\xe1\x83\xb3" }, { 300, "\xe1\x83\xa2" }, { 200, "\xe1\x83\xa1" }, { 100, "\xe1\x83\xa0" }, { 90, "\xe1\x83\x9f" }, { 80, "\xe1\x83\x9e" }, { 70, "\xe1\x83\x9d" }, { 60, "\xe1\x83\xb2" }, { 50, "\xe1\x83\x9c" }, { 40, "\xe1\x83\x9b" }, { 30, "\xe1\x83\x9a" }, { 20, "\xe1\x83\x99" }, { 10, "\xe1\x83\x98" }, { 9, "\xe1\x83\x97" }, { 8, "\xe1\x83\xb1" }, { 7, "\xe1\x83\x96" }, { 6, "\xe1\x83\x95" }, { 5, "\xe1\x83\x94" }, { 4, "\xe1\x83\x93" }, { 3, "\xe1\x83\x92" }, { 2, "\xe1\x83\x91" }, { 1, "\xe1\x83\x90" } };
static const char *const CS_SYM_GUJARATI[] = { "\xe0\xab\xa6", "\xe0\xab\xa7", "\xe0\xab\xa8", "\xe0\xab\xa9", "\xe0\xab\xaa", "\xe0\xab\xab", "\xe0\xab\xac", "\xe0\xab\xad", "\xe0\xab\xae", "\xe0\xab\xaf" };
static const char *const CS_SYM_GURMUKHI[] = { "\xe0\xa9\xa6", "\xe0\xa9\xa7", "\xe0\xa9\xa8", "\xe0\xa9\xa9", "\xe0\xa9\xaa", "\xe0\xa9\xab", "\xe0\xa9\xac", "\xe0\xa9\xad", "\xe0\xa9\xae", "\xe0\xa9\xaf" };
static const char *const CS_SYM_HANGUL[] = { "\xea\xb0\x80", "\xeb\x82\x98", "\xeb\x8b\xa4", "\xeb\x9d\xbc", "\xeb\xa7\x88", "\xeb\xb0\x94", "\xec\x82\xac", "\xec\x95\x84", "\xec\x9e\x90", "\xec\xb0\xa8", "\xec\xb9\xb4", "\xed\x83\x80", "\xed\x8c\x8c", "\xed\x95\x98" };
static const char *const CS_SYM_HANGUL_CONSONANT[] = { "\xe3\x84\xb1", "\xe3\x84\xb4", "\xe3\x84\xb7", "\xe3\x84\xb9", "\xe3\x85\x81", "\xe3\x85\x82", "\xe3\x85\x85", "\xe3\x85\x87", "\xe3\x85\x88", "\xe3\x85\x8a", "\xe3\x85\x8b", "\xe3\x85\x8c", "\xe3\x85\x8d", "\xe3\x85\x8e" };
static const char *const CS_SYM_HIRAGANA[] = { "\xe3\x81\x82", "\xe3\x81\x84", "\xe3\x81\x86", "\xe3\x81\x88", "\xe3\x81\x8a", "\xe3\x81\x8b", "\xe3\x81\x8d", "\xe3\x81\x8f", "\xe3\x81\x91", "\xe3\x81\x93", "\xe3\x81\x95", "\xe3\x81\x97", "\xe3\x81\x99", "\xe3\x81\x9b", "\xe3\x81\x9d", "\xe3\x81\x9f", "\xe3\x81\xa1", "\xe3\x81\xa4", "\xe3\x81\xa6", "\xe3\x81\xa8", "\xe3\x81\xaa", "\xe3\x81\xab", "\xe3\x81\xac", "\xe3\x81\xad", "\xe3\x81\xae", "\xe3\x81\xaf", "\xe3\x81\xb2", "\xe3\x81\xb5", "\xe3\x81\xb8", "\xe3\x81\xbb", "\xe3\x81\xbe", "\xe3\x81\xbf", "\xe3\x82\x80", "\xe3\x82\x81", "\xe3\x82\x82", "\xe3\x82\x84", "\xe3\x82\x86", "\xe3\x82\x88", "\xe3\x82\x89", "\xe3\x82\x8a", "\xe3\x82\x8b", "\xe3\x82\x8c", "\xe3\x82\x8d", "\xe3\x82\x8f", "\xe3\x82\x90", "\xe3\x82\x91", "\xe3\x82\x92", "\xe3\x82\x93" };
static const char *const CS_SYM_HIRAGANA_IROHA[] = { "\xe3\x81\x84", "\xe3\x82\x8d", "\xe3\x81\xaf", "\xe3\x81\xab", "\xe3\x81\xbb", "\xe3\x81\xb8", "\xe3\x81\xa8", "\xe3\x81\xa1", "\xe3\x82\x8a", "\xe3\x81\xac", "\xe3\x82\x8b", "\xe3\x82\x92", "\xe3\x82\x8f", "\xe3\x81\x8b", "\xe3\x82\x88", "\xe3\x81\x9f", "\xe3\x82\x8c", "\xe3\x81\x9d", "\xe3\x81\xa4", "\xe3\x81\xad", "\xe3\x81\xaa", "\xe3\x82\x89", "\xe3\x82\x80", "\xe3\x81\x86", "\xe3\x82\x90", "\xe3\x81\xae", "\xe3\x81\x8a", "\xe3\x81\x8f", "\xe3\x82\x84", "\xe3\x81\xbe", "\xe3\x81\x91", "\xe3\x81\xb5", "\xe3\x81\x93", "\xe3\x81\x88", "\xe3\x81\xa6", "\xe3\x81\x82", "\xe3\x81\x95", "\xe3\x81\x8d", "\xe3\x82\x86", "\xe3\x82\x81", "\xe3\x81\xbf", "\xe3\x81\x97", "\xe3\x82\x91", "\xe3\x81\xb2", "\xe3\x82\x82", "\xe3\x81\x9b", "\xe3\x81\x99" };
static const CounterStyleAdditive CS_ADD_JAPANESE_FORMAL[] = { { 9000, "\xe4\xb9\x9d\xe9\x98\xa1" }, { 8000, "\xe5\x85\xab\xe9\x98\xa1" }, { 7000, "\xe4\xb8\x83\xe9\x98\xa1" }, { 6000, "\xe5\x85\xad\xe9\x98\xa1" }, { 5000, "\xe4\xbc\x8d\xe9\x98\xa1" }, { 4000, "\xe5\x9b\x9b\xe9\x98\xa1" }, { 3000, "\xe5\x8f\x82\xe9\x98\xa1" }, { 2000, "\xe5\xbc\x90\xe9\x98\xa1" }, { 1000, "\xe5\xa3\xb1\xe9\x98\xa1" }, { 900, "\xe4\xb9\x9d\xe7\x99\xbe" }, { 800, "\xe5\x85\xab\xe7\x99\xbe" }, { 700, "\xe4\xb8\x83\xe7\x99\xbe" }, { 600, "\xe5\x85\xad\xe7\x99\xbe" }, { 500, "\xe4\xbc\x8d\xe7\x99\xbe" }, { 400, "\xe5\x9b\x9b\xe7\x99\xbe" }, { 300, "\xe5\x8f\x82\xe7\x99\xbe" }, { 200, "\xe5\xbc\x90\xe7\x99\xbe" }, { 100, "\xe5\xa3\xb1\xe7\x99\xbe" }, { 90, "\xe4\xb9\x9d\xe6\x8b\xbe" }, { 80, "\xe5\x85\xab\xe6\x8b\xbe" }, { 70, "\xe4\xb8\x83\xe6\x8b\xbe" }, { 60, "\xe5\x85\xad\xe6\x8b\xbe" }, { 50, "\xe4\xbc\x8d\xe6\x8b\xbe" }, { 40, "\xe5\x9b\x9b\xe6\x8b\xbe" }, { 30, "\xe5\x8f\x82\xe6\x8b\xbe" }, { 20, "\xe5\xbc\x90\xe6\x8b\xbe" }, { 10, "\xe5\xa3\xb1\xe6\x8b\xbe" }, { 9, "\xe4\xb9\x9d" }, { 8, "\xe5\x85\xab" }, { 7, "\xe4\xb8\x83" }, { 6, "\xe5\x85\xad" }, { 5, "\xe4\xbc\x8d" }, { 4, "\xe5\x9b\x9b" }, { 3, "\xe5\x8f\x82" }, { 2, "\xe5\xbc\x90" }, { 1, "\xe5\xa3\xb1" }, { 0, "\xe9\x9b\xb6" } };
static const CounterStyleAdditive CS_ADD_JAPANESE_INFORMAL[] = { { 9000, "\xe4\xb9\x9d\xe5\x8d\x83" }, { 8000, "\xe5\x85\xab\xe5\x8d\x83" }, { 7000, "\xe4\xb8\x83\xe5\x8d\x83" }, { 6000, "\xe5\x85\xad\xe5\x8d\x83" }, { 5000, "\xe4\xba\x94\xe5\x8d\x83" }, { 4000, "\xe5\x9b\x9b\xe5\x8d\x83" }, { 3000, "\xe4\xb8\x89\xe5\x8d\x83" }, { 2000, "\xe4\xba\x8c\xe5\x8d\x83" }, { 1000, "\xe5\x8d\x83" }, { 900, "\xe4\xb9\x9d\xe7\x99\xbe" }, { 800, "\xe5\x85\xab\xe7\x99\xbe" }, { 700, "\xe4\xb8\x83\xe7\x99\xbe" }, { 600, "\xe5\x85\xad\xe7\x99\xbe" }, { 500, "\xe4\xba\x94\xe7\x99\xbe" }, { 400, "\xe5\x9b\x9b\xe7\x99\xbe" }, { 300, "\xe4\xb8\x89\xe7\x99\xbe" }, { 200, "\xe4\xba\x8c\xe7\x99\xbe" }, { 100, "\xe7\x99\xbe" }, { 90, "\xe4\xb9\x9d\xe5\x8d\x81" }, { 80, "\xe5\x85\xab\xe5\x8d\x81" }, { 70, "\xe4\xb8\x83\xe5\x8d\x81" }, { 60, "\xe5\x85\xad\xe5\x8d\x81" }, { 50, "\xe4\xba\x94\xe5\x8d\x81" }, { 40, "\xe5\x9b\x9b\xe5\x8d\x81" }, { 30, "\xe4\xb8\x89\xe5\x8d\x81" }, { 20, "\xe4\xba\x8c\xe5\x8d\x81" }, { 10, "\xe5\x8d\x81" }, { 9, "\xe4\xb9\x9d" }, { 8, "\xe5\x85\xab" }, { 7, "\xe4\xb8\x83" }, { 6, "\xe5\x85\xad" }, { 5, "\xe4\xba\x94" }, { 4, "\xe5\x9b\x9b" }, { 3, "\xe4\xb8\x89" }, { 2, "\xe4\xba\x8c" }, { 1, "\xe4\xb8\x80" }, { 0, "\xe3\x80\x87" } };
static const char *const CS_SYM_KANNADA[] = { "\xe0\xb3\xa6", "\xe0\xb3\xa7", "\xe0\xb3\xa8", "\xe0\xb3\xa9", "\xe0\xb3\xaa", "\xe0\xb3\xab", "\xe0\xb3\xac", "\xe0\xb3\xad", "\xe0\xb3\xae", "\xe0\xb3\xaf" };
static const char *const CS_SYM_KATAKANA[] = { "\xe3\x82\xa2", "\xe3\x82\xa4", "\xe3\x82\xa6", "\xe3\x82\xa8", "\xe3\x82\xaa", "\xe3\x82\xab", "\xe3\x82\xad", "\xe3\x82\xaf", "\xe3\x82\xb1", "\xe3\x82\xb3", "\xe3\x82\xb5", "\xe3\x82\xb7", "\xe3\x82\xb9", "\xe3\x82\xbb", "\xe3\x82\xbd", "\xe3\x82\xbf", "\xe3\x83\x81", "\xe3\x83\x84", "\xe3\x83\x86", "\xe3\x83\x88", "\xe3\x83\x8a", "\xe3\x83\x8b", "\xe3\x83\x8c", "\xe3\x83\x8d", "\xe3\x83\x8e", "\xe3\x83\x8f", "\xe3\x83\x92", "\xe3\x83\x95", "\xe3\x83\x98", "\xe3\x83\x9b", "\xe3\x83\x9e", "\xe3\x83\x9f", "\xe3\x83\xa0", "\xe3\x83\xa1", "\xe3\x83\xa2", "\xe3\x83\xa4", "\xe3\x83\xa6", "\xe3\x83\xa8", "\xe3\x83\xa9", "\xe3\x83\xaa", "\xe3\x83\xab", "\xe3\x83\xac", "\xe3\x83\xad", "\xe3\x83\xaf", "\xe3\x83\xb0", "\xe3\x83\xb1", "\xe3\x83\xb2", "\xe3\x83\xb3" };
static const char *const CS_SYM_KATAKANA_IROHA[] = { "\xe3\x82\xa4", "\xe3\x83\xad", "\xe3\x83\x8f", "\xe3\x83\x8b", "\xe3\x83\x9b", "\xe3\x83\x98", "\xe3\x83\x88", "\xe3\x83\x81", "\xe3\x83\xaa", "\xe3\x83\x8c", "\xe3\x83\xab", "\xe3\x83\xb2", "\xe3\x83\xaf", "\xe3\x82\xab", "\xe3\x83\xa8", "\xe3\x82\xbf", "\xe3\x83\xac", "\xe3\x82\xbd", "\xe3\x83\x84", "\xe3\x83\x8d", "\xe3\x83\x8a", "\xe3\x83\xa9", "\xe3\x83\xa0", "\xe3\x82\xa6", "\xe3\x83\xb0", "\xe3\x83\x8e", "\xe3\x82\xaa", "\xe3\x82\xaf", "\xe3\x83\xa4", "\xe3\x83\x9e", "\xe3\x82\xb1", "\xe3\x83\x95", "\xe3\x82\xb3", "\xe3\x82\xa8", "\xe3\x83\x86", "\xe3\x82\xa2", "\xe3\x82\xb5", "\xe3\x82\xad", "\xe3\x83\xa6", "\xe3\x83\xa1", "\xe3\x83\x9f", "\xe3\x82\xb7", "\xe3\x83\xb1", "\xe3\x83\x92", "\xe3\x83\xa2", "\xe3\x82\xbb", "\xe3\x82\xb9" };
static const char *const CS_SYM_LAO[] = { "\xe0\xbb\x90", "\xe0\xbb\x91", "\xe0\xbb\x92", "\xe0\xbb\x93", "\xe0\xbb\x94", "\xe0\xbb\x95", "\xe0\xbb\x96", "\xe0\xbb\x97", "\xe0\xbb\x98", "\xe0\xbb\x99" };
static const char *const CS_SYM_LOWER_ALPHA[] = { "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s", "t", "u", "v", "w", "x", "y", "z" };
static const char *const CS_SYM_LOWER_GREEK[] = { "\xce\xb1", "\xce\xb2", "\xce\xb3", "\xce\xb4", "\xce\xb5", "\xce\xb6", "\xce\xb7", "\xce\xb8", "\xce\xb9", "\xce\xba", "\xce\xbb", "\xce\xbc", "\xce\xbd", "\xce\xbe", "\xce\xbf", "\xcf\x80", "\xcf\x81", "\xcf\x83", "\xcf\x84", "\xcf\x85", "\xcf\x86", "\xcf\x87", "\xcf\x88", "\xcf\x89" };
static const CounterStyleAdditive CS_ADD_LOWER_ROMAN[] = { { 1000, "m" }, { 900, "cm" }, { 500, "d" }, { 400, "cd" }, { 100, "c" }, { 90, "xc" }, { 50, "l" }, { 40, "xl" }, { 10, "x" }, { 9, "ix" }, { 5, "v" }, { 4, "iv" }, { 1, "i" } };
static const char *const CS_SYM_MALAYALAM[] = { "\xe0\xb5\xa6", "\xe0\xb5\xa7", "\xe0\xb5\xa8", "\xe0\xb5\xa9", "\xe0\xb5\xaa", "\xe0\xb5\xab", "\xe0\xb5\xac", "\xe0\xb5\xad", "\xe0\xb5\xae", "\xe0\xb5\xaf" };
static const char *const CS_SYM_MONGOLIAN[] = { "\xe1\xa0\x90", "\xe1\xa0\x91", "\xe1\xa0\x92", "\xe1\xa0\x93", "\xe1\xa0\x94", "\xe1\xa0\x95", "\xe1\xa0\x96", "\xe1\xa0\x97", "\xe1\xa0\x98", "\xe1\xa0\x99" };
static const char *const CS_SYM_MYANMAR[] = { "\xe1\x81\x80", "\xe1\x81\x81", "\xe1\x81\x82", "\xe1\x81\x83", "\xe1\x81\x84", "\xe1\x81\x85", "\xe1\x81\x86", "\xe1\x81\x87", "\xe1\x81\x88", "\xe1\x81\x89" };
static const char *const CS_SYM_ORIYA[] = { "\xe0\xad\xa6", "\xe0\xad\xa7", "\xe0\xad\xa8", "\xe0\xad\xa9", "\xe0\xad\xaa", "\xe0\xad\xab", "\xe0\xad\xac", "\xe0\xad\xad", "\xe0\xad\xae", "\xe0\xad\xaf" };
static const char *const CS_SYM_PERSIAN[] = { "\xdb\xb0", "\xdb\xb1", "\xdb\xb2", "\xdb\xb3", "\xdb\xb4", "\xdb\xb5", "\xdb\xb6", "\xdb\xb7", "\xdb\xb8", "\xdb\xb9" };
static const char *const CS_SYM_SQUARE[] = { "\xe2\x96\xa0" };
static const char *const CS_SYM_TAMIL[] = { "\xe0\xaf\xa6", "\xe0\xaf\xa7", "\xe0\xaf\xa8", "\xe0\xaf\xa9", "\xe0\xaf\xaa", "\xe0\xaf\xab", "\xe0\xaf\xac", "\xe0\xaf\xad", "\xe0\xaf\xae", "\xe0\xaf\xaf" };
static const char *const CS_SYM_TELUGU[] = { "\xe0\xb1\xa6", "\xe0\xb1\xa7", "\xe0\xb1\xa8", "\xe0\xb1\xa9", "\xe0\xb1\xaa", "\xe0\xb1\xab", "\xe0\xb1\xac", "\xe0\xb1\xad", "\xe0\xb1\xae", "\xe0\xb1\xaf" };
static const char *const CS_SYM_THAI[] = { "\xe0\xb9\x90", "\xe0\xb9\x91", "\xe0\xb9\x92", "\xe0\xb9\x93", "\xe0\xb9\x94", "\xe0\xb9\x95", "\xe0\xb9\x96", "\xe0\xb9\x97", "\xe0\xb9\x98", "\xe0\xb9\x99" };
static const char *const CS_SYM_TIBETAN[] = { "\xe0\xbc\xa0", "\xe0\xbc\xa1", "\xe0\xbc\xa2", "\xe0\xbc\xa3", "\xe0\xbc\xa4", "\xe0\xbc\xa5", "\xe0\xbc\xa6", "\xe0\xbc\xa7", "\xe0\xbc\xa8", "\xe0\xbc\xa9" };
static const char *const CS_SYM_UPPER_ALPHA[] = { "A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T", "U", "V", "W", "X", "Y", "Z" };
static const CounterStyleAdditive CS_ADD_UPPER_ROMAN[] = { { 1000, "M" }, { 900, "CM" }, { 500, "D" }, { 400, "CD" }, { 100, "C" }, { 90, "XC" }, { 50, "L" }, { 40, "XL" }, { 10, "X" }, { 9, "IX" }, { 5, "V" }, { 4, "IV" }, { 1, "I" } };

static const CounterStyle CS_UA[] = {
    { "arabic-indic", CS_SYSTEM_NUMERIC, CS_SYM_ARABIC_INDIC, COUNTOF(CS_SYM_ARABIC_INDIC), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "armenian", CS_SYSTEM_UPPER_ARMENIAN, NULL, 0, NULL, 0, 1, "-", "", "", ". ", true, 1, 99999999, 0, "", "decimal" },
    { "bengali", CS_SYSTEM_NUMERIC, CS_SYM_BENGALI, COUNTOF(CS_SYM_BENGALI), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "cambodian", CS_SYSTEM_NUMERIC, CS_SYM_CAMBODIAN, COUNTOF(CS_SYM_CAMBODIAN), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "circle", CS_SYSTEM_CYCLIC, CS_SYM_CIRCLE, COUNTOF(CS_SYM_CIRCLE), NULL, 0, 1, "-", "", "", " ", false, 0, 0, 0, "", "decimal" },
    { "cjk-decimal", CS_SYSTEM_NUMERIC, CS_SYM_CJK_DECIMAL, COUNTOF(CS_SYM_CJK_DECIMAL), NULL, 0, 1, "-", "", "", "\xe3\x80\x81", true, 0, INT_MAX, 0, "", "decimal" },
    { "cjk-earthly-branch", CS_SYSTEM_FIXED, CS_SYM_CJK_EARTHLY_BRANCH, COUNTOF(CS_SYM_CJK_EARTHLY_BRANCH), NULL, 0, 1, "-", "", "", "\xe3\x80\x81", false, 0, 0, 0, "", "cjk-decimal" },
    { "cjk-heavenly-stem", CS_SYSTEM_FIXED, CS_SYM_CJK_HEAVENLY_STEM, COUNTOF(CS_SYM_CJK_HEAVENLY_STEM), NULL, 0, 1, "-", "", "", "\xe3\x80\x81", false, 0, 0, 0, "", "cjk-decimal" },
    { "cjk-ideographic", CS_SYSTEM_TRAD_CHINESE_INFORMAL, NULL, 0, NULL, 0, 1, "\xe8\xb2\xa0", "", "", "\xe3\x80\x81", false, 0, 0, 0, "", "cjk-decimal" },
    { "decimal", CS_SYSTEM_NUMERIC, CS_SYM_DECIMAL, COUNTOF(CS_SYM_DECIMAL), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "decimal-leading-zero", CS_SYSTEM_NUMERIC, CS_SYM_DECIMAL, COUNTOF(CS_SYM_DECIMAL), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 2, "0", "decimal" },
    { "devanagari", CS_SYSTEM_NUMERIC, CS_SYM_DEVANAGARI, COUNTOF(CS_SYM_DEVANAGARI), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "disc", CS_SYSTEM_CYCLIC, CS_SYM_DISC, COUNTOF(CS_SYM_DISC), NULL, 0, 1, "-", "", "", " ", false, 0, 0, 0, "", "decimal" },
    { "disclosure-closed", CS_SYSTEM_CYCLIC, CS_SYM_DISCLOSURE_CLOSED, COUNTOF(CS_SYM_DISCLOSURE_CLOSED), NULL, 0, 1, "-", "", "", " ", false, 0, 0, 0, "", "decimal" },
    { "disclosure-open", CS_SYSTEM_CYCLIC, CS_SYM_DISCLOSURE_OPEN, COUNTOF(CS_SYM_DISCLOSURE_OPEN), NULL, 0, 1, "-", "", "", " ", false, 0, 0, 0, "", "decimal" },
    { "ethiopic-halehame", CS_SYSTEM_ALPHABETIC, CS_SYM_ETHIOPIC_HALEHAME, COUNTOF(CS_SYM_ETHIOPIC_HALEHAME), NULL, 0, 1, "-", "", "", "\xe1\x8d\xa6", false, 0, 0, 0, "", "decimal" },
    { "ethiopic-halehame-am", CS_SYSTEM_ALPHABETIC, CS_SYM_ETHIOPIC_HALEHAME_AM, COUNTOF(CS_SYM_ETHIOPIC_HALEHAME_AM), NULL, 0, 1, "-", "", "", "\xe1\x8d\xa6", false, 0, 0, 0, "", "decimal" },
    { "ethiopic-halehame-ti-er", CS_SYSTEM_ALPHABETIC, CS_SYM_ETHIOPIC_HALEHAME_TI_ER, COUNTOF(CS_SYM_ETHIOPIC_HALEHAME_TI_ER), NULL, 0, 1, "-", "", "", "\xe1\x8d\xa6", false, 0, 0, 0, "", "decimal" },
    { "ethiopic-halehame-ti-et", CS_SYSTEM_ALPHABETIC, CS_SYM_ETHIOPIC_HALEHAME_TI_ET, COUNTOF(CS_SYM_ETHIOPIC_HALEHAME_TI_ET), NULL, 0, 1, "-", "", "", "\xe1\x8d\xa6", false, 0, 0, 0, "", "decimal" },
    { "ethiopic-numeric", CS_SYSTEM_ETHIOPIC_NUMERIC, NULL, 0, NULL, 0, 1, "-", "", "", "/ ", true, 1, INT_MAX, 0, "", "decimal" },
    { "georgian", CS_SYSTEM_ADDITIVE, NULL, 0, CS_ADD_GEORGIAN, COUNTOF(CS_ADD_GEORGIAN), 1, "-", "", "", ". ", true, 1, 19999, 0, "", "decimal" },
    { "gujarati", CS_SYSTEM_NUMERIC, CS_SYM_GUJARATI, COUNTOF(CS_SYM_GUJARATI), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "gurmukhi", CS_SYSTEM_NUMERIC, CS_SYM_GURMUKHI, COUNTOF(CS_SYM_GURMUKHI), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "hangul", CS_SYSTEM_ALPHABETIC, CS_SYM_HANGUL, COUNTOF(CS_SYM_HANGUL), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "hangul-consonant", CS_SYSTEM_ALPHABETIC, CS_SYM_HANGUL_CONSONANT, COUNTOF(CS_SYM_HANGUL_CONSONANT), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "hebrew", CS_SYSTEM_HEBREW, NULL, 0, NULL, 0, 1, "-", "", "", ". ", true, 0, 999999, 0, "", "decimal" },
    { "hiragana", CS_SYSTEM_ALPHABETIC, CS_SYM_HIRAGANA, COUNTOF(CS_SYM_HIRAGANA), NULL, 0, 1, "-", "", "", "\xe3\x80\x81", false, 0, 0, 0, "", "decimal" },
    { "hiragana-iroha", CS_SYSTEM_ALPHABETIC, CS_SYM_HIRAGANA_IROHA, COUNTOF(CS_SYM_HIRAGANA_IROHA), NULL, 0, 1, "-", "", "", "\xe3\x80\x81", false, 0, 0, 0, "", "decimal" },
    { "japanese-formal", CS_SYSTEM_ADDITIVE, NULL, 0, CS_ADD_JAPANESE_FORMAL, COUNTOF(CS_ADD_JAPANESE_FORMAL), 1, "\xe3\x83\x9e\xe3\x82\xa4\xe3\x83\x8a\xe3\x82\xb9", "", "", "\xe3\x80\x81", true, -9999, 9999, 0, "", "cjk-decimal" },
    { "japanese-informal", CS_SYSTEM_ADDITIVE, NULL, 0, CS_ADD_JAPANESE_INFORMAL, COUNTOF(CS_ADD_JAPANESE_INFORMAL), 1, "\xe3\x83\x9e\xe3\x82\xa4\xe3\x83\x8a\xe3\x82\xb9", "", "", "\xe3\x80\x81", true, -9999, 9999, 0, "", "cjk-decimal" },
    { "kannada", CS_SYSTEM_NUMERIC, CS_SYM_KANNADA, COUNTOF(CS_SYM_KANNADA), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "katakana", CS_SYSTEM_ALPHABETIC, CS_SYM_KATAKANA, COUNTOF(CS_SYM_KATAKANA), NULL, 0, 1, "-", "", "", "\xe3\x80\x81", false, 0, 0, 0, "", "decimal" },
    { "katakana-iroha", CS_SYSTEM_ALPHABETIC, CS_SYM_KATAKANA_IROHA, COUNTOF(CS_SYM_KATAKANA_IROHA), NULL, 0, 1, "-", "", "", "\xe3\x80\x81", false, 0, 0, 0, "", "decimal" },
    { "khmer", CS_SYSTEM_NUMERIC, CS_SYM_CAMBODIAN, COUNTOF(CS_SYM_CAMBODIAN), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "korean-hangul-formal", CS_SYSTEM_KOREAN_HANGUL_FORMAL, NULL, 0, NULL, 0, 1, "\xeb\xa7\x88\xec\x9d\xb4\xeb\x84\x88\xec\x8a\xa4 ", "", "", ", ", false, 0, 0, 0, "", "cjk-decimal" },
    { "korean-hanja-formal", CS_SYSTEM_KOREAN_HANJA_FORMAL, NULL, 0, NULL, 0, 1, "\xeb\xa7\x88\xec\x9d\xb4\xeb\x84\x88\xec\x8a\xa4 ", "", "", ", ", false, 0, 0, 0, "", "cjk-decimal" },
    { "korean-hanja-informal", CS_SYSTEM_KOREAN_HANJA_INFORMAL, NULL, 0, NULL, 0, 1, "\xeb\xa7\x88\xec\x9d\xb4\xeb\x84\x88\xec\x8a\xa4 ", "", "", ", ", false, 0, 0, 0, "", "cjk-decimal" },
    { "lao", CS_SYSTEM_NUMERIC, CS_SYM_LAO, COUNTOF(CS_SYM_LAO), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "lower-alpha", CS_SYSTEM_ALPHABETIC, CS_SYM_LOWER_ALPHA, COUNTOF(CS_SYM_LOWER_ALPHA), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "lower-armenian", CS_SYSTEM_LOWER_ARMENIAN, NULL, 0, NULL, 0, 1, "-", "", "", ". ", true, 1, 99999999, 0, "", "decimal" },
    { "lower-greek", CS_SYSTEM_ALPHABETIC, CS_SYM_LOWER_GREEK, COUNTOF(CS_SYM_LOWER_GREEK), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "lower-latin", CS_SYSTEM_ALPHABETIC, CS_SYM_LOWER_ALPHA, COUNTOF(CS_SYM_LOWER_ALPHA), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "lower-roman", CS_SYSTEM_ADDITIVE, NULL, 0, CS_ADD_LOWER_ROMAN, COUNTOF(CS_ADD_LOWER_ROMAN), 1, "-", "", "", ". ", true, 1, 3999, 0, "", "decimal" },
    { "malayalam", CS_SYSTEM_NUMERIC, CS_SYM_MALAYALAM, COUNTOF(CS_SYM_MALAYALAM), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "mongolian", CS_SYSTEM_NUMERIC, CS_SYM_MONGOLIAN, COUNTOF(CS_SYM_MONGOLIAN), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "myanmar", CS_SYSTEM_NUMERIC, CS_SYM_MYANMAR, COUNTOF(CS_SYM_MYANMAR), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "oriya", CS_SYSTEM_NUMERIC, CS_SYM_ORIYA, COUNTOF(CS_SYM_ORIYA), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "persian", CS_SYSTEM_NUMERIC, CS_SYM_PERSIAN, COUNTOF(CS_SYM_PERSIAN), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "simp-chinese-formal", CS_SYSTEM_SIMP_CHINESE_FORMAL, NULL, 0, NULL, 0, 1, "\xe8\xb4\x9f", "", "", "\xe3\x80\x81", false, 0, 0, 0, "", "cjk-decimal" },
    { "simp-chinese-informal", CS_SYSTEM_SIMP_CHINESE_INFORMAL, NULL, 0, NULL, 0, 1, "\xe8\xb4\x9f", "", "", "\xe3\x80\x81", false, 0, 0, 0, "", "cjk-decimal" },
    { "square", CS_SYSTEM_CYCLIC, CS_SYM_SQUARE, COUNTOF(CS_SYM_SQUARE), NULL, 0, 1, "-", "", "", " ", false, 0, 0, 0, "", "decimal" },
    { "tamil", CS_SYSTEM_NUMERIC, CS_SYM_TAMIL, COUNTOF(CS_SYM_TAMIL), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "telugu", CS_SYSTEM_NUMERIC, CS_SYM_TELUGU, COUNTOF(CS_SYM_TELUGU), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "thai", CS_SYSTEM_NUMERIC, CS_SYM_THAI, COUNTOF(CS_SYM_THAI), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "tibetan", CS_SYSTEM_NUMERIC, CS_SYM_TIBETAN, COUNTOF(CS_SYM_TIBETAN), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "trad-chinese-formal", CS_SYSTEM_TRAD_CHINESE_FORMAL, NULL, 0, NULL, 0, 1, "\xe8\xb2\xa0", "", "", "\xe3\x80\x81", false, 0, 0, 0, "", "cjk-decimal" },
    { "trad-chinese-informal", CS_SYSTEM_TRAD_CHINESE_INFORMAL, NULL, 0, NULL, 0, 1, "\xe8\xb2\xa0", "", "", "\xe3\x80\x81", false, 0, 0, 0, "", "cjk-decimal" },
    { "upper-alpha", CS_SYSTEM_ALPHABETIC, CS_SYM_UPPER_ALPHA, COUNTOF(CS_SYM_UPPER_ALPHA), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "upper-armenian", CS_SYSTEM_UPPER_ARMENIAN, NULL, 0, NULL, 0, 1, "-", "", "", ". ", true, 1, 99999999, 0, "", "decimal" },
    { "upper-latin", CS_SYSTEM_ALPHABETIC, CS_SYM_UPPER_ALPHA, COUNTOF(CS_SYM_UPPER_ALPHA), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
    { "upper-roman", CS_SYSTEM_ADDITIVE, NULL, 0, CS_ADD_UPPER_ROMAN, COUNTOF(CS_ADD_UPPER_ROMAN), 1, "-", "", "", ". ", true, 1, 3999, 0, "", "decimal" },
    { "urdu", CS_SYSTEM_NUMERIC, CS_SYM_PERSIAN, COUNTOF(CS_SYM_PERSIAN), NULL, 0, 1, "-", "", "", ". ", false, 0, 0, 0, "", "decimal" },
};

/* Chrome's bound on a representation, in symbols: §2.2 lets a user agent "use the fallback style for
   representations that would be longer than 60 codepoints", and Blink's kCounterLengthLimit is 120. */
#define CS_LENGTH_LIMIT 120

typedef struct {
    char *s;
    size_t len, cap;
} CsBuf;

static void cs_put_n(CsBuf *b, const char *s, size_t n)
{
    if (b->len + n + 1 > b->cap) {
        size_t cap = (b->len + n + 1) * 2;
        char *t = lexbor_realloc(b->s, cap);

        CHECK(t != NULL, "counter style: OOM building a counter representation");
        b->s = t;
        b->cap = cap;
    }
    memcpy(b->s + b->len, s, n);
    b->len += n;
    b->s[b->len] = '\0';
}

static void cs_put(CsBuf *b, const char *s) { cs_put_n(b, s, strlen(s)); }

/* Appends code point `cp` as UTF-8. */
static void cs_put_cp(CsBuf *b, unsigned cp)
{
    char u[4];
    size_t n;

    DCHECK(cp > 0 && cp < 0x10000, "a counter algorithm appended a code point outside the BMP");
    if (cp < 0x80) { u[0] = (char)cp; n = 1; }
    else if (cp < 0x800) { u[0] = (char)(0xC0 | cp >> 6); u[1] = (char)(0x80 | (cp & 0x3F)); n = 2; }
    else { u[0] = (char)(0xE0 | cp >> 12); u[1] = (char)(0x80 | ((cp >> 6) & 0x3F)); u[2] = (char)(0x80 | (cp & 0x3F)); n = 3; }
    cs_put_n(b, u, n);
}

/* UTF-8 code points in `s`. §3.6 counts grapheme clusters; the one style that pads (decimal-leading-zero) pads
   ASCII digits behind an ASCII sign, where the two counts agree, which cs_generate asserts. */
static size_t cs_code_points(const char *s, size_t n)
{
    size_t i, k = 0;

    for (i = 0; i < n; i++)
        if (((unsigned char)s[i] & 0xC0) != 0x80) k++;
    return k;
}

static const CounterStyle *cs_by_name(const char *name)
{
    size_t lo = 0, hi = COUNTOF(CS_UA);

    while (lo < hi) {
        size_t mid = (lo + hi) / 2;
        int c = strcmp(name, CS_UA[mid].name);

        if (c == 0) return &CS_UA[mid];
        if (c < 0) hi = mid;
        else lo = mid + 1;
    }
    return NULL;
}

bool counter_style_predefined(const char *name)
{
    DCHECK(name != NULL, "a predefined counter style was asked about no name");
    return cs_by_name(name) != NULL;
}

/* ---- a counter style as §2.2 runs it ------------------------------------------------------------------ */

/* What a resolved style owns: allocations, and parsed descriptor values whose strings it points into. */
typedef struct {
    void                 **ptrs;
    size_t                 nptrs;
    CssCounterStyleValue **vals;
    size_t                 nvals;
} CsOwn;

/* A counter style with §3.1.7's `extends` resolved, Blink's CounterStyle: a user-agent row (`scope` NULL) or
   the author rule that won its name in the author origin of the tree root `scope`, where the names it holds
   resolve. `ranges` holds lower and upper bound pairs, none for §3.5's `auto`. The strings and arrays point
   into the user-agent table or into `own`. */
typedef struct {
    const char                 *name;
    lxb_dom_node_t             *scope;
    CounterStyleSystem          system;
    const char *const          *symbols;
    size_t                      n_symbols;
    const CounterStyleAdditive *additive;
    size_t                      n_additive;
    int                         first_symbol_value;
    const char                 *negative_prefix, *negative_suffix, *prefix, *suffix;
    const int                  *ranges;
    size_t                      n_ranges;
    unsigned                    pad_length;
    const char                 *pad_symbol;
    const char                 *fallback;
    CsOwn                       own;
} CsStyle;

static void *cs_own(CsOwn *o, void *p)
{
    void **grown = lexbor_realloc(o->ptrs, (o->nptrs + 1) * sizeof *grown);

    CHECK(p != NULL && grown != NULL, "counter style: OOM holding a resolved counter style");
    o->ptrs = grown;
    o->ptrs[o->nptrs++] = p;
    return p;
}

static void cs_own_value(CsOwn *o, CssCounterStyleValue *v)
{
    CssCounterStyleValue **grown = lexbor_realloc(o->vals, (o->nvals + 1) * sizeof *grown);

    CHECK(grown != NULL, "counter style: OOM holding a resolved counter style");
    o->vals = grown;
    o->vals[o->nvals++] = v;
}

/* Moves everything `from` owns onto `to`. */
static void cs_own_move(CsOwn *to, CsOwn *from)
{
    size_t i;

    for (i = 0; i < from->nptrs; i++) cs_own(to, from->ptrs[i]);
    for (i = 0; i < from->nvals; i++) cs_own_value(to, from->vals[i]);
    free(from->ptrs);
    free(from->vals);
    memset(from, 0, sizeof *from);
}

static void cs_style_free(CsStyle *s)
{
    size_t i;

    for (i = 0; i < s->own.nptrs; i++) free(s->own.ptrs[i]);
    for (i = 0; i < s->own.nvals; i++) {
        css_counter_style_value_free(s->own.vals[i]);
        free(s->own.vals[i]);
    }
    free(s->own.ptrs);
    free(s->own.vals);
    memset(&s->own, 0, sizeof s->own);
}

static void cs_from_ua(const CounterStyle *u, CsStyle *out)
{
    memset(out, 0, sizeof *out);
    out->name = u->name;
    out->system = u->system;
    out->symbols = u->symbols;
    out->n_symbols = u->n_symbols;
    out->additive = u->additive;
    out->n_additive = u->n_additive;
    out->first_symbol_value = u->first_symbol_value;
    out->negative_prefix = u->negative_prefix;
    out->negative_suffix = u->negative_suffix;
    out->prefix = u->prefix;
    out->suffix = u->suffix;
    if (u->ranged) {
        int *r = cs_own(&out->own, lexbor_malloc(2 * sizeof *r));

        r[0] = u->range_lo;
        r[1] = u->range_hi;
        out->ranges = r;
        out->n_ranges = 1;
    }
    out->pad_length = u->pad_length;
    out->pad_symbol = u->pad_symbol;
    out->fallback = u->fallback;
}

/* The tree root `n` is in, a pseudo-element's being its originating element's. */
static lxb_dom_node_t *cs_tree_root(lxb_dom_node_t *n)
{
    if (n->type == LXB_DOM_NODE_TYPE_ELEMENT) {
        PseudoElement *pe = pseudo_element_from(lxb_dom_interface_element(n));

        if (pe != NULL) n = lxb_dom_interface_node(pe->originating);
    }
    while (n->parent != NULL) n = n->parent;
    return n;
}

/* The tree scope a <counter-style-name> resolves in after `root`'s (css-scoping-1 §3.5's tree-scoped name,
   as Blink's CounterStyleMap::GetAncestorMap walks it): a shadow root's host's, NULL past the document. */
static lxb_dom_node_t *cs_outer_scope(lxb_dom_node_t *root)
{
    if (!shadow_root_is(root)) return NULL;
    return cs_tree_root(lxb_dom_interface_node(shadow_root_host(root)));
}

/* Descriptor `d` of an author rule's stored block, parsed; NULL where the rule declares none. Owned. */
static CssCounterStyleValue *cs_descriptor(const char *block, CssCounterStyleDescriptor d)
{
    char *text = cssom_declared_descriptor_value(block, strlen(block), css_counter_style_descriptor_name(d),
                                                 CSSOM_BLOCK_COUNTER_STYLE);
    CssCounterStyleValue *v;
    bool parsed;

    if (text == NULL) return NULL;
    v = lexbor_malloc(sizeof *v);
    CHECK(v != NULL, "counter style: OOM parsing an @counter-style descriptor");
    parsed = css_counter_style_value_parse(d, text, strlen(text), v);
    DCHECKF(parsed, "an @counter-style rule's stored `%s: %s` is outside its own grammar",
            css_counter_style_descriptor_name(d), text);
    free(text);
    if (!parsed) { free(v); return NULL; }
    return v;
}

static void cs_value_free(CssCounterStyleValue *v)
{
    if (v == NULL) return;
    css_counter_style_value_free(v);
    free(v);
}

/* Whether an author rule defines a counter style (§3.1's symbol minimums; Blink's CounterStyle::Create
   refuses one that does not, so an earlier rule of the name stays in force). */
static bool cs_rule_defines(const CssRuleCounterStyle *rule)
{
    CssCounterStyleValue *sys = cs_descriptor(rule->block, CSS_CS_SYSTEM);
    CssCounterStyleValue *sym = cs_descriptor(rule->block, CSS_CS_SYMBOLS);
    CssCounterStyleValue *add = cs_descriptor(rule->block, CSS_CS_ADDITIVE_SYMBOLS);
    bool yes = css_counter_style_symbols_define(sys ? sys->system : CSS_CS_SYSTEM_SYMBOLIC,
                                                sym ? (long)sym->n_symbols : -1, add ? (long)add->n_symbols : -1);

    cs_value_free(sys);
    cs_value_free(sym);
    cs_value_free(add);
    return yes;
}

/* §3's "if multiple @counter-style rules are defined with the same name, only one wins, according to standard
   cascade rules" over `root`'s author origin: the latest in css-cascade-5 §6.4.3's layer order, then the last
   in document order, of the rules named `name` that define a counter style. NULL where none does. */
static const CssRuleCounterStyle *cs_author_winner(lxb_dom_node_t *root, const char *name)
{
    CssAuthorSheets *sheets = cssom_author_sheets(root);
    const CssRuleCounterStyle *rules, *best = NULL;
    CssLayerOrder *order;
    unsigned best_at = 0;
    uint32_t n, i;

    DCHECK(sheets != NULL, "a tree root being laid out has no author sheet set");
    rules = css_author_sheets_counter_styles(sheets, &n);
    if (n == 0) return NULL;
    order = css_author_sheets_order(sheets);
    for (i = 0; i < n; i++) {
        unsigned at;

        if (strcmp(rules[i].name, name) != 0) continue;
        DCHECK(rules[i].layer != NULL, "an @counter-style rule was collected with no cascade layer");
        at = css_layer_order_index(order, rules[i].layer);
        if (best != NULL && at < best_at) continue;
        if (!cs_rule_defines(&rules[i])) continue;
        best = &rules[i];
        best_at = at;
    }
    return best;
}

/* The styles a resolution walks through, which §3.1.7's extends cycle and §3.7's fallback loop read: a style
   is the author rule's (tree root, name), or a user-agent row's (NULL, name). */
typedef struct {
    const lxb_dom_node_t *scope;
    const char           *name;
} CsKey;

typedef struct {
    CsKey *v;
    size_t n, cap;
} CsChain;

static void cs_chain_push(CsChain *c, const lxb_dom_node_t *scope, const char *name)
{
    if (c->n == c->cap) {
        size_t cap = c->cap ? c->cap * 2 : 8;
        CsKey *grown = lexbor_realloc(c->v, cap * sizeof *grown);

        CHECK(grown != NULL, "counter style: OOM following a counter style chain");
        c->v = grown;
        c->cap = cap;
    }
    c->v[c->n].scope = scope;
    c->v[c->n].name = name;
    c->n++;
}

static size_t cs_chain_find(const CsChain *c, const lxb_dom_node_t *scope, const char *name)
{
    size_t i;

    for (i = 0; i < c->n; i++)
        if (c->v[i].scope == scope && strcmp(c->v[i].name, name) == 0) return i;
    return SIZE_MAX;
}

#define CS_NO_CYCLE SIZE_MAX

static int cs_resolve(lxb_dom_node_t *from, const char *name, CsChain *ext, size_t *cycle, CsStyle *out);

static void cs_decimal(CsStyle *out)
{
    const CounterStyle *d = cs_by_name("decimal");

    DCHECK(d != NULL, "the user-agent counter styles hold no `decimal`");
    cs_from_ua(d, out);
}

static CounterStyleSystem cs_system_of(CssCounterStyleSystemKind k)
{
    switch (k) {
    case CSS_CS_SYSTEM_CYCLIC:     return CS_SYSTEM_CYCLIC;
    case CSS_CS_SYSTEM_NUMERIC:    return CS_SYSTEM_NUMERIC;
    case CSS_CS_SYSTEM_ALPHABETIC: return CS_SYSTEM_ALPHABETIC;
    case CSS_CS_SYSTEM_SYMBOLIC:   return CS_SYSTEM_SYMBOLIC;
    case CSS_CS_SYSTEM_ADDITIVE:   return CS_SYSTEM_ADDITIVE;
    case CSS_CS_SYSTEM_FIXED:      return CS_SYSTEM_FIXED;
    case CSS_CS_SYSTEM_EXTENDS:    break;
    }
    DFAILF("counter style system %d has no algorithm before its extends is resolved", (int)k);
    return CS_SYSTEM_SYMBOLIC;
}

/* `v`'s symbol texts as an array `out` owns. */
static const char *const *cs_symbol_texts(CsOwn *own, const CssCounterStyleValue *v)
{
    const char **a = cs_own(own, lexbor_malloc((v->n_symbols ? v->n_symbols : 1) * sizeof *a));
    size_t i;

    for (i = 0; i < v->n_symbols; i++) a[i] = v->symbols[i].text;
    return a;
}

/* The author rule `rule`, which won its name in `root`'s author origin, as a resolved style: §3's descriptors
   over their initial values, or over the extended style's for §3.1.7's extends system. Answers the index in
   `ext` where an extends cycle closes, CS_NO_CYCLE for none; `out` is filled either way. */
static size_t cs_from_rule(lxb_dom_node_t *root, const CssRuleCounterStyle *rule, CsChain *ext, CsStyle *out)
{
    CssCounterStyleValue *v[CSS_CS_DESCRIPTOR_N];
    size_t me = ext->n, cycle = CS_NO_CYCLE;
    int d;

    for (d = 0; d < CSS_CS_DESCRIPTOR_N; d++) v[d] = cs_descriptor(rule->block, (CssCounterStyleDescriptor)d);
    memset(out, 0, sizeof *out);
    cs_chain_push(ext, root, rule->name);
    if (v[CSS_CS_SYSTEM] != NULL && v[CSS_CS_SYSTEM]->system == CSS_CS_SYSTEM_EXTENDS) {
        /* §3.1.7: "If the specified counter style name isn't the name of any defined counter style, it must be
           treated as if it was extending the decimal counter style. If one or more @counter-style rules form a
           cycle with their extends values, all of the counter styles participating in the cycle must be
           treated as if they were extending the decimal counter style instead." */
        CsStyle base;
        size_t inner = CS_NO_CYCLE;
        int found = cs_resolve(root, v[CSS_CS_SYSTEM]->name, ext, &inner, &base);

        if (inner != CS_NO_CYCLE) {
            if (found) cs_style_free(&base);
            cs_decimal(&base);
            if (inner < me) cycle = inner;
        } else if (!found) {
            cs_decimal(&base);
        }
        *out = base;
        memset(&out->own, 0, sizeof out->own);
        cs_own_move(&out->own, &base.own);
    } else {
        /* §3's initial values, and §3.1's `symbolic` for an absent system. */
        out->system = v[CSS_CS_SYSTEM] ? cs_system_of(v[CSS_CS_SYSTEM]->system) : CS_SYSTEM_SYMBOLIC;
        out->first_symbol_value = v[CSS_CS_SYSTEM] && v[CSS_CS_SYSTEM]->system == CSS_CS_SYSTEM_FIXED
                                      ? v[CSS_CS_SYSTEM]->first : 1;
        if (v[CSS_CS_SYMBOLS] != NULL) {
            out->symbols = cs_symbol_texts(&out->own, v[CSS_CS_SYMBOLS]);
            out->n_symbols = v[CSS_CS_SYMBOLS]->n_symbols;
        }
        if (v[CSS_CS_ADDITIVE_SYMBOLS] != NULL) {
            const CssCounterStyleValue *a = v[CSS_CS_ADDITIVE_SYMBOLS];
            CounterStyleAdditive *t = cs_own(&out->own, lexbor_malloc(a->n_symbols * sizeof *t));
            size_t i;

            DCHECK(a->n_ints == a->n_symbols, "an additive-symbols value pairs no weight with a symbol");
            for (i = 0; i < a->n_symbols; i++) {
                DCHECK(a->ints[i] >= 0, "an additive-symbols weight its grammar admitted is negative");
                t[i].weight = (unsigned)a->ints[i];
                t[i].symbol = a->symbols[i].text;
            }
            out->additive = t;
            out->n_additive = a->n_symbols;
        }
        out->negative_prefix = "-";
        out->negative_suffix = "";
        out->prefix = "";
        out->suffix = ". ";
        out->pad_symbol = "";
        out->fallback = "decimal";
    }
    out->name = rule->name;
    out->scope = root;
    /* The descriptors the rule declares, over the initial or extended ones. */
    if (v[CSS_CS_NEGATIVE] != NULL) {
        out->negative_prefix = v[CSS_CS_NEGATIVE]->symbols[0].text;
        out->negative_suffix = v[CSS_CS_NEGATIVE]->n_symbols > 1 ? v[CSS_CS_NEGATIVE]->symbols[1].text : "";
    }
    if (v[CSS_CS_PREFIX] != NULL) out->prefix = v[CSS_CS_PREFIX]->symbols[0].text;
    if (v[CSS_CS_SUFFIX] != NULL) out->suffix = v[CSS_CS_SUFFIX]->symbols[0].text;
    if (v[CSS_CS_PAD] != NULL) {
        DCHECK(v[CSS_CS_PAD]->ints[0] >= 0, "a pad length its grammar admitted is negative");
        out->pad_length = (unsigned)v[CSS_CS_PAD]->ints[0];
        out->pad_symbol = v[CSS_CS_PAD]->symbols[0].text;
    }
    if (v[CSS_CS_RANGE] != NULL) {
        out->ranges = v[CSS_CS_RANGE]->ints;
        out->n_ranges = v[CSS_CS_RANGE]->n_ints / 2;
    }
    if (v[CSS_CS_FALLBACK] != NULL) out->fallback = v[CSS_CS_FALLBACK]->name;
    for (d = 0; d < CSS_CS_DESCRIPTOR_N; d++)
        if (v[d] != NULL) cs_own_value(&out->own, v[d]);
    ext->n = me;
    return cycle;
}

/* §2.1's tree-scoped lookup of `name` from the tree root `from` outward, then (or with `from` NULL, only) the
   user-agent styles. False where no style has the name, or where it names a style already in `ext` (an extends
   cycle, `*cycle` then being its index there); true with `out` filled (and owned by the caller) otherwise,
   `*cycle` then being where an extends cycle reached through the style closes, CS_NO_CYCLE for none. */
static int cs_resolve(lxb_dom_node_t *from, const char *name, CsChain *ext, size_t *cycle, CsStyle *out)
{
    const CounterStyle *ua;
    lxb_dom_node_t *root;

    *cycle = CS_NO_CYCLE;
    for (root = from; root != NULL; root = cs_outer_scope(root)) {
        const CssRuleCounterStyle *rule = cs_author_winner(root, name);
        size_t at;

        if (rule == NULL) continue;
        at = cs_chain_find(ext, root, rule->name);
        if (at != CS_NO_CYCLE) {
            *cycle = at;
            return 0;
        }
        *cycle = cs_from_rule(root, rule, ext, out);
        return 1;
    }
    ua = cs_by_name(name);
    if (ua == NULL) return 0;
    cs_from_ua(ua, out);
    return 1;
}

/* The style `name` names from tree root `from` (NULL: the user-agent styles only), or `decimal` where none
   does — §2.2 step 1 and §3.7's "isn't the name of any defined counter style" alike. */
static void cs_lookup(lxb_dom_node_t *from, const char *name, CsStyle *out)
{
    CsChain ext = { NULL, 0, 0 };
    size_t cycle;
    int found = cs_resolve(from, name, &ext, &cycle, out);

    DCHECK(cycle == CS_NO_CYCLE, "an extends cycle closed above the style that was asked for");
    free(ext.v);
    if (!found) cs_decimal(out);
}

/* §3.5 "Limiting the counter scope: the range descriptor", `auto` read per system as Blink's RangeContains
   does. */
static bool cs_range_contains(const CsStyle *s, int value)
{
    size_t i;

    if (s->n_ranges > 0) {
        for (i = 0; i < s->n_ranges; i++)
            if (value >= s->ranges[2 * i] && value <= s->ranges[2 * i + 1]) return true;
        return false;
    }
    switch (s->system) {
    case CS_SYSTEM_SYMBOLIC:
    case CS_SYSTEM_ALPHABETIC:
    case CS_SYSTEM_ETHIOPIC_NUMERIC:
        return value >= 1;
    case CS_SYSTEM_ADDITIVE:
        return value >= 0;
    case CS_SYSTEM_HEBREW:
        return value >= 0 && value <= 999999;
    case CS_SYSTEM_UPPER_ARMENIAN:
    case CS_SYSTEM_LOWER_ARMENIAN:
        return value >= 1 && value <= 99999999;
    default:
        return true;
    }
}

/* §3.2: "a counter style uses a negative sign if its system value is symbolic, alphabetic, numeric, additive",
   and every `-internal-` one. */
static bool cs_needs_negative_sign(const CsStyle *s, int value)
{
    return value < 0 && s->system != CS_SYSTEM_CYCLIC && s->system != CS_SYSTEM_FIXED;
}

/* Blink's HebrewAlgorithmUnder1000: four hundreds as tav, then the hundreds, tens and ones letters, 15 and 16
   written tet-vav and tet-zayin. */
static void cs_hebrew_under_1000(CsBuf *b, unsigned n)
{
    static const unsigned TENS[9] = { 1497, 1499, 1500, 1502, 1504, 1505, 1506, 1508, 1510 };
    unsigned i;

    DCHECK(n < 1000, "the Hebrew group algorithm was handed a value of four digits");
    for (i = 0; i < n / 400; i++) cs_put_cp(b, 1511 + 3);
    n %= 400;
    if (n / 100) cs_put_cp(b, 1511 + n / 100 - 1);
    n %= 100;
    if (n == 15 || n == 16) {
        cs_put_cp(b, 1487 + 9);
        cs_put_cp(b, 1487 + n - 9);
        return;
    }
    if (n / 10) cs_put_cp(b, TENS[n / 10 - 1]);
    if (n % 10) cs_put_cp(b, 1487 + n % 10);
}

/* css-counter-styles-3 §7.1 "Longhand East Asian Counter Styles" as Blink's CJKIdeoGraphicAlgorithm runs them over
   every value Chrome represents, over a table in the specification's order: the language (CS_CJK_CHINESE or
   CS_CJK_KOREAN), three group markers of two code points each (0 where a marker has one), three digit markers, then
   the digits 0-9. Groups of four digits from the least significant, each with its digit markers; runs of zero
   digits collapse to one (Chinese) or vanish (Korean), Chinese informal drops a leading one-ten, Korean informal
   drops a digit one before a marker, and Korean puts a space after each group marker. */
enum { CS_CJK_CHINESE = 1, CS_CJK_KOREAN = 2 };
enum {
    CS_CJK_NO_CHAR = 0, CS_CJK_SECOND_GROUP = 1, CS_CJK_THIRD_GROUP = 3, CS_CJK_FOURTH_GROUP = 5,
    CS_CJK_SECOND_DIGIT = 7, CS_CJK_THIRD_DIGIT = 8, CS_CJK_FOURTH_DIGIT = 9, CS_CJK_DIGIT0 = 10
};

static void cs_cjk(CsBuf *b, unsigned number, const uint16_t table[21], bool informal)
{
    enum { GROUP = 9, LEN = 4 * GROUP };
    unsigned char buf[LEN] = { 0 }, last = CS_CJK_NO_CHAR;
    uint16_t out[2 * LEN];
    bool chinese = table[0] == CS_CJK_CHINESE, korean = table[0] == CS_CJK_KOREAN;
    size_t n = 0;
    unsigned i;

    if (number == 0) {
        cs_put_cp(b, table[CS_CJK_DIGIT0]);
        return;
    }
    for (i = 0; i < 4; i++) {
        unsigned gv = number % 10000, d;
        unsigned char *g = buf + (3 - i) * GROUP;
        bool trailing_zero, drop_one;

        number /= 10000;
        if (gv && i) {
            g[8] = (unsigned char)(CS_CJK_SECOND_GROUP + i);
            g[7] = (unsigned char)(CS_CJK_SECOND_GROUP - 1 + i);
        }
        d = gv % 10;
        trailing_zero = chinese && !d;
        if (d && !(korean && informal && d == 1 && i > 0)) g[6] = (unsigned char)(CS_CJK_DIGIT0 + d);
        if (number != 0 || gv > 9) {
            d = (gv / 10) % 10;
            drop_one = korean && informal && d == 1;
            if ((d && !drop_one) || (!d && !trailing_zero)) g[4] = (unsigned char)(CS_CJK_DIGIT0 + d);
            trailing_zero = trailing_zero && !d;
            if (d) g[5] = CS_CJK_SECOND_DIGIT;
        }
        if (number != 0 || gv > 99) {
            d = (gv / 100) % 10;
            drop_one = korean && informal && d == 1;
            if ((d && !drop_one) || (!d && !trailing_zero)) g[2] = (unsigned char)(CS_CJK_DIGIT0 + d);
            trailing_zero = trailing_zero && !d;
            if (d) g[3] = CS_CJK_THIRD_DIGIT;
        }
        if (number != 0 || gv > 999) {
            d = gv / 1000;
            drop_one = korean && informal && d == 1;
            if ((d && !drop_one) || (!d && !trailing_zero)) g[0] = (unsigned char)(CS_CJK_DIGIT0 + d);
            if (d) g[1] = CS_CJK_FOURTH_DIGIT;
        }
        if (trailing_zero && i > 0) {
            g[6] = g[7];
            g[7] = g[8];
            g[8] = CS_CJK_DIGIT0;
        }
        if (chinese && informal && gv < 20) {
            DCHECKF(g[4] == CS_CJK_NO_CHAR || g[4] == CS_CJK_DIGIT0 || g[4] == CS_CJK_DIGIT0 + 1,
                    "a CJK group under 20 has the tens digit %u", (unsigned)g[4]);
            g[4] = CS_CJK_NO_CHAR;
        }
        if (number == 0) break;
    }
    for (i = 0; i < LEN; i++) {
        unsigned char a = buf[i];

        if (a == CS_CJK_NO_CHAR) continue;
        if ((a != CS_CJK_DIGIT0 || (chinese && last != CS_CJK_DIGIT0)) && table[a] != 0) {
            out[n++] = table[a];
            if (korean && (a == CS_CJK_SECOND_GROUP || a == CS_CJK_THIRD_GROUP || a == CS_CJK_FOURTH_GROUP))
                out[n++] = ' ';
        }
        last = a;
    }
    DCHECK(n > 0, "a nonzero value's CJK representation has no character");
    if ((chinese && last == CS_CJK_DIGIT0) || out[n - 1] == ' ') n--;
    for (i = 0; i < n; i++) cs_put_cp(b, out[i]);
}

static const uint16_t CS_CJK_SIMP_INFORMAL[21] = {
    CS_CJK_CHINESE, 0x4E07, 0x0000, 0x4EBF, 0x0000, 0x4E07, 0x4EBF, 0x5341, 0x767E, 0x5343, 0x96F6,
    0x4E00, 0x4E8C, 0x4E09, 0x56DB, 0x4E94, 0x516D, 0x4E03, 0x516B, 0x4E5D, 0x0000 };
static const uint16_t CS_CJK_SIMP_FORMAL[21] = {
    CS_CJK_CHINESE, 0x4E07, 0x0000, 0x4EBF, 0x0000, 0x4E07, 0x4EBF, 0x62FE, 0x4F70, 0x4EDF, 0x96F6,
    0x58F9, 0x8D30, 0x53C1, 0x8086, 0x4F0D, 0x9646, 0x67D2, 0x634C, 0x7396, 0x0000 };
static const uint16_t CS_CJK_TRAD_INFORMAL[21] = {
    CS_CJK_CHINESE, 0x842C, 0x0000, 0x5104, 0x0000, 0x5146, 0x0000, 0x5341, 0x767E, 0x5343, 0x96F6,
    0x4E00, 0x4E8C, 0x4E09, 0x56DB, 0x4E94, 0x516D, 0x4E03, 0x516B, 0x4E5D, 0x0000 };
static const uint16_t CS_CJK_TRAD_FORMAL[21] = {
    CS_CJK_CHINESE, 0x842C, 0x0000, 0x5104, 0x0000, 0x5146, 0x0000, 0x62FE, 0x4F70, 0x4EDF, 0x96F6,
    0x58F9, 0x8CB3, 0x53C3, 0x8086, 0x4F0D, 0x9678, 0x67D2, 0x634C, 0x7396, 0x0000 };
static const uint16_t CS_CJK_KOREAN_HANGUL_FORMAL[21] = {
    CS_CJK_KOREAN, 0xB9CC, 0x0000, 0xC5B5, 0x0000, 0xC870, 0x0000, 0xC2ED, 0xBC31, 0xCC9C, 0xC601,
    0xC77C, 0xC774, 0xC0BC, 0xC0AC, 0xC624, 0xC721, 0xCE60, 0xD314, 0xAD6C, 0x0000 };
static const uint16_t CS_CJK_KOREAN_HANJA_INFORMAL[21] = {
    CS_CJK_KOREAN, 0x842C, 0x0000, 0x5104, 0x0000, 0x5146, 0x0000, 0x5341, 0x767E, 0x5343, 0x96F6,
    0x4E00, 0x4E8C, 0x4E09, 0x56DB, 0x4E94, 0x516D, 0x4E03, 0x516B, 0x4E5D, 0x0000 };
static const uint16_t CS_CJK_KOREAN_HANJA_FORMAL[21] = {
    CS_CJK_KOREAN, 0x842C, 0x0000, 0x5104, 0x0000, 0x5146, 0x0000, 0x62FE, 0x767E, 0x4EDF, 0x96F6,
    0x58F9, 0x8CB3, 0x53C3, 0x56DB, 0x4E94, 0x516D, 0x4E03, 0x516B, 0x4E5D, 0x0000 };

/* css-counter-styles-3 §7.2 "Ethiopic Numeric Counter Style: ethiopic-numeric" as Blink's EthiopicNumericAlgorithm
   runs it: groups of two digits from the least significant, each odd group followed by U+137B (Ethiopic
   number hundred) when it is not zero and each even group but the last by U+137C (Ethiopic number ten thousand), a group's
   digits dropped where it is zero, or is one and either odd or the most significant. */
static void cs_ethiopic(CsBuf *b, unsigned value)
{
    uint16_t rev[32];
    size_t n = 0;
    bool odd = false;

    DCHECK(value > 0, "ethiopic-numeric's range starts at 1, so a representation of 0 was never asked");
    if (value < 10) {
        cs_put_cp(b, 0x1369 + value - 1);
        return;
    }
    for (; value; odd = !odd) {
        unsigned gv = value % 100;

        value /= 100;
        if (!odd) rev[n++] = 0x137C;
        else if (gv) rev[n++] = 0x137B;
        if (!(!gv || (gv == 1 && !value) || (gv == 1 && odd))) {
            if (gv % 10) rev[n++] = (uint16_t)(0x1369 + gv % 10 - 1);
            if (gv / 10) rev[n++] = (uint16_t)(0x1372 + gv / 10 - 1);
        }
    }
    /* rev[0] is the group-0 marker Blink appends and removes after the reversal. */
    while (n > 1) cs_put_cp(b, rev[--n]);
}

/* Blink's ArmenianAlgorithmUnder10000: thousands, hundreds, tens and ones letters, each followed by U+0302
   COMBINING CIRCUMFLEX ACCENT in the ten-thousands group. */
static void cs_armenian_under_10000(CsBuf *b, unsigned n, bool upper, bool circumflex)
{
    unsigned lower = upper ? 0 : 0x30, d;

    DCHECK(n < 10000, "the Armenian group algorithm was handed a value of five digits");
    if ((d = n / 1000) != 0) {
        cs_put_cp(b, d == 7 ? 0x0552 + lower : 0x054C - 1 + lower + d);
        if (circumflex) cs_put_cp(b, 0x0302);
    }
    if ((d = n / 100 % 10) != 0) {
        cs_put_cp(b, 0x0543 - 1 + lower + d);
        if (circumflex) cs_put_cp(b, 0x0302);
    }
    if ((d = n / 10 % 10) != 0) {
        cs_put_cp(b, 0x053A - 1 + lower + d);
        if (circumflex) cs_put_cp(b, 0x0302);
    }
    if ((d = n % 10) != 0) {
        cs_put_cp(b, 0x0531 - 1 + lower + d);
        if (circumflex) cs_put_cp(b, 0x0302);
    }
}

/* §2.2's "initial representation" of `value` (`abs` its magnitude) by the style's algorithm: false where the
   algorithm cannot represent it, which §2.2 sends to the fallback. */
static bool cs_initial(const CsStyle *s, int value, unsigned abs, CsBuf *b)
{
    const char *const *symbols = s->symbols;
    size_t n = s->n_symbols;
    unsigned digits[40];
    size_t k = 0, i;

    switch (s->system) {
    case CS_SYSTEM_CYCLIC: {
        /* §3.1.1: "the counter symbol at index ( (value-1) mod N)". */
        long long idx = ((long long)value - 1) % (long long)n;

        cs_put(b, symbols[idx < 0 ? idx + (long long)n : idx]);
        return true;
    }
    case CS_SYSTEM_FIXED:
        /* §3.1.2: the first symbol represents the first symbol value; values past the list cannot be. */
        if ((long long)value < s->first_symbol_value ||
            (long long)value - s->first_symbol_value >= (long long)n)
            return false;
        cs_put(b, symbols[value - s->first_symbol_value]);
        return true;
    case CS_SYSTEM_SYMBOLIC: {
        /* §3.1.3: symbol((value - 1) mod N), ceil(value / N) times. */
        unsigned reps;

        if (abs == 0) return false;
        reps = (abs - 1) / (unsigned)n + 1;
        if (reps > CS_LENGTH_LIMIT) return false;
        for (i = 0; i < reps; i++) cs_put(b, symbols[(abs - 1) % n]);
        return true;
    }
    case CS_SYSTEM_ALPHABETIC:
        /* §3.1.4: bijective base N, built from the least significant digit. */
        if (abs == 0) return false;
        while (abs != 0) {
            abs -= 1;
            digits[k++] = abs % (unsigned)n;
            abs /= (unsigned)n;
        }
        while (k > 0) cs_put(b, symbols[digits[--k]]);
        return true;
    case CS_SYSTEM_NUMERIC:
        /* §3.1.5: positional base N; 0 is symbol(0). */
        if (abs == 0) {
            cs_put(b, symbols[0]);
            return true;
        }
        while (abs != 0) {
            digits[k++] = abs % (unsigned)n;
            abs /= (unsigned)n;
        }
        while (k > 0) cs_put(b, symbols[digits[--k]]);
        return true;
    case CS_SYSTEM_ADDITIVE: {
        /* §3.1.6: the tuples in descending weight, each appended floor(value / weight) times. */
        size_t reps = 0;

        if (abs == 0) {
            if (s->additive[s->n_additive - 1].weight != 0) return false;
            cs_put(b, s->additive[s->n_additive - 1].symbol);
            return true;
        }
        for (i = 0; abs != 0 && i < s->n_additive && s->additive[i].weight != 0; i++) {
            unsigned r = abs / s->additive[i].weight;

            if (reps + r > CS_LENGTH_LIMIT) return false;
            reps += r;
            while (r-- > 0) cs_put(b, s->additive[i].symbol);
            abs %= s->additive[i].weight;
        }
        return abs == 0;
    }
    case CS_SYSTEM_UPPER_ARMENIAN:
    case CS_SYSTEM_LOWER_ARMENIAN:
        /* Blink's ArmenianAlgorithm: the ten-thousands group circumflexed, then the units group. */
        if (abs == 0 || abs > 99999999) return false;
        cs_armenian_under_10000(b, abs / 10000, s->system == CS_SYSTEM_UPPER_ARMENIAN, true);
        cs_armenian_under_10000(b, abs % 10000, s->system == CS_SYSTEM_UPPER_ARMENIAN, false);
        return true;
    case CS_SYSTEM_HEBREW:
        /* Blink's HebrewAlgorithm: zero is alef-pe-samekh, and thousands are a group followed by geresh. */
        if (abs > 999999) return false;
        if (abs == 0) {
            cs_put_cp(b, 0x05D0);
            cs_put_cp(b, 0x05E4);
            cs_put_cp(b, 0x05E1);
            return true;
        }
        if (abs >= 1000) {
            cs_hebrew_under_1000(b, abs / 1000);
            cs_put_cp(b, 0x05F3);
        }
        cs_hebrew_under_1000(b, abs % 1000);
        return true;
    case CS_SYSTEM_SIMP_CHINESE_INFORMAL:
        cs_cjk(b, abs, CS_CJK_SIMP_INFORMAL, true);
        return true;
    case CS_SYSTEM_SIMP_CHINESE_FORMAL:
        cs_cjk(b, abs, CS_CJK_SIMP_FORMAL, false);
        return true;
    case CS_SYSTEM_TRAD_CHINESE_INFORMAL:
        cs_cjk(b, abs, CS_CJK_TRAD_INFORMAL, true);
        return true;
    case CS_SYSTEM_TRAD_CHINESE_FORMAL:
        cs_cjk(b, abs, CS_CJK_TRAD_FORMAL, false);
        return true;
    case CS_SYSTEM_KOREAN_HANGUL_FORMAL:
        cs_cjk(b, abs, CS_CJK_KOREAN_HANGUL_FORMAL, false);
        return true;
    case CS_SYSTEM_KOREAN_HANJA_INFORMAL:
        cs_cjk(b, abs, CS_CJK_KOREAN_HANJA_INFORMAL, true);
        return true;
    case CS_SYSTEM_KOREAN_HANJA_FORMAL:
        cs_cjk(b, abs, CS_CJK_KOREAN_HANJA_FORMAL, false);
        return true;
    case CS_SYSTEM_ETHIOPIC_NUMERIC:
        cs_ethiopic(b, abs);
        return true;
    }
    DFAILF("counter style `%s` has a system outside CounterStyleSystem", s->name);
    return false;
}

/* §2.2 over `s`; `chain` holds the styles whose fallback led here, and §3.7's loop rule ("if a loop in the
   specified fallbacks is detected, the decimal style must be used instead") reads it. A fallback name
   resolves in the tree scope of the style naming it, as Blink's CounterStyleMap::ResolveFallbackFor does. */
static void cs_generate(const CsStyle *s, int value, CsChain *chain, CsBuf *out)
{
    unsigned abs = value < 0 ? 0u - (unsigned)value : (unsigned)value;
    CsBuf init = { NULL, 0, 0 };
    size_t len, i;
    bool neg, ascii;

    if (s->pad_length > CS_LENGTH_LIMIT || !cs_range_contains(s, value) || !cs_initial(s, value, abs, &init)) {
        CsStyle fb;

        lexbor_free(init.s);
        cs_lookup(s->scope, s->fallback, &fb);
        cs_chain_push(chain, s->scope, s->name);
        if (cs_chain_find(chain, fb.scope, fb.name) != CS_NO_CYCLE) {
            cs_style_free(&fb);
            cs_decimal(&fb);
        }
        cs_generate(&fb, value, chain, out);
        cs_style_free(&fb);
        chain->n--;
        return;
    }
    neg = cs_needs_negative_sign(s, value);
    len = cs_code_points(init.s, init.len);
    if (neg) len += cs_code_points(s->negative_prefix, strlen(s->negative_prefix)) +
                    cs_code_points(s->negative_suffix, strlen(s->negative_suffix));
    /* §3.6 counts grapheme clusters, which are the code points of an ASCII representation. */
    ascii = len == init.len + (neg ? strlen(s->negative_prefix) + strlen(s->negative_suffix) : 0);
    if (s->pad_length > len && !ascii)
        DFAILF("counter style `%s` pads a representation that is not ASCII, where §3.6's grapheme clusters are "
               "not its code points. Build grapheme cluster boundaries (UAX #29) for the pad count", s->name);
    if (neg) cs_put(out, s->negative_prefix);
    for (i = len; i < s->pad_length; i++) cs_put(out, s->pad_symbol);
    cs_put_n(out, init.s, init.len);
    if (neg) cs_put(out, s->negative_suffix);
    lexbor_free(init.s);
}

/* `value` in the style `cs` names, between that style's prefix and suffix where `marker`. OWNED. */
static char *cs_text(lxb_dom_node_t *scope, const lxb_css_value_counter_style_t *cs, int value, bool marker)
{
    CsChain chain = { NULL, 0, 0 };
    CsBuf out = { NULL, 0, 0 };
    CsStyle s;

    DCHECK(scope != NULL, "a counter representation was asked with no node whose tree scope names the style");
    DCHECK(cs != NULL && cs->type != LXB_CSS_VALUE_NONE && cs->type != LXB_CSS_VALUE__UNDEF,
           "a counter representation was asked of no counter style; counter() answers `none` itself and an "
           "omitted style is `decimal`");
    cs_put(&out, "");
    if (cs->type == LXB_CSS_VALUE_SYMBOLS) {
        /* §4: "an anonymous counter style with no name, a prefix of "" and suffix of " ", a range of auto, a
           fallback of decimal, a negative of "\2D", a pad of 0 """, its system the one given, fixed starting
           at 1. */
        const char **syms;
        size_t i;

        memset(&s, 0, sizeof s);
        s.name = "symbols()";
        s.first_symbol_value = 1;
        s.negative_prefix = "-";
        s.negative_suffix = s.prefix = s.pad_symbol = "";
        s.suffix = " ";
        s.fallback = "decimal";
        switch (cs->system) {
        case LXB_CSS_VALUE_CYCLIC:     s.system = CS_SYSTEM_CYCLIC; break;
        case LXB_CSS_VALUE_NUMERIC:    s.system = CS_SYSTEM_NUMERIC; break;
        case LXB_CSS_VALUE_ALPHABETIC: s.system = CS_SYSTEM_ALPHABETIC; break;
        case LXB_CSS_VALUE_FIXED:      s.system = CS_SYSTEM_FIXED; break;
        case LXB_CSS_VALUE_SYMBOLIC:   s.system = CS_SYSTEM_SYMBOLIC; break;
        default:
            DFAILF("a symbols() counter style lexbor parsed has the system value %u, no <symbols-type>",
                   (unsigned)cs->system);
            s.system = CS_SYSTEM_SYMBOLIC;
            break;
        }
        DCHECK(cs->length >= 1 && (cs->length >= 2 || (s.system != CS_SYSTEM_NUMERIC &&
                                                         s.system != CS_SYSTEM_ALPHABETIC)),
               "a symbols() lexbor accepted has fewer symbols than §4 requires of its system");
        syms = cs_own(&s.own, lexbor_malloc((cs->length ? cs->length : 1) * sizeof *syms));
        for (i = 0; i < cs->length; i++) {
            DCHECK(cs->symbols[i].data != NULL && cs->symbols[i].data[cs->symbols[i].length] == '\0',
                   "a symbols() symbol lexbor holds is not NUL-terminated");
            syms[i] = (const char *)cs->symbols[i].data;
        }
        s.symbols = syms;
        s.n_symbols = cs->length;
    } else {
        const char *name;

        if (cs->type == LXB_CSS_VALUE__CUSTOM_IDENT) {
            DCHECK(cs->name.data != NULL && cs->name.data[cs->name.length] == '\0',
                   "a <counter-style-name> lexbor holds is not NUL-terminated");
            name = (const char *)cs->name.data;
        } else {
            const lxb_css_data_t *d = lxb_css_value_by_id(cs->type);

            DCHECKF(d != NULL, "a <counter-style-name> lexbor typed as value %u has no name", (unsigned)cs->type);
            name = d != NULL ? (const char *)d->name : "decimal";
            DCHECKF(cs_by_name(name) != NULL, "the predefined counter style name `%s` has no user-agent style", name);
        }
        /* Named residual: not covered is §2.1's tree-scoped name read from the declaration that wrote it; the
           name resolves from the tree scope of the element the counter is on, outward. The next diff carries
           the declaring sheet's tree scope with the computed value. Its absence would show as a ::part() or
           :host rule naming a style only its own tree defines, rendering `decimal`. */
        cs_lookup(cs_tree_root(scope), name, &s);
    }
    if (marker) cs_put(&out, s.prefix);
    cs_generate(&s, value, &chain, &out);
    if (marker) cs_put(&out, s.suffix);
    cs_style_free(&s);
    free(chain.v);
    return out.s;
}

char *counter_style_representation(lxb_dom_node_t *scope, const lxb_css_value_counter_style_t *cs, int value)
{
    return cs_text(scope, cs, value, false);
}

char *counter_style_marker_string(lxb_dom_node_t *scope, const lxb_css_value_counter_style_t *cs, int value)
{
    return cs_text(scope, cs, value, true);
}
