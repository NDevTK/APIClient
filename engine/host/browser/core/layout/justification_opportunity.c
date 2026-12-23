/* See core/layout/justification_opportunity.h. */
#include <stddef.h>

#include <unicode/uchar.h>
#include <unicode/uscript.h>

#include "check.h"
#include "core/layout/justification_opportunity.h"

/* Blink's Character::IsCjkIdeographOrSymbol (platform/text/character_property_data.h) without the characters of ICU's
   Emoji_Presentation, which it adds to them: ideographs, kana, bopomofo, the symbols set among them, and the pictographs that
   take part in an emoji sequence. */
static const struct { uint32_t lo, hi; } CJK[] = {
    { 0x2C7, 0x2C7 }, { 0x2CA, 0x2CB }, { 0x2D9, 0x2D9 }, { 0x2020, 0x2021 }, { 0x2030, 0x2030 }, { 0x203B, 0x203C },
    { 0x2042, 0x2042 }, { 0x2047, 0x2049 }, { 0x2051, 0x2051 }, { 0x20DD, 0x20DE }, { 0x2100, 0x2100 },
    { 0x2103, 0x2103 }, { 0x2105, 0x2105 }, { 0x2109, 0x210A }, { 0x2113, 0x2113 }, { 0x2116, 0x2116 },
    { 0x2121, 0x2121 }, { 0x212B, 0x212B }, { 0x213B, 0x213B }, { 0x2150, 0x2152 }, { 0x2156, 0x215A },
    { 0x2160, 0x216B }, { 0x2170, 0x217B }, { 0x217F, 0x217F }, { 0x2189, 0x2189 }, { 0x2194, 0x2195 },
    { 0x2307, 0x2307 }, { 0x2312, 0x2312 }, { 0x23BE, 0x23CC }, { 0x23CE, 0x23CE }, { 0x2423, 0x2423 },
    { 0x2460, 0x2492 }, { 0x249C, 0x24FF }, { 0x25A0, 0x25A2 }, { 0x25AA, 0x25AB }, { 0x25B1, 0x25B3 },
    { 0x25B6, 0x25B7 }, { 0x25BC, 0x25BD }, { 0x25C0, 0x25C1 }, { 0x25C6, 0x25C7 }, { 0x25C9, 0x25C9 },
    { 0x25CB, 0x25CC }, { 0x25CE, 0x25D3 }, { 0x25E2, 0x25E6 }, { 0x25EF, 0x25EF }, { 0x2600, 0x2603 },
    { 0x2605, 0x2606 }, { 0x260E, 0x260E }, { 0x2616, 0x2617 }, { 0x261D, 0x261D }, { 0x2620, 0x2620 },
    { 0x2640, 0x2640 }, { 0x2642, 0x2642 }, { 0x2660, 0x266F }, { 0x2672, 0x267D }, { 0x2695, 0x2696 },
    { 0x26A0, 0x26A0 }, { 0x26A7, 0x26A7 }, { 0x26D3, 0x26D3 }, { 0x26F9, 0x26F9 }, { 0x2708, 0x2708 },
    { 0x270C, 0x270D }, { 0x2713, 0x2713 }, { 0x271A, 0x271A }, { 0x273F, 0x2740 }, { 0x2744, 0x2744 },
    { 0x2756, 0x2756 }, { 0x2763, 0x2764 }, { 0x2776, 0x277F }, { 0x27A1, 0x27A1 }, { 0x2B1A, 0x2B1A },
    { 0x2E80, 0x2FDF }, { 0x2FF0, 0x302D }, { 0x3031, 0x312F }, { 0x3190, 0x31EF }, { 0x3200, 0x9FFF },
    { 0xF860, 0xF862 }, { 0xF900, 0xFAFF }, { 0xFE10, 0xFE12 }, { 0xFE19, 0xFE19 }, { 0xFE30, 0xFE6F },
    { 0xFF00, 0xFF0C }, { 0xFF0E, 0xFF1A }, { 0xFF1D, 0xFF1D }, { 0xFF1F, 0xFFEF }, { 0x16FE0, 0x18AFF },
    { 0x1B000, 0x1B12F }, { 0x1B170, 0x1B2FF }, { 0x1F100, 0x1F100 }, { 0x1F110, 0x1F129 }, { 0x1F130, 0x1F149 },
    { 0x1F150, 0x1F169 }, { 0x1F170, 0x1F189 }, { 0x1F200, 0x1F200 }, { 0x1F202, 0x1F219 }, { 0x1F21B, 0x1F22E },
    { 0x1F230, 0x1F231 }, { 0x1F237, 0x1F237 }, { 0x1F23B, 0x1F24F }, { 0x1F252, 0x1F2FF }, { 0x1F321, 0x1F32C },
    { 0x1F336, 0x1F336 }, { 0x1F37D, 0x1F37D }, { 0x1F394, 0x1F39F }, { 0x1F3CB, 0x1F3CE }, { 0x1F3D4, 0x1F3DF },
    { 0x1F3F1, 0x1F3F3 }, { 0x1F3F5, 0x1F3F7 }, { 0x1F43F, 0x1F43F }, { 0x1F441, 0x1F441 }, { 0x1F4FD, 0x1F4FE },
    { 0x1F53E, 0x1F54A }, { 0x1F54F, 0x1F54F }, { 0x1F568, 0x1F579 }, { 0x1F57B, 0x1F594 }, { 0x1F597, 0x1F5A3 },
    { 0x1F5A5, 0x1F5FA }, { 0x1F650, 0x1F67F }, { 0x1F6C6, 0x1F6CB }, { 0x1F6CD, 0x1F6CF }, { 0x1F6D3, 0x1F6D4 },
    { 0x1F6D9, 0x1F6DB }, { 0x1F6E0, 0x1F6EA }, { 0x1F6ED, 0x1F6F3 }, { 0x1F6FD, 0x1F6FF }, { 0x1F900, 0x1F90B },
    { 0x1F93B, 0x1F93B }, { 0x1F946, 0x1F946 }, { 0x1FAC9, 0x1FACC }, { 0x20000, 0x2FFFF },
};

static bool jo_is_cjk(uint32_t cp)
{
    size_t lo = 0, hi = sizeof CJK / sizeof CJK[0];

    if (cp < CJK[0].lo) return false;
    while (lo < hi) {
        size_t mid = lo + (hi - lo) / 2;

        if (CJK[mid].hi < cp) lo = mid + 1;
        else hi = mid;
    }
    return (lo < sizeof CJK / sizeof CJK[0] && CJK[lo].lo <= cp) ||
           u_hasBinaryProperty((UChar32)cp, UCHAR_EMOJI_PRESENTATION);
}

/* css-text-4 Appendix D's cursive scripts, whose letters join. */
static bool jo_is_cursive(uint32_t cp)
{
    UErrorCode err = U_ZERO_ERROR;
    UScriptCode sc = uscript_getScript((UChar32)cp, &err);

    CHECKF(U_SUCCESS(err), "ICU's uscript_getScript failed on U+%04X (%s)", (unsigned)cp, u_errorName(err));
    return sc == USCRIPT_ARABIC || sc == USCRIPT_HANIFI_ROHINGYA || sc == USCRIPT_MANDAIC || sc == USCRIPT_MONGOLIAN ||
           sc == USCRIPT_NKO || sc == USCRIPT_PHAGS_PA || sc == USCRIPT_SYRIAC;
}

JustificationOpportunity justification_opportunity(JustificationContext *c, CssKeyword method, uint32_t cp)
{
    const JustificationOpportunity none = { false, false };
    const bool space = cp == 0x0020 || cp == 0x0009 || cp == 0x000A || cp == 0x00A0;
    const JustificationType before = c->previous;
    bool near_side;

    if (u_hasBinaryProperty((UChar32)cp, UCHAR_DEFAULT_IGNORABLE_CODE_POINT)) return none;
    c->previous = cp == JUSTIFICATION_ATOMIC ? JUSTIFICATION_ATOMIC_INLINE
                  : jo_is_cursive(cp)        ? JUSTIFICATION_CURSIVE
                                             : JUSTIFICATION_NORMAL;
    switch (method) {
    case CSS_KEYWORD_AUTO:
    case CSS_KEYWORD_INTER_WORD:
        if (space) {
            c->after = true;
            return (JustificationOpportunity){ false, true };
        }
        if (method == CSS_KEYWORD_INTER_WORD || !jo_is_cjk(cp)) {
            c->after = false;
            return none;
        }
        break;
    case CSS_KEYWORD_INTER_CHARACTER:
        /* Atomic inlines and joined letters are expanded where they meet something else, never among themselves. */
        if (c->previous != JUSTIFICATION_NORMAL) {
            near_side = !c->after && before != c->previous;
            c->after = false;
            return (JustificationOpportunity){ near_side, false };
        }
        break;
    default:
        DCHECK(method == CSS_KEYWORD_NONE, "a computed `text-justify` is none of the four values its row admits");
        c->after = false;
        return none;
    }
    near_side = !c->after;
    c->after = true;
    return (JustificationOpportunity){ near_side, true };
}
