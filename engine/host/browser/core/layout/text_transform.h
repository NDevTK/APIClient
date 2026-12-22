/* css-text-4 §2.1 "Case Transforms: the text-transform property" over a text's characters, ahead of css-text-3 §4.1's
 * white space processing as Blink's LayoutText applies it. Text layout (core/layout/text_run.h) and innerText
 * (core/html/inner_text.c) read one text through it, so what is measured, painted and answered is one string.
 *
 * Chrome 159.0.8154.112's grammar is `none | capitalize | uppercase | lowercase | math-auto`: it ships neither
 * `full-width` nor `full-size-kana`. */
#ifndef ENGINE_HOST_BROWSER_CORE_LAYOUT_TEXT_TRANSFORM_H
#define ENGINE_HOST_BROWSER_CORE_LAYOUT_TEXT_TRANSFORM_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <lexbor/dom/dom.h>

#include "core/css/css_keyword.h"
#include "core/intl/case_map.h"

/* What a style asks of its text: the computed `text-transform` and the content language's case mapping. */
typedef struct {
    CssKeyword transform;
    const char *locale;       /* case_map_locale's, static */
} TextTransform;

/* What stands before a text that no text precedes in its inline formatting context, and after a forced line break or
   an atomic inline: no letter, so a word starts. */
#define TEXT_TRANSFORM_NO_CHARACTER 0x0020U

/* `style`'s transform; its computed `text-transform` must be answerable. */
TextTransform text_transform_of(lxb_dom_element_t *style);

/* Transforms the piece of the UTF-8 text `data[0, len)` that begins at byte `pos` < `len`, and answers the byte the
   piece ends at. `transform` is not `none`. A piece ends where neither a word nor a case mapping's context spans, so
   a text taken piece by piece reads as the whole; it is a stint's worth of characters where the text allows one.
   `previous` is the code point before the piece, this text's or the previous text's of the formatting context
   (`capitalize` across an inline box's edge), or TEXT_TRANSFORM_NO_CHARACTER. `*out` is a malloc'd array the caller
   frees of `*n` characters, whose sources count UTF-16 code units from the piece's start; `*units` is the piece's
   length in them. */
size_t text_transform_piece(const TextTransform *t, const lxb_char_t *data, size_t len, size_t pos, uint32_t previous,
                            CaseMapChar **out, size_t *n, uint32_t *units);

#endif
