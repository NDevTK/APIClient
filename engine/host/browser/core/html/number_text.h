/* The text a number field shows, beside its value: which characters a person may put into it, and the value it stands for.
 * HTML §4.10.5.1.13 "Number state (type=number)" leaves both to the user agent; they are Blink's, NumberInputType's
 * FilterBeforeTextInserted and ConvertFromVisibleValue with Locale's number conversion for the followed en-US. A field can
 * show a text with no value (`1e`), which is §4.10.21.1's suffering from bad input. */
#ifndef ENGINE_HOST_BROWSER_CORE_HTML_NUMBER_TEXT_H
#define ENGINE_HOST_BROWSER_CORE_HTML_NUMBER_TEXT_H

#include <stddef.h>
#include <stdint.h>

/* The characters of `typed` that go into the text `shown` in place of [`start`, `end`), all in UTF-16 code units: digits, a
   decimal point, an `e` and signs, each where the text around it can still become a number; full-width digits, signs and
   the full stop are their ASCII ones. Writes at most `typed_n` ASCII characters to `out` and answers how many. */
size_t number_text_filter(const uint16_t *shown, size_t shown_n, size_t start, size_t end, const uint16_t *typed,
                          size_t typed_n, char *out);

/* The string the text `s` is the value of before the value sanitization algorithm: without its ASCII white space, a
   leading `+` and a trailing decimal point, and as it is where it holds an `e` or a character that is no part of a number.
   Writes at most `n` bytes to `out` and answers how many. */
size_t number_text_value(const char *s, size_t n, char *out);

#endif
