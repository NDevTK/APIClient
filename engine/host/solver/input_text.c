/* solver/input_text.c — a text for the tests a path passed of one value (see input_text.h). */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "solver/input_text.h"
#include "solver/reclaim.h"

/* The longest text worth composing: Chrome opens no longer address (url::kMaxURLChars). */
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
    const size_t n = strlen(text);
    const double number = f->read == INPUT_LENGTH ? (double)n : digits_of(text);

    if (f->equals && (f->read == INPUT_LENGTH ? digits_of(f->equals) != number : strcmp(f->equals, text) != 0)) return false;
    for (int i = 0; i < f->n_not_equal; i++)
        if (f->read == INPUT_LENGTH ? digits_of(f->not_equal[i]) == number : !strcmp(f->not_equal[i], text)) return false;
    if ((f->has_lo || f->has_hi) && !in_range(f, number)) return false;
    if (f->truth < 0 || f->equals) return true;   /* a text it equals has the truth of that text */
    return (f->read == INPUT_TEXT ? n > 0 : number > 0) == (f->truth == 1);
}

bool input_facts_hold(const InputFact *f, int n, const char *text)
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

/* `text` behind `lead` where every fact holds of it, else NULL. */
static char *tried(const InputFact *f, int n, char lead, const char *text)
{
    const size_t len = strlen(text), at = lead && len && text[0] != lead;
    char *out = reclaim_malloc(len + 2);

    CHECK(out, "input text: OOM spelling a text");
    out[0] = lead;
    memcpy(out + at, text, len + 1);
    if (input_facts_hold(f, n, out)) return out;
    free(out);
    return NULL;
}

/* The digits `1`, as many as the longest length a fact asks for. */
static char *tried_long(const InputFact *f, int n, char lead)
{
    double len = 0;
    char *s, *out;

    for (int i = 0; i < n; i++)
        if (f[i].read == INPUT_LENGTH) {
            const double v = f[i].equals ? digits_of(f[i].equals) : range_member(&f[i]);

            len = fmax(len, (isnan(v) || v < 0 ? 0 : v) - (lead != 0));
        }
    if (len < 1 || len > INPUT_TEXT_UNITS_MAX) return NULL;
    s = reclaim_malloc((size_t)len + 1);
    CHECK(s, "input text: OOM spelling a text");
    memset(s, '1', (size_t)len);
    s[(size_t)len] = 0;
    out = tried(f, n, lead, s);
    free(s);
    return out;
}

char *input_text_of(const InputFact *f, int n, char lead)
{
    char *out, num[32];

    DCHECK(n > 0, "a text was asked for with no fact of it");
    if ((out = tried(f, n, lead, "")) || (out = tried(f, n, lead, "1"))) return out;
    for (int i = 0; i < n; i++)
        if (f[i].equals && f[i].read != INPUT_LENGTH && (out = tried(f, n, lead, f[i].equals))) return out;
    for (int i = 0; i < n; i++) {
        const double v = f[i].read == INPUT_LENGTH || !(f[i].has_lo || f[i].has_hi) ? -1 : range_member(&f[i]);

        if (v < 0) continue;
        snprintf(num, sizeof num, "%.0f", v);
        if ((out = tried(f, n, lead, num))) return out;
    }
    return tried_long(f, n, lead);
}
