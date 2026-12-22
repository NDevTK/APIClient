// See core/intl/case_map.h.

#include "core/intl/case_map.h"

#include <stdlib.h>
#include <string.h>

#include <vector>

#include <unicode/brkiter.h>
#include <unicode/casemap.h>
#include <unicode/edits.h>
#include <unicode/locid.h>
#include <unicode/utf16.h>

namespace {

bool TagIs(const char *tag, size_t len, const char *lang) {
  if (tag == nullptr || len < 2) return false;
  if ((tag[0] | 0x20) != lang[0] || (tag[1] | 0x20) != lang[1]) return false;
  return len == 2 || tag[2] == '-' || tag[2] == '_' || tag[2] == '@';
}

// The word iterator finds boundaries only, so the root locale's serves every one. It is ICU's rules over whatever
// text a call sets, and holds nothing of a call after it.
icu::BreakIterator *WordIterator() {
  static icu::BreakIterator *words = [] {
    UErrorCode status = U_ZERO_ERROR;
    icu::BreakIterator *made = icu::BreakIterator::createWordInstance(icu::Locale::getRoot(), status);
    if (U_FAILURE(status)) abort();
    return made;
  }();
  return words;
}

}  // namespace

const char *case_map_locale(const char *tag, size_t len) {
  if (TagIs(tag, len, "tr") || TagIs(tag, len, "az")) return "tr";
  if (TagIs(tag, len, "el")) return "el";
  if (TagIs(tag, len, "lt")) return "lt";
  if (TagIs(tag, len, "nl")) return "nl";
  return "";
}

size_t case_map_apply(CaseMapType type, const char *locale, const uint16_t *src, size_t n, bool after_letter,
                      CaseMapChar **out) {
  // A letter before the text, already in title case, as Blink's CaseConvert puts one there.
  const size_t lead = type == CASE_MAP_TITLE && after_letter ? 1 : 0;
  std::vector<char16_t> in(lead, u'A');
  in.insert(in.end(), src, src + n);
  std::vector<char16_t> to(in.size() + 16);
  icu::Edits edits;
  int32_t len;
  if (in.size() > INT32_MAX) abort();
  for (;;) {
    UErrorCode status = U_ZERO_ERROR;
    const int32_t n16 = static_cast<int32_t>(in.size()), cap = static_cast<int32_t>(to.size());
    edits.reset();
    if (type == CASE_MAP_LOWER)
      len = icu::CaseMap::toLower(locale, 0, in.data(), n16, to.data(), cap, &edits, status);
    else if (type == CASE_MAP_UPPER)
      len = icu::CaseMap::toUpper(locale, 0, in.data(), n16, to.data(), cap, &edits, status);
    else
      len = icu::CaseMap::toTitle(locale, U_TITLECASE_NO_LOWERCASE, WordIterator(), in.data(), n16, to.data(), cap,
                                  &edits, status);
    if (status != U_BUFFER_OVERFLOW_ERROR) {
      if (U_FAILURE(status)) abort();
      break;
    }
    to.resize(static_cast<size_t>(len));
  }

  CaseMapChar *chars = static_cast<CaseMapChar *>(malloc((static_cast<size_t>(len) + 1) * sizeof *chars));
  if (chars == nullptr) abort();
  size_t count = 0;
  int32_t from = 0, at = 0;
  UErrorCode status = U_ZERO_ERROR;
  for (icu::Edits::Iterator e = edits.getFineIterator(); e.next(status);) {
    const int32_t old_end = from + e.oldLength(), new_end = at + e.newLength();
    // An edit that keeps the length maps unit for unit; any other maps as one sequence.
    const bool aligned = e.oldLength() == e.newLength();
    while (at < new_end) {
      UChar32 cp;
      const int32_t start = at;
      U16_NEXT(to.data(), at, new_end, cp);
      // The letter put before the text is the first unit, which ICU leaves as it is.
      if (from >= static_cast<int32_t>(lead)) {
        chars[count].cp = static_cast<uint32_t>(cp);
        chars[count].off = static_cast<uint32_t>(from) - static_cast<uint32_t>(lead);
        chars[count].len = static_cast<uint32_t>(aligned ? at - start : old_end - from);
        count++;
      }
      if (aligned) from += at - start;
    }
    from = old_end;
    at = new_end;
  }
  if (U_FAILURE(status) || at != len || from != static_cast<int32_t>(in.size())) abort();
  *out = chars;
  return count;
}
