/* The text a number field shows. See number_text.h. */
#include <stdbool.h>
#include <string.h>

#include "check.h"
#include "core/html/number_text.h"

static bool nt_is_e(uint16_t c) { return c == 'e' || c == 'E'; }
static bool nt_is_sign(uint16_t c) { return c == '+' || c == '-'; }

/* NumberInputType::NormalizeFullWidthNumberChars; U+30FC is what a Japanese input method enters for a lone minus. */
static uint16_t nt_ascii(uint16_t c)
{
    if (c >= 0xFF10 && c <= 0xFF19) return (uint16_t)(c - 0xFF10 + '0');
    if (c == 0x30FC || c == 0xFF0D) return '-';
    return c == 0xFF0E ? '.' : c;
}

/* What the filter asks of the text on one side of the caret. */
typedef struct {
    size_t n, signs;
    bool   e, point, sign_not_after_e;   /* the last of the text's first sign only, as Locale::HasSignNotAfterE asks */
    uint16_t first, last;
} NtHalf;

static void nt_add(NtHalf *h, uint16_t c)
{
    if (nt_is_sign(c) && h->signs++ == 0) h->sign_not_after_e = h->n == 0 || !nt_is_e(h->last);
    if (h->n++ == 0) h->first = c;
    h->e |= nt_is_e(c);
    h->point |= c == '.';
    h->last = c;
}

static bool nt_admits(const NtHalf *left, const NtHalf *right, uint16_t c)
{
    bool e = left->e || right->e, sign_next = right->n != 0 && nt_is_sign(right->first);

    if (c == '.') return !left->point && !right->point && !left->e && !(right->signs != 0 && right->sign_not_after_e);
    if (nt_is_e(c)) return !e && !right->point;
    if (nt_is_sign(c))
        return left->signs + right->signs < 2 && !(e && left->n != 0 && !nt_is_e(left->last)) && !sign_next &&
               !(c == '+' && e && left->n == 0);
    return c >= '0' && c <= '9' && !(sign_next && (left->n == 0 || nt_is_e(left->last)));
}

size_t number_text_filter(const uint16_t *shown, size_t shown_n, size_t start, size_t end, const uint16_t *typed,
                          size_t typed_n, char *out)
{
    NtHalf left = { 0 }, right = { 0 };
    size_t i, n = 0;

    DCHECK(start <= end && end <= shown_n, "a number field's edit is outside the text it shows");
    for (i = 0; i < start; i++) nt_add(&left, shown[i]);
    for (i = end; i < shown_n; i++) nt_add(&right, shown[i]);
    for (i = 0; i < typed_n; i++) {
        uint16_t c = nt_ascii(typed[i]);

        if (!nt_admits(&left, &right, c)) continue;
        nt_add(&left, c);
        out[n++] = (char)c;
    }
    return n;
}

size_t number_text_value(const char *s, size_t n, char *out)
{
    size_t i, k = 0, first, points = 0;
    bool negative;

    if (memchr(s, 'e', n) != NULL || memchr(s, 'E', n) != NULL) {
        memcpy(out, s, n);
        return n;
    }
    for (i = 0; i < n; i++)
        if (strchr(" \t\n\f\r", s[i]) == NULL || s[i] == '\0') out[k++] = s[i];
    negative = k != 0 && out[0] == '-';
    first = negative || (k >= 2 && out[0] == '+') ? 1 : 0;
    for (i = first; i < k; i++) {
        if (out[i] == '.') points++;
        else if (out[i] < '0' || out[i] > '9') return k;
    }
    if (first == 1 && !negative) memmove(out, out + 1, --k);
    if (k >= 2 && out[k - 1] == '.' && points < 2) k--;
    return k;
}
