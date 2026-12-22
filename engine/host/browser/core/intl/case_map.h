/* Unicode's full case mappings, locale tailoring included, by ICU4C's C++ icu::CaseMap: the calls Blink's CaseMap
   makes for css-text-3 §2.1 "Case Transforms: the text-transform property" (Chromium 159.0.8154.112
   third_party/blink/renderer/platform/wtf/text/case_map.cc). The unit is C++ because the mapping back to the source
   (icu::Edits) is in no C API; engine/icu_binding.mjs compiles it, and this header is its C contract. */
#ifndef ENGINE_HOST_BROWSER_CORE_INTL_CASE_MAP_H
#define ENGINE_HOST_BROWSER_CORE_INTL_CASE_MAP_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef enum {
    CASE_MAP_LOWER = 1,
    CASE_MAP_UPPER,
    CASE_MAP_TITLE           /* each word's first letter in title case, the rest as they stand */
} CaseMapType;

/* One mapped code point, and the source code units `[off, off + len)` it came from: one character of the source, or
   the sequence ICU mapped as one. Characters that share a source share its range. An unpaired surrogate maps to
   itself. */
typedef struct {
    uint32_t cp;
    uint32_t off, len;
} CaseMapChar;

/* The language ICU tailors its mappings for, from a BCP 47 tag of `len` bytes (NULL for an unknown language):
   "tr" for Turkish and Azeri, "el", "lt", "nl", or "" where no mapping depends on it. */
const char *case_map_locale(const char *tag, size_t len);

/* Maps the `n` > 0 UTF-16 code units at `src`, whole context included in them but for `after_letter`, which only
   CASE_MAP_TITLE reads: a letter stands before `src`, so its first character starts no word. Answers how many
   characters it stored at `*out`, a malloc'd array the caller frees; zero where the mapping removed them all. */
size_t case_map_apply(CaseMapType type, const char *locale, const uint16_t *src, size_t n, bool after_letter,
                      CaseMapChar **out);

#ifdef __cplusplus
}
#endif

#endif
