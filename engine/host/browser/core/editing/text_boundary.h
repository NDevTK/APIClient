/* The places in a text a caret moves between, over UTF-16 code units: UAX #29's grapheme clusters by ICU's rules, and the
 * words Blink's editing moves by over ICU's word breaks (Chromium 159.0.8154.112's position_units_word.cc, with the
 * behavior of Linux, whose word to the right ends before the space). Every offset is at most `n`. */
#ifndef ENGINE_HOST_BROWSER_CORE_EDITING_TEXT_BOUNDARY_H
#define ENGINE_HOST_BROWSER_CORE_EDITING_TEXT_BOUNDARY_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* The cluster boundary after and before `at`; `at` itself at that end of the text. */
size_t text_boundary_next_character(const uint16_t *s, size_t n, size_t at);
size_t text_boundary_previous_character(const uint16_t *s, size_t n, size_t at);
/* Where the text a Backspace at `at` deletes begins: Blink's BackspaceStateMachine, which takes one code point but whole
   a flag, a keycap, an emoji sequence, a character with its variation selector and a CR LF. */
size_t text_boundary_backspace(const uint16_t *s, size_t n, size_t at);
/* Blink's NextWordPosition and PreviousWordPosition; `at` where there is none. */
size_t text_boundary_next_word(const uint16_t *s, size_t n, size_t at);
size_t text_boundary_previous_word(const uint16_t *s, size_t n, size_t at);
/* The start of the next sentence of UAX #29, and of the one before `at`; the text's end and start where there is none. */
size_t text_boundary_next_sentence(const uint16_t *s, size_t n, size_t at);
size_t text_boundary_previous_sentence(const uint16_t *s, size_t n, size_t at);
/* The stretch between two word breaks that holds the character after `at`, or before it for `before`: what a double click
   selects. Empty in an empty text. */
void text_boundary_word_around(const uint16_t *s, size_t n, size_t at, int before, size_t *start, size_t *end);

#ifdef __cplusplus
}
#endif

#endif
