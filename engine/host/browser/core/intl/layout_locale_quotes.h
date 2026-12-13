/* css-content-3 §4.1 "Quotation Mark System: the quotes property"'s `auto`: "A typographically appropriate
 * quotation mark system is automatically chosen by the UA based on the content language", as Chrome 155.0.8059.84
 * chooses it. Blink's LayoutLocale::GetQuotesData under its own name: CLDR's delimiters as ICU's ulocdata answers
 * them from the ICU data the followed Chromium ships (engine/icu.mjs), for the first ICU locale that a
 * case-insensitive match of the language, or of the language with its trailing subtags removed one at a time,
 * names. */
#ifndef ENGINE_HOST_BROWSER_CORE_INTL_LAYOUT_LOCALE_QUOTES_H
#define ENGINE_HOST_BROWSER_CORE_INTL_LAYOUT_LOCALE_QUOTES_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/* The two quotation mark pairs of content language `lang` (`len` bytes, BCP 47), outermost first:
   `marks[0]` and `marks[1]` open and close the outer pair, `marks[2]` and `marks[3]` the inner one. False
   where no ICU locale the language reaches has four one-code-unit delimiters (Blink then uses
   LAYOUT_LOCALE_BASIC_QUOTES). */
bool layout_locale_quotes(const char *lang, size_t len, uint16_t marks[4]);

/* Blink's BasicQuotesData: the marks of a quote whose style has no locale or whose locale has none. */
extern const uint16_t LAYOUT_LOCALE_BASIC_QUOTES[4];

#endif
