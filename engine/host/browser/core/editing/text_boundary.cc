// See text_boundary.h.
#include "core/editing/text_boundary.h"

#include <unicode/brkiter.h>
#include <unicode/uchar.h>
#include <unicode/utext.h>
#include <unicode/utf16.h>

#include <stdlib.h>

namespace {

// ICU's iterator of `kind` over the text of the call. It is rules and holds nothing of a call after the next one's text.
icu::BreakIterator *IteratorOver(icu::BreakIterator *(*make)(const icu::Locale &, UErrorCode &), icu::BreakIterator **held,
                                 const uint16_t *s, size_t n) {
  UErrorCode status = U_ZERO_ERROR;
  UText text = UTEXT_INITIALIZER;
  if (*held == nullptr) *held = make(icu::Locale::getRoot(), status);
  if (U_FAILURE(status)) abort();
  utext_openUChars(&text, reinterpret_cast<const UChar *>(s), static_cast<int64_t>(n), &status);
  (*held)->setText(&text, status);
  utext_close(&text);
  if (U_FAILURE(status)) abort();
  return *held;
}

icu::BreakIterator *Characters(const uint16_t *s, size_t n) {
  static icu::BreakIterator *held;
  return IteratorOver(icu::BreakIterator::createCharacterInstance, &held, s, n);
}

icu::BreakIterator *Words(const uint16_t *s, size_t n) {
  static icu::BreakIterator *held;
  return IteratorOver(icu::BreakIterator::createWordInstance, &held, s, n);
}

icu::BreakIterator *Sentences(const uint16_t *s, size_t n) {
  static icu::BreakIterator *held;
  return IteratorOver(icu::BreakIterator::createSentenceInstance, &held, s, n);
}

bool IsLineBreak(UChar c) { return c == '\n' || c == '\r'; }
bool IsWhitespace(UChar c) { return c == 0x00A0 || c == ' ' || c == '\n' || c == '\t'; }
// position_units_word.cc's IsWordBreak and IsWordBoundary.
bool IsWordBreak(UChar c) { return (u_isprint(c) && !IsWhitespace(c)) || U16_IS_SURROGATE(c) || IsLineBreak(c); }
bool IsWordBoundary(UChar c) { return u_ispunct(c) || (U_GET_GC_MASK(c) & U_GC_S_MASK) != 0 || U16_IS_SURROGATE(c); }

bool IsPictographic(UChar32 c) { return u_hasBinaryProperty(c, UCHAR_EXTENDED_PICTOGRAPHIC); }
bool IsSelector(UChar32 c) { return u_hasBinaryProperty(c, UCHAR_VARIATION_SELECTOR); }
bool IsModifier(UChar32 c) { return u_hasBinaryProperty(c, UCHAR_EMOJI_MODIFIER); }
bool IsKeycapBase(UChar32 c) { return (c >= '0' && c <= '9') || c == '#' || c == '*'; }
bool IsTag(UChar32 c) { return c >= 0xE0020 && c <= 0xE007E; }

// The code point before `*at`, which moves over it; -1 at the beginning.
UChar32 Before(const uint16_t *s, size_t *at) {
  UChar32 c = -1;
  if (*at > 0) U16_PREV(s, 0, *at, c);
  return c;
}

// The emoji sequence joined by U+200D to the pictograph that begins at `at`: where it begins.
size_t JoinedBefore(const uint16_t *s, size_t at) {
  for (;;) {
    size_t p = at;
    UChar32 c;
    if (Before(s, &p) != 0x200D) return at;
    c = Before(s, &p);
    if (IsSelector(c)) c = Before(s, &p);
    if (c < 0 || !IsPictographic(c)) return at;
    at = p;
    if (IsModifier(c)) {
      size_t q = at;
      UChar32 b = Before(s, &q);
      if (b >= 0 && IsSelector(b)) return u_hasBinaryProperty(Before(s, &q), UCHAR_EMOJI_MODIFIER_BASE) ? q : at;
      if (b < 0 || !u_hasBinaryProperty(b, UCHAR_EMOJI_MODIFIER_BASE)) return at;
      at = q;
    }
  }
}

}  // namespace

size_t text_boundary_next_character(const uint16_t *s, size_t n, size_t at) {
  if (at == n) return n;
  int32_t to = Characters(s, n)->following(static_cast<int32_t>(at));
  return to == icu::BreakIterator::DONE ? n : static_cast<size_t>(to);
}

size_t text_boundary_previous_character(const uint16_t *s, size_t n, size_t at) {
  if (at == 0) return 0;
  int32_t to = Characters(s, n)->preceding(static_cast<int32_t>(at));
  return to == icu::BreakIterator::DONE ? 0 : static_cast<size_t>(to);
}

size_t text_boundary_backspace(const uint16_t *s, size_t n, size_t at) {
  size_t p = at, q;
  UChar32 c = Before(s, &p), b;

  if (c < 0) return at;
  q = p;
  b = Before(s, &q);
  if (c == '\n') return b == '\r' ? q : p;
  if (u_hasBinaryProperty(c, UCHAR_REGIONAL_INDICATOR)) {
    // Flags are pairs counted from the first of the run.
    size_t first = p, r = p;
    while (u_hasBinaryProperty(Before(s, &r), UCHAR_REGIONAL_INDICATOR)) first = r;
    return (p - first) / 2 % 2 == 1 ? p - 2 : p;
  }
  if (c == 0x20E3) {
    if (b >= 0 && IsSelector(b)) b = Before(s, &q);
    return b >= 0 && IsKeycapBase(b) ? q : p;
  }
  if (c == 0xE007F) {
    while (IsTag(b)) b = Before(s, &q);
    if (b < 0) return p;
    if (IsModifier(b) || IsSelector(b)) b = Before(s, &q);
    return IsPictographic(b) ? q : p;
  }
  if (IsSelector(c)) {
    if (b < 0 || IsSelector(b) || (u_getCombiningClass(b) != 0 && !IsPictographic(b))) return p;
    return IsPictographic(b) ? JoinedBefore(s, q) : q;
  }
  if (IsModifier(c)) {
    if (b >= 0 && IsSelector(b)) {
      b = Before(s, &q);
      return b >= 0 && u_hasBinaryProperty(b, UCHAR_EMOJI_MODIFIER_BASE) ? q : p;
    }
    return b >= 0 && u_hasBinaryProperty(b, UCHAR_EMOJI_MODIFIER_BASE) ? JoinedBefore(s, q) : p;
  }
  return IsPictographic(c) ? JoinedBefore(s, p) : p;
}

size_t text_boundary_next_word(const uint16_t *s, size_t n, size_t at) {
  if (at == n) return n;
  icu::BreakIterator *it = Words(s, n);
  for (int32_t r = it->following(static_cast<int32_t>(at)); r != icu::BreakIterator::DONE; r = it->following(r)) {
    size_t to = static_cast<size_t>(r);
    if (to >= n) break;
    if (IsLineBreak(s[to])) return to;
    if (IsWordBoundary(s[to])) {
      if (u_isalnum(s[to - 1])) return to;
      continue;
    }
    if (IsWordBreak(s[to - 1])) return to;
  }
  return n;
}

size_t text_boundary_previous_word(const uint16_t *s, size_t n, size_t at) {
  if (at == 0) return 0;
  icu::BreakIterator *it = Words(s, n);
  size_t punctuation = SIZE_MAX;
  for (int32_t r = it->preceding(static_cast<int32_t>(at)); r != icu::BreakIterator::DONE; r = it->preceding(r)) {
    size_t to = static_cast<size_t>(r);
    if (IsWordBoundary(s[to])) {
      if (to > 0 && u_isalnum(s[to - 1])) return to;
      punctuation = to;
      continue;
    }
    if (punctuation != SIZE_MAX) return punctuation;
    if (IsWordBreak(s[to])) return to;
  }
  return 0;
}

size_t text_boundary_next_sentence(const uint16_t *s, size_t n, size_t at) {
  if (at == n) return n;
  int32_t to = Sentences(s, n)->following(static_cast<int32_t>(at));
  return to == icu::BreakIterator::DONE ? n : static_cast<size_t>(to);
}

size_t text_boundary_previous_sentence(const uint16_t *s, size_t n, size_t at) {
  if (at == 0) return 0;
  int32_t to = Sentences(s, n)->preceding(static_cast<int32_t>(at));
  return to == icu::BreakIterator::DONE ? 0 : static_cast<size_t>(to);
}

void text_boundary_word_around(const uint16_t *s, size_t n, size_t at, int before, size_t *start, size_t *end) {
  *start = *end = at;
  if (n == 0) return;
  if (before ? at == 0 : at == n) before = !before;
  icu::BreakIterator *it = Words(s, n);
  size_t in = before ? at - 1 : at;
  int32_t to = it->following(static_cast<int32_t>(in));
  *end = to == icu::BreakIterator::DONE ? n : static_cast<size_t>(to);
  to = it->preceding(static_cast<int32_t>(in) + 1);
  *start = to == icu::BreakIterator::DONE ? 0 : static_cast<size_t>(to);
}
