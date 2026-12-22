/* See core/layout/text_transform.h. */
#include <stdlib.h>

#include <lexbor/encoding/decode.h>
#include <unicode/uchar.h>
#include <unicode/utf16.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/dom/element_language.h"
#include "core/layout/text_transform.h"

/* The characters a piece takes before it looks for a place to end. */
#define TT_PIECE 256

TextTransform text_transform_of(lxb_dom_element_t *style)
{
    TextTransform t = { css_computed_keyword(style, "text-transform"), "" };

    if (t.transform != CSS_KEYWORD_NONE && t.transform != CSS_KEYWORD_MATH_AUTO) {
        size_t len;
        const char *lang = element_style_locale(style, &len);

        t.locale = case_map_locale(lang, len);
    }
    return t;
}

/* Whether a word goes on from `previous`, Blink's ShouldUseLetterSentinel (Chromium 159.0.8154.112 case_map.cc). */
static bool tt_continues_word(uint32_t previous)
{
    if (previous <= 0xFFFF) return u_isalpha((UChar32)previous);
    return u_getIntPropertyValue((UChar32)previous, UCHAR_WORD_BREAK) == U_WB_ALETTER;
}

/* Whether a piece may end after `c`. White space bounds a word on both its sides ([UAX29] WB3a to WB3d), and a
   run of it is taken whole; a case mapping's context (Unicode §3.13 "Default Case Algorithms") reaches past a
   character that is cased, case-ignorable or a combining mark, and no other. */
static bool tt_ends_after(CssKeyword transform, uint32_t c, uint32_t next)
{
    if (transform == CSS_KEYWORD_CAPITALIZE)
        return (c == ' ' || c == '\t' || c == '\n') && next != ' ' && next != '\t' && next != '\n' &&
               u_getCombiningClass((UChar32)next) == 0;
    return !u_hasBinaryProperty((UChar32)c, UCHAR_CASED) && !u_hasBinaryProperty((UChar32)c, UCHAR_CASE_IGNORABLE) &&
           u_getCombiningClass((UChar32)c) == 0;
}

/* MathML Core's italic mappings table, as Blink's ItalicMathVariant maps it (Chromium 159.0.8154.112
   third_party/blink/renderer/platform/wtf/text/math_transform.cc). */
static uint32_t tt_italic(uint32_t c)
{
    static const struct { uint32_t c, to; } ONE[] = {
        { 'h', 0x210E }, { 0x0131, 0x1D6A4 }, { 0x0237, 0x1D6A5 }, { 0x03F4, 0x1D6F3 }, { 0x2207, 0x1D6FB },
        { 0x2202, 0x1D715 }, { 0x03F5, 0x1D716 }, { 0x03D1, 0x1D717 }, { 0x03F0, 0x1D718 }, { 0x03D5, 0x1D719 },
        { 0x03F1, 0x1D71A }, { 0x03D6, 0x1D71B },
    };
    size_t i;

    for (i = 0; i < sizeof ONE / sizeof ONE[0]; i++)
        if (ONE[i].c == c) return ONE[i].to;
    if (c >= 'A' && c <= 'Z') return 0x1D434 + (c - 'A');
    if (c >= 'a' && c <= 'z') return 0x1D44E + (c - 'a');
    if (c >= 0x0391 && c <= 0x03A9 && c != 0x03A2) return 0x1D6E2 + (c - 0x0391);
    if (c >= 0x03B1 && c <= 0x03C9) return 0x1D6FC + (c - 0x03B1);
    return c;
}

size_t text_transform_piece(const TextTransform *t, const lxb_char_t *data, size_t len, size_t pos, uint32_t previous,
                            CaseMapChar **out, size_t *n, uint32_t *units)
{
    const lxb_char_t *p = data + pos, *end = data + len;
    uint16_t *src;
    size_t cap = TT_PIECE * 2 + 2, k = 0, taken = 0, i, at;
    uint32_t next;
    CaseMapType type;

    DCHECK(t->transform != CSS_KEYWORD_NONE && pos < len, "text-transform was asked for no transform or no text");
    CHECK((src = malloc(cap * sizeof *src)) != NULL, "out of memory transforming a text's case");
    next = (uint32_t)lxb_encoding_decode_valid_utf_8_single(&p, end);
    for (at = (size_t)(p - data);; at = (size_t)(p - data)) {
        uint32_t c = next;

        DCHECK(c != (uint32_t)LXB_ENCODING_DECODE_ERROR, "a DOM string held bytes that are not well-formed UTF-8");
        if (k + 2 > cap) {
            uint16_t *grown = realloc(src, 2 * cap * sizeof *src);

            CHECK(grown != NULL, "out of memory transforming a text's case");
            src = grown;
            cap *= 2;
        }
        if (c > 0xFFFF) {
            src[k++] = U16_LEAD(c);
            src[k++] = U16_TRAIL(c);
        } else {
            src[k++] = (uint16_t)c;
        }
        taken++;
        if (p == end) break;
        next = (uint32_t)lxb_encoding_decode_valid_utf_8_single(&p, end);
        if (taken >= TT_PIECE && tt_ends_after(t->transform, c, next)) break;
    }
    *units = (uint32_t)k;
    switch (t->transform) {
    case CSS_KEYWORD_UPPERCASE: type = CASE_MAP_UPPER; break;
    case CSS_KEYWORD_LOWERCASE: type = CASE_MAP_LOWER; break;
    case CSS_KEYWORD_CAPITALIZE: type = CASE_MAP_TITLE; break;
    default:
        DCHECK(t->transform == CSS_KEYWORD_MATH_AUTO, "a text-transform keyword its grammar does not hold");
        CHECK((*out = malloc(taken * sizeof **out)) != NULL, "out of memory transforming a text");
        /* MathML Core §4.2 "The math-auto transform" applies to a text of one character. */
        for (i = 0, *n = 0; i < k; (*n)++) {
            uint32_t from = (uint32_t)i;
            UChar32 c;

            U16_NEXT(src, i, k, c);
            (*out)[*n] = (CaseMapChar){ pos == 0 && at == len && k == 1 ? tt_italic((uint32_t)c) : (uint32_t)c, from,
                                        (uint32_t)i - from };
        }
        free(src);
        return at;
    }
    *n = case_map_apply(type, t->locale, src, k, type == CASE_MAP_TITLE && tt_continues_word(previous), out);
    free(src);
    return at;
}
