/* solver/input_text.c — a source's text for the tests a path passed (see input_text.h). */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "solver/input_text.h"
#include "solver/reclaim.h"

/* The longest text a guess is worth: Chrome opens no longer address (url::kMaxURLChars). */
#define INPUT_TEXT_UNITS_MAX (2 * 1024 * 1024)

static bool in_range(const InputFact *f, double v)
{
    if (f->has_lo && !(f->lo_incl ? v >= f->lo : v > f->lo)) return false;
    return !f->has_hi || (f->hi_incl ? v <= f->hi : v < f->hi);
}

/* The number `s` spells in decimal digits, NAN for any other text. */
static double digits_of(const char *s)
{
    double v = 0;

    if (!*s) return NAN;
    for (; *s; s++) {
        if (*s < '0' || *s > '9') return NAN;
        v = v * 10 + (*s - '0');
    }
    return v;
}

static bool fact_holds(const InputFact *f, const char *text)
{
    const size_t n = strlen(text), len = n ? n + (size_t)f->lead : 0;
    const double number = f->read == INPUT_LENGTH ? (double)len : digits_of(text);

    if (f->equals && (f->read == INPUT_LENGTH ? digits_of(f->equals) != (double)len : strcmp(f->equals, text) != 0)) return false;
    for (int i = 0; i < f->n_not_equal; i++)
        if (f->read == INPUT_LENGTH ? digits_of(f->not_equal[i]) == (double)len : !strcmp(f->not_equal[i], text)) return false;
    if ((f->has_lo || f->has_hi) && !in_range(f, number)) return false;
    if (f->truth < 0 || f->equals) return true;   /* a text it equals has the truth of that text */
    return (f->read == INPUT_TEXT ? n > 0 : number > 0) == (f->truth == 1);
}

static bool all_hold(const InputFact *f, int n, const char *text)
{
    for (int i = 0; i < n; i++) if (!fact_holds(&f[i], text)) return false;
    return true;
}

/* The least integer not below 0 that `f`'s interval holds, -1 for none. */
static double range_member(const InputFact *f)
{
    double v = f->has_lo ? fmax(0, f->lo_incl ? ceil(f->lo) : floor(f->lo) + 1) : f->has_hi ? 0 : 1;

    return in_range(f, v) && v < 1e15 ? v : -1;
}

/* `text` itself where every fact holds of it, copied; else NULL. */
static char *tried(const InputFact *f, int n, const char *text)
{
    char *out;

    if (!all_hold(f, n, text)) return NULL;
    out = reclaim_strdup(text);
    CHECK(out, "input text: OOM keeping a source's text");
    return out;
}

/* The digits `1`, as many as the longest length a fact asks for. */
static char *tried_long(const InputFact *f, int n)
{
    double len = 0;
    char *s, *out;

    for (int i = 0; i < n; i++)
        if (f[i].read == INPUT_LENGTH) {
            double v = f[i].equals ? digits_of(f[i].equals) : range_member(&f[i]);

            len = fmax(len, (isnan(v) || v < 0 ? 0 : v) - f[i].lead);
        }
    if (len < 1 || len > INPUT_TEXT_UNITS_MAX) return NULL;
    s = reclaim_malloc((size_t)len + 1);
    CHECK(s, "input text: OOM spelling a source's text");
    memset(s, '1', (size_t)len);
    s[(size_t)len] = 0;
    out = tried(f, n, s);
    free(s);
    return out;
}

/* The text of one value every fact of `f` is of. */
static char *text_of_one(const InputFact *f, int n)
{
    char *out, num[32];

    if ((out = tried(f, n, "")) || (out = tried(f, n, "1"))) return out;
    for (int i = 0; i < n; i++)
        if (f[i].equals && f[i].read != INPUT_LENGTH && (out = tried(f, n, f[i].equals))) return out;
    for (int i = 0; i < n; i++) {
        double v = f[i].read == INPUT_LENGTH || !(f[i].has_lo || f[i].has_hi) ? -1 : range_member(&f[i]);

        if (v < 0) continue;
        snprintf(num, sizeof num, "%.0f", v);
        if ((out = tried(f, n, num))) return out;
    }
    return tried_long(f, n);
}

/* The next element the display `at` takes out of a list (`.split("=").1`), or NULL: its separator into `sep` and its index into
   `*index`; answers what follows it. */
static const char *next_element(const char *at, char sep[8], int *index)
{
    static const char SPLIT[] = ".split(\"";

    while ((at = strstr(at, SPLIT)) != NULL) {
        size_t k = 0;

        at += sizeof SPLIT - 1;
        for (; *at && *at != '"' && k < 7; at++) sep[k++] = *at == '\\' && at[1] ? *++at : *at;
        sep[k] = 0;
        if (*at != '"') return NULL;
        at += strcspn(at, ")");
        if (at[0] == ')' && at[1] == '.' && at[2] >= '0' && at[2] <= '9') {
            char *end;

            *index = (int)strtol(at + 2, &end, 10);
            return end;
        }
    }
    return NULL;
}

static char *text_of(const InputFact *f, int n);

/* The text of element `k` of the list the facts split by `sep`, of its own facts; a filler where they ask nothing of it. */
static char *element_text(const InputFact *f, int n, const char *sep, int k)
{
    InputFact *own = reclaim_malloc((size_t)n * sizeof *own);
    char *text;
    int m = 0;

    CHECK(own, "input text: OOM composing a list");
    for (int i = 0; i < n; i++) {
        char s[8];
        int at = 0;
        const char *rest = next_element(f[i].of, s, &at);

        if (!rest || at != k || strcmp(s, sep)) continue;
        own[m] = f[i];
        own[m++].of = rest;
    }
    text = m ? text_of(own, m) : reclaim_strdup("1");
    CHECK(m || text, "input text: OOM composing a list");
    free(own);
    return text;
}

/* The text of the value every fact of `f` is of, or of an element of it: a list's elements are composed first and put in their
   places. A list split by another separator than the first is not composed, nor what is asked of the whole beside it. */
static char *text_of(const InputFact *f, int n)
{
    char sep[8] = "", *out = NULL;
    int last = -1;
    size_t len = 0, cap = 0, sn;

    for (int i = 0; i < n; i++) {
        char s[8];
        int at = 0;

        if (!next_element(f[i].of, s, &at)) continue;
        if (last < 0) memcpy(sep, s, sizeof sep);
        if (!strcmp(s, sep) && at > last) last = at;
    }
    if (last < 0) return text_of_one(f, n);
    if (last > INPUT_TEXT_UNITS_MAX) return NULL;
    sn = strlen(sep);
    for (int k = 0; k <= last; k++) {
        char *el = element_text(f, n, sep, k);
        const size_t en = el ? strlen(el) : 0, need = len + sn + en + 1;

        if (!el || need > INPUT_TEXT_UNITS_MAX) { free(el); free(out); return NULL; }
        if (need > cap) {
            out = reclaim_realloc(out, cap = need * 2);
            CHECK(out, "input text: OOM composing a list");
        }
        if (k) { memcpy(out + len, sep, sn); len += sn; }
        memcpy(out + len, el, en + 1);
        len += en;
        free(el);
    }
    return out;
}

char *input_text_for(const InputFact *f, int n, char lead)
{
    char *out;

    DCHECK(n > 0, "a source's text was asked for with no fact of it");
    out = text_of(f, n);
    if (out && lead && out[0] == lead) memmove(out, out + 1, strlen(out));   /* an element that began with the read's own */
    return out;
}

InputRead input_read_of(const char *src)
{
    static const char *const NUMBER[] = { "parseInt(", "parseFloat(", "Number(", "+" };
    static const char LENGTH[] = ".length";
    const size_t n = strlen(src);

    if (n >= sizeof LENGTH && !strcmp(src + n - (sizeof LENGTH - 1), LENGTH)) return INPUT_LENGTH;
    for (size_t i = 0; i < sizeof NUMBER / sizeof *NUMBER; i++)
        if (!strncmp(src, NUMBER[i], strlen(NUMBER[i]))) return INPUT_NUMBER;
    return INPUT_TEXT;
}
