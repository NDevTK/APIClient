/* ECMA-402 §6.2.2 CanonicalizeUnicodeLocaleId by ICU4C's C++ Locale API, the binding V8's
   Intl::ValidateAndCanonicalizeUnicodeLocaleId calls: icu::Locale::forLanguageTag, icu::LocaleBuilder (which
   validates), icu::Locale::canonicalize (UTS #35 Annex C, every CLDR alias included) and toLanguageTag. The unit
   is C++ because that API is (engine/icu_binding.mjs compiles it with ICU's own compiler and configuration);
   this header is its C contract. */
#ifndef ENGINE_HOST_BROWSER_CORE_INTL_UNICODE_LOCALE_ID_H
#define ENGINE_HOST_BROWSER_CORE_INTL_UNICODE_LOCALE_ID_H

#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Writes the canonical BCP 47 form of `tag` into `out` (`cap` bytes, NUL-terminated) and answers its length, or
   -1 when ICU refuses the tag (the caller's RangeError). The answer is never truncated: one that would not fit
   answers -2, which no caller's buffer may reach. Allocates nothing that outlives the call. */
int unicode_locale_id_canonicalize(const char *tag, char *out, size_t cap);

#ifdef __cplusplus
}
#endif

#endif
