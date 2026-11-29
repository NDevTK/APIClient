// ECMA-402 §6.2.2 CanonicalizeUnicodeLocaleId through ICU4C's C++ Locale API; see unicode_locale_id.h.

#include "core/intl/unicode_locale_id.h"

#include <string.h>

#include <string>

#include <unicode/localebuilder.h>
#include <unicode/locid.h>

int unicode_locale_id_canonicalize(const char *tag, char *out, size_t cap) {
  UErrorCode status = U_ZERO_ERROR;
  icu::Locale locale = icu::Locale::forLanguageTag(tag, status);
  if (U_FAILURE(status) || locale.isBogus()) return -1;
  // LocaleBuilder::setLocale and build validate every subtag, as V8 asks them to before canonicalizing.
  locale = icu::LocaleBuilder().setLocale(locale).build(status);
  locale.canonicalize(status);
  if (U_FAILURE(status) || locale.isBogus()) return -1;
  std::string bcp47 = locale.toLanguageTag<std::string>(status);
  if (U_FAILURE(status)) return -1;
  if (bcp47.size() + 1 > cap) return -2;
  memcpy(out, bcp47.c_str(), bcp47.size() + 1);
  return static_cast<int>(bcp47.size());
}
