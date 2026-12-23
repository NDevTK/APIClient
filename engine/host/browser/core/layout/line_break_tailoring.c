/* See core/layout/line_break_tailoring.h. */
#include <string.h>

#include <unicode/uchar.h>

#include "check.h"
#include "core/layout/line_break_tailoring.h"

#define TL_SOFT_HYPHEN 0x00ADU

static bool tl_is_wide(uint32_t cp)
{
    int32_t w = u_getIntPropertyValue((UChar32)cp, UCHAR_EAST_ASIAN_WIDTH);

    return w == U_EA_AMBIGUOUS || w == U_EA_FULLWIDTH || w == U_EA_WIDE;
}

/* css-text-4 §6.2's "iteration marks" 々 〻 ゝ ゞ ヽ ヾ. */
static bool tl_is_iteration_mark(uint32_t cp)
{
    return cp == 0x3005 || cp == 0x303B || cp == 0x309D || cp == 0x309E || cp == 0x30FD || cp == 0x30FE;
}

/* §6.2's "certain centered punctuation marks" ・ ： ； ･ ‼ ⁇ ⁈ ⁉ ！ ？. */
static bool tl_is_centered_punctuation(uint32_t cp)
{
    return cp == 0x30FB || cp == 0xFF1A || cp == 0xFF1B || cp == 0xFF65 || cp == 0x203C ||
           (cp >= 0x2047 && cp <= 0x2049) || cp == 0xFF01 || cp == 0xFF1F;
}

/* §6.2's "certain CJK hyphen-like characters" 〜 and ゠, and its "‐" and "–". */
static bool tl_is_cjk_hyphen(uint32_t cp)
{
    return cp == 0x301C || cp == 0x30A0;
}

static bool tl_is_hyphen(uint32_t cp)
{
    return cp == 0x2010 || cp == 0x2013;
}

/* §6.2's suffixes and prefixes: classes PO and PR whose East_Asian_Width is Ambiguous, Fullwidth or Wide. */
static bool tl_is_wide_affix(uint32_t cp, LineBreakClass c)
{
    return (c == LB_CLASS_PO || c == LB_CLASS_PR) && cp > 0x7F && tl_is_wide(cp);
}

/* The annex's class CJ, which line_break_class_of resolves to NS. */
static bool tl_is_small_kana(uint32_t cp, LineBreakClass c)
{
    return c == LB_CLASS_NS &&
           u_getIntPropertyValue((UChar32)cp, UCHAR_LINE_BREAK) == U_LB_CONDITIONAL_JAPANESE_STARTER;
}

bool line_break_reads_language(uint32_t cp)
{
    LineBreakClass c;

    if (cp < 0x80) return false;
    c = line_break_class_of(cp);
    return cp == 0x201C || tl_is_small_kana(cp, c) || tl_is_centered_punctuation(cp) || tl_is_cjk_hyphen(cp) || tl_is_hyphen(cp) ||
           tl_is_wide_affix(cp, c);
}

/* Whether §6.2's rules for a Chinese or Japanese text apply; Chrome applies them for Korean too, and reads `auto` as
   `normal` for Chinese alone. */
static bool tl_reads_cjk(const LineBreakStyle *s)
{
    if (s->language == LINE_BREAK_LANGUAGE_OTHER) return false;
    return s->strictness == LINE_BREAK_LOOSE || s->strictness == LINE_BREAK_NORMAL ||
           (s->strictness == LINE_BREAK_AUTO && s->language == LINE_BREAK_LANGUAGE_ZH);
}

/* A character §6.2 lets a line begin with that the annex does not (class NS): it breaks as an ideograph does. */
static bool tl_is_freed(const LineBreakStyle *s, uint32_t cp)
{
    if (s->strictness == LINE_BREAK_LOOSE && tl_is_iteration_mark(cp)) return true;
    return tl_reads_cjk(s) && (tl_is_cjk_hyphen(cp) ||
                               (s->strictness == LINE_BREAK_LOOSE && tl_is_centered_punctuation(cp)));
}

LineBreakLanguage line_break_language(const char *tag, size_t len)
{
    if (len < 2 || (len > 2 && tag[2] != '-' && tag[2] != '_')) return LINE_BREAK_LANGUAGE_OTHER;
    if ((tag[0] | 0x20) == 'z' && (tag[1] | 0x20) == 'h') return LINE_BREAK_LANGUAGE_ZH;
    if ((tag[0] | 0x20) == 'j' && (tag[1] | 0x20) == 'a') return LINE_BREAK_LANGUAGE_JA;
    if ((tag[0] | 0x20) == 'k' && (tag[1] | 0x20) == 'o') return LINE_BREAK_LANGUAGE_KO;
    return LINE_BREAK_LANGUAGE_OTHER;
}

LineBreakClass line_break_tailored_class(const LineBreakStyle *s, uint32_t cp)
{
    LineBreakClass c = line_break_class_of(cp);

    if (cp < 0x80) return c;
    /* Chrome's `strict` holds class CJ to a line's beginning but in a Korean text. */
    if ((s->strictness != LINE_BREAK_STRICT || s->language == LINE_BREAK_LANGUAGE_KO) && tl_is_small_kana(cp, c))
        return LB_CLASS_ID;
    if (tl_is_freed(s, cp)) return LB_CLASS_ID;
    return cp == 0x201C && tl_reads_cjk(s) ? LB_CLASS_OP : c;
}

/* Two characters U+0021 to U+007E break by a table of Chrome's (text_break_iterator.cc's kFastLineBreakTable), read
   before any rule of the annex and blind to every other character but the one before a hyphen. */
static bool tl_ascii_breaks(const uint32_t *cps, size_t i)
{
    uint32_t a = cps[i - 1], b = cps[i];

    if (a == '-') {
        if (b >= '0' && b <= '9')
            return i >= 2 && ((cps[i - 2] >= '0' && cps[i - 2] <= '9') || (cps[i - 2] >= 'A' && cps[i - 2] <= 'Z') ||
                              (cps[i - 2] >= 'a' && cps[i - 2] <= 'z'));
        return strchr("!$),./:;?]}", (int)b) == NULL;
    }
    if (a == '?') return strchr("!\"'),./:;?]}", (int)b) == NULL;
    return strchr("!\"#%&)*+,.:;=>\\]|}~", (int)a) != NULL && strchr("([{<", (int)b) != NULL;
}

/* Class SA, the scripts whose words are found without spaces, which LB1 resolves to AL or CM. */
static bool tl_is_complex(uint32_t cp)
{
    return u_getIntPropertyValue((UChar32)cp, UCHAR_LINE_BREAK) == U_LB_COMPLEX_CONTEXT;
}

/* `word-break: break-all`'s breaks beyond the annex's, by the classes of the two characters: css-text-4 §6.1 treats
   letters and numbers as ideographs, and Chrome breaks beside some punctuation with them. */
static bool tl_break_all(uint32_t a, uint32_t b)
{
    LineBreakClass l = line_break_class_of(a), r = line_break_class_of(b);
    bool word = l == LB_CLASS_AL || l == LB_CLASS_HL || l == LB_CLASS_NU;
    bool close = l == LB_CLASS_CL || l == LB_CLASS_CP || l == LB_CLASS_EX;
    bool sign = a == '+' || a == '|';

    if (b == TL_SOFT_HYPHEN) return false;
    if (b == '|' || b == '-')
        return word || close || l == LB_CLASS_IS || l == LB_CLASS_SY || l == LB_CLASS_PO || sign || a == TL_SOFT_HYPHEN;
    if (tl_is_complex(b) && !word && l != LB_CLASS_CP && a != '+') return false;
    switch (r) {
    case LB_CLASS_NU:
        if (l == LB_CLASS_HY) return true;
        /* fall through */
    case LB_CLASS_AL:
        return word || close || l == LB_CLASS_SY || l == LB_CLASS_IS || l == LB_CLASS_PO || sign;
    case LB_CLASS_HL:
        return word || l == LB_CLASS_CP || l == LB_CLASS_IS || l == LB_CLASS_PO || l == LB_CLASS_SY || a == '+';
    case LB_CLASS_PR:
        return word || close || l == LB_CLASS_PO || l == LB_CLASS_SY || sign || (b == '+' && l == LB_CLASS_IS);
    case LB_CLASS_OP:
        return word || l == LB_CLASS_SY;
    case LB_CLASS_PO:
        return l == LB_CLASS_EX || l == LB_CLASS_PO || (l == LB_CLASS_PR && a != '+');
    default:
        return false;
    }
}

/* `word-break: keep-all`'s letters and numbers: General_Category L and N, less class SA. */
static bool tl_keeps(uint32_t cp)
{
    return !tl_is_complex(cp) && (U_GET_GC_MASK((UChar32)cp) & (U_GC_L_MASK | U_GC_N_MASK)) != 0;
}

/* `loose` in a Chinese, Japanese or Korean text beside character `c`, which is `after` `other` or before it: Chrome
   breaks between `c` and an ideograph where it is a hyphen or a wide affix, between a wide affix and a Korean syllable
   or an emoji, between a wide prefix and a letter, and between a number and the affix it takes on that side, but for
   U+00B0. */
static bool tl_loose_affix(const LineBreakStyle *s, uint32_t other, uint32_t c, bool after)
{
    LineBreakClass k = line_break_class_of(c), o = line_break_tailored_class(s, other);
    bool ideograph = o == LB_CLASS_ID && !tl_is_freed(s, other);

    if (tl_is_hyphen(c)) return ideograph;
    if (!tl_is_wide_affix(c, k)) return false;
    if (ideograph || o == LB_CLASS_EB || o == LB_CLASS_H2 || o == LB_CLASS_H3 || o == LB_CLASS_JL ||
        o == LB_CLASS_JV || o == LB_CLASS_JT)
        return true;
    if (k == LB_CLASS_PR) return o == LB_CLASS_AL || o == LB_CLASS_HL || (o == LB_CLASS_NU && !after);
    return o == LB_CLASS_NU && after && c > 0xFF;
}

LineBreakAction line_break_tailor(const LineBreakStyle *s, const uint32_t *cps, size_t count, size_t i,
                                  LineBreakAction action)
{
    uint32_t a, b;
    LineBreakClass l, r;
    size_t j;

    DCHECK(s != NULL && i > 0 && i < count, "a line break was tailored at a boundary with no character on one side");
    if (action == LINE_BREAK_MANDATORY) return action;
    a = cps[i - 1];
    b = cps[i];
    if (s->strictness == LINE_BREAK_ANYWHERE) return b == 0x0020 ? action : LINE_BREAK_OPPORTUNITY;
    if (b == 0x0020 || b == 0x0009) return action;
    /* Chrome breaks after a space or a tab whatever follows, where LB11, LB13 and LB14 reach across spaces. */
    if (a == 0x0020 || a == 0x0009) return LINE_BREAK_OPPORTUNITY;
    if (a == TL_SOFT_HYPHEN && !s->soft_hyphens) return LINE_BREAK_PROHIBITED;
    if (a > 0x20 && a < 0x7F && b > 0x20 && b < 0x7F)
        action = tl_ascii_breaks(cps, i) ? LINE_BREAK_OPPORTUNITY : LINE_BREAK_PROHIBITED;
    l = line_break_class_of(a);
    r = line_break_class_of(b);
    if (r == LB_CLASS_CM || r == LB_CLASS_ZWJ) return action;
    /* LB9: a combining mark has its base's class. */
    for (j = i - 1; j > 0 && (l == LB_CLASS_CM || l == LB_CLASS_ZWJ); l = line_break_class_of(a)) a = cps[--j];
    if ((r == LB_CLASS_PO && tl_is_freed(s, a)) || (l == LB_CLASS_PR && tl_is_freed(s, b))) return LINE_BREAK_OPPORTUNITY;
    if (s->strictness == LINE_BREAK_LOOSE) {
        if (l == LB_CLASS_IN && r == LB_CLASS_IN) return LINE_BREAK_OPPORTUNITY;
        if (tl_reads_cjk(s) && (tl_loose_affix(s, a, b, true) || tl_loose_affix(s, b, a, false))) return LINE_BREAK_OPPORTUNITY;
    }
    if (s->word == WORD_BREAK_BREAK_ALL && tl_break_all(a, b)) return LINE_BREAK_OPPORTUNITY;
    if (s->word == WORD_BREAK_KEEP_ALL && tl_keeps(a) && tl_keeps(b)) return LINE_BREAK_PROHIBITED;
    return action;
}
