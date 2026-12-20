/* CSS Animations Level 1 §4 "Declaring Animations". See css_animation_shorthand.h. */
#include <ctype.h>
#include <math.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include "check.h"
#include "core/css/css_animation_shorthand.h"
#include "core/css/css_defaulting.h"
#include "core/css/css_easing_function.h"
#include "core/css/css_length.h"
#include "core/css/css_shorthand.h"
#include "core/css/css_time_value.h"

enum { AN_DURATION, AN_TIMING, AN_DELAY, AN_COUNT, AN_DIRECTION, AN_FILL, AN_PLAY, AN_NAME };

const char *const CSS_ANIMATION_SHORTHAND_LONGHANDS[CSS_ANIMATION_SHORTHAND_N] = {
    "animation-duration", "animation-timing-function", "animation-delay", "animation-iteration-count",
    "animation-direction", "animation-fill-mode", "animation-play-state", "animation-name",
};

/* Each longhand's `Initial:` line (§4.1-§4.8). */
static const char *const AN_INITIAL[CSS_ANIMATION_SHORTHAND_N] = {
    "0s", "ease", "0s", "1", "normal", "none", "running", "none",
};

static const char *const KW_DIRECTION[] = { "normal", "reverse", "alternate", "alternate-reverse", NULL };
static const char *const KW_FILL[] = { "none", "forwards", "backwards", "both", NULL };
static const char *const KW_PLAY[] = { "running", "paused", NULL };
static int an_index(const char *longhand)
{
    int i;

    for (i = 0; i < CSS_ANIMATION_SHORTHAND_N; i++)
        if (strcmp(CSS_ANIMATION_SHORTHAND_LONGHANDS[i], longhand) == 0) return i;
    return -1;
}

static char *an_strndup(const char *s, size_t n)
{
    char *d = malloc(n + 1);

    CHECK(d != NULL, "CSS Animations: OOM copying a value");
    memcpy(d, s, n);
    d[n] = '\0';
    return d;
}

static bool span_is(const char *w, size_t n, const char *kw)
{
    return strlen(kw) == n && strncasecmp(w, kw, n) == 0;
}

static int span_keyword(const char *w, size_t n, const char *const *set)
{
    int i;

    for (i = 0; set[i]; i++)
        if (span_is(w, n, set[i])) return i;
    return -1;
}

/* css-values-4 §4.2 "Author-defined Identifiers: the <custom-ident> type", which CSS Animations §4.1 narrows
   further by excluding `none`: an identifier that is not a CSS-wide keyword and not `default`. */
static bool span_custom_ident(const char *w, size_t n)
{
    size_t i;
    unsigned char c0 = (unsigned char)w[0];

    if (n == 0 || isdigit(c0) || (c0 == '-' && n > 1 && isdigit((unsigned char)w[1])) || (c0 == '-' && n == 1))
        return false;
    for (i = 0; i < n; i++) {
        unsigned char c = (unsigned char)w[i];

        if (!(isalnum(c) || c == '-' || c == '_' || c >= 0x80)) return false;
    }
    if (span_is(w, n, "none") || span_is(w, n, "default")) return false;
    {
        char *s = an_strndup(w, n);
        bool wide = css_wide_keyword(s);

        free(s);
        return !wide;
    }
}

/* §4.1's `[ none | <keyframes-name> ]`, `<keyframes-name>` being `<custom-ident> | <string>`. */
static bool span_name(const char *w, size_t n)
{
    return span_is(w, n, "none") || span_custom_ident(w, n) || css_shorthand_string(w, n);
}

static bool span_number(const char *w, size_t n, double *v) { return css_shorthand_number(w, n, v); }

/* One component as an item of longhand `idx`, serialized: a keyword in lowercase, a `<keyframes-name>` and an
   iteration count as written, a `<time>` and an `<easing-function>` as their components serialize them. OWNED;
   NULL where the longhand's item grammar refuses the component. */
static char *an_item(int idx, const char *w, size_t n)
{
    double v;
    char *s;
    size_t i;

    switch (idx) {
    case AN_DURATION: return css_time_value_specified(w, n, true);   /* `<time [0s,∞]>` */
    case AN_TIMING:   return css_easing_function_specified(w, n);
    case AN_DELAY:    return css_time_value_specified(w, n, false);
    case AN_COUNT:
        if (span_is(w, n, "infinite")) return an_strndup("infinite", 8);
        return span_number(w, n, &v) && v >= 0 ? an_strndup(w, n) : NULL;
    case AN_DIRECTION:
    case AN_FILL:
    case AN_PLAY:
        if (span_keyword(w, n, idx == AN_DIRECTION ? KW_DIRECTION : idx == AN_FILL ? KW_FILL : KW_PLAY) < 0)
            return NULL;
        s = an_strndup(w, n);
        for (i = 0; i < n; i++) s[i] = (char)tolower((unsigned char)s[i]);
        return s;
    case AN_NAME:
        if (span_is(w, n, "none")) return an_strndup("none", 4);
        return span_name(w, n) ? an_strndup(w, n) : NULL;
    default:
        DFAIL("a CSS Animations item was asked of a longhand outside the eight");
        return NULL;
    }
}

/* The next top-level comma-separated group of `text`. */
static bool next_group(const char *text, size_t len, size_t *pos, const char **out, size_t *out_len)
{
    size_t i;
    int depth = 0;
    char quote = 0;

    if (*pos > len) return false;
    for (i = *pos; i < len; i++) {
        char c = text[i];

        if (quote) {
            if (c == '\\' && i + 1 < len) i++;
            else if (c == quote) quote = 0;
        } else if (c == '"' || c == '\'') {
            quote = c;
        } else if (c == '(') {
            depth++;
        } else if (c == ')') {
            if (depth > 0) depth--;
        } else if (c == ',' && depth == 0) {
            break;
        }
    }
    *out = text + *pos;
    *out_len = i - *pos;
    *pos = i + 1;
    return true;
}

/* §4.9's `<single-animation>`, one group: each component goes to the first term it can be that is not yet
   set, in the grammar's order — so the first `<time>` is the duration and the second the delay, and a keyword
   another property admits goes to that property while it is unset, before `animation-name` (§4.9's two
   "Order is important" paragraphs). False for a group outside the grammar. */
static bool single_animation(const char *g, size_t gl, char **slot)
{
    const char *w[CSS_ANIMATION_SHORTHAND_N + 1];
    size_t wl[CSS_ANIMATION_SHORTHAND_N + 1];
    char *copy = an_strndup(g, gl);
    int n = css_shorthand_components(copy, w, wl, CSS_ANIMATION_SHORTHAND_N), i, t;
    bool ok = n >= 1;

    for (i = 0; ok && i < n; i++) {
        static const int ORDER[] = { AN_DURATION, AN_DELAY, AN_TIMING, AN_COUNT, AN_DIRECTION, AN_FILL, AN_PLAY,
                                     AN_NAME };
        bool placed = false;

        for (t = 0; t < CSS_ANIMATION_SHORTHAND_N && !placed; t++) {
            int idx = ORDER[t];

            if (slot[idx] == NULL && (slot[idx] = an_item(idx, w[i], wl[i])) != NULL) placed = true;
        }
        ok = placed;
    }
    free(copy);
    return ok;
}

static void slots_free(char **slot)
{
    int i;

    for (i = 0; i < CSS_ANIMATION_SHORTHAND_N; i++) { free(slot[i]); slot[i] = NULL; }
}

/* A growable string. */
typedef struct { char *s; size_t n, cap; } AnBuf;

static void buf_add(AnBuf *b, const char *t)
{
    size_t k = strlen(t);

    if (b->n + k + 1 > b->cap) {
        b->cap = (b->n + k + 1) * 2;
        b->s = realloc(b->s, b->cap);
        CHECK(b->s != NULL, "CSS Animations: OOM serializing a value");
    }
    memcpy(b->s + b->n, t, k + 1);
    b->n += k;
}

char *css_animation_shorthand_component(const char *value, const char *longhand)
{
    int idx = an_index(longhand);
    size_t len, pos = 0;
    const char *g;
    size_t gl;
    AnBuf b = { NULL, 0, 0 };
    char *slot[CSS_ANIMATION_SHORTHAND_N] = { NULL };

    DCHECK(value != NULL, "an `animation` declaration was expanded with no value");
    if (idx < 0) return NULL;
    /* CSS Cascade's CSS-wide keyword sets every longhand to itself, ahead of §4.9's own grammar. */
    if (css_wide_keyword(value)) return an_strndup(value, strlen(value));
    len = strlen(value);
    buf_add(&b, "");
    while (next_group(value, len, &pos, &g, &gl)) {
        if (!single_animation(g, gl, slot)) {
            slots_free(slot);
            free(b.s);
            return NULL;
        }
        if (b.n) buf_add(&b, ", ");
        buf_add(&b, slot[idx] ? slot[idx] : AN_INITIAL[idx]);
        slots_free(slot);
    }
    return b.s;
}

/* Split a longhand's list into its items, into `*items` (the array and each item OWNED). Answers the count. */
static int list_items(const char *v, char ***items)
{
    size_t len = strlen(v), pos = 0, gl;
    const char *g;
    int k = 0, cap = 0;

    *items = NULL;
    while (next_group(v, len, &pos, &g, &gl)) {
        while (gl && isspace((unsigned char)*g)) { g++; gl--; }
        while (gl && isspace((unsigned char)g[gl - 1])) gl--;
        if (k == cap) {
            char **grown;

            cap = cap ? 2 * cap : 8;
            grown = realloc(*items, (size_t)cap * sizeof *grown);
            CHECK(grown != NULL, "animation: OOM splitting a longhand's list");
            *items = grown;
        }
        (*items)[k++] = an_strndup(g, gl);
    }
    return k;
}

char *css_animation_shorthand_value(const char *const *values)
{
    char **items[CSS_ANIMATION_SHORTHAND_N];
    int count[CSS_ANIMATION_SHORTHAND_N], i, j, wide = 0;
    AnBuf b = { NULL, 0, 0 };
    bool ok = true;

    for (i = 0; i < CSS_ANIMATION_SHORTHAND_N; i++) {
        DCHECK(values[i] != NULL, "the `animation` shorthand was serialized with a longhand missing");
        wide += css_wide_keyword(values[i]);
    }
    if (wide) {
        for (i = 1; i < CSS_ANIMATION_SHORTHAND_N; i++)
            if (strcasecmp(values[i], values[0]) != 0) return NULL;
        return wide == CSS_ANIMATION_SHORTHAND_N ? an_strndup(values[0], strlen(values[0])) : NULL;
    }
    for (i = 0; i < CSS_ANIMATION_SHORTHAND_N; i++) {
        count[i] = list_items(values[i], &items[i]);
        if (count[i] != count[0]) ok = false;
    }
    /* §4.9 serializes every term: a default may be output in any case, and writing all eight is what keeps an
       `animation-name` that spells another property's keyword distinguishable. */
    buf_add(&b, "");
    for (j = 0; ok && j < count[0]; j++) {
        if (j) buf_add(&b, ", ");
        for (i = 0; i < CSS_ANIMATION_SHORTHAND_N; i++) {
            if (i) buf_add(&b, " ");
            buf_add(&b, items[i][j]);
        }
    }
    for (i = 0; i < CSS_ANIMATION_SHORTHAND_N; i++) {
        for (j = 0; j < count[i]; j++) free(items[i][j]);
        free(items[i]);
    }
    if (!ok) { free(b.s); return NULL; }
    return b.s;
}

bool css_animation_shorthand_validates_longhand(const char *longhand)
{
    return an_index(longhand) >= 0;
}

char *css_animation_shorthand_longhand_value(const char *longhand, const char *value)
{
    int idx = an_index(longhand);
    size_t len, pos = 0, gl;
    const char *g;
    AnBuf b = { NULL, 0, 0 };

    DCHECK(idx >= 0, "a CSS Animations longhand value was asked for a name that is not one of the eight");
    if (css_wide_keyword(value)) return an_strndup(value, strlen(value));
    len = strlen(value);
    buf_add(&b, "");
    while (next_group(value, len, &pos, &g, &gl)) {
        const char *w[2];
        size_t wl[2];
        char *copy = an_strndup(g, gl), *t;
        int n = css_shorthand_components(copy, w, wl, 1);

        t = n == 1 ? an_item(idx, w[0], wl[0]) : NULL;
        if (t == NULL) { free(copy); free(b.s); return NULL; }
        if (b.n) buf_add(&b, ", ");
        buf_add(&b, t);
        free(t);
        free(copy);
    }
    return b.s;
}

const char *css_animation_shorthand_initial(const char *longhand)
{
    int idx = an_index(longhand);

    return idx < 0 ? NULL : AN_INITIAL[idx];
}

char *css_animation_shorthand_computed(const CssMathResolver *res, const char *longhand, char *specified)
{
    int idx = an_index(longhand);
    char **items;
    int n, i;
    AnBuf b = { NULL, 0, 0 };

    DCHECK(idx >= 0, "a CSS Animations computed value was asked for a name that is not one of the eight");
    DCHECK(specified != NULL, "a CSS Animations longhand reached its computed value with no specified value");
    if (idx != AN_DURATION && idx != AN_DELAY && idx != AN_TIMING) return specified;
    n = list_items(specified, &items);
    DCHECK(n > 0, "a specified animation list held no item — §4's grammar admits no empty list");
    buf_add(&b, "");
    for (i = 0; i < n; i++) {
        /* The durations and delays "list, each item a duration", in seconds; the easing functions computed. */
        char *t = idx == AN_TIMING ? css_easing_function_computed(res, items[i])
                : css_length_serialize_number(css_time_value_computed_s(res, items[i], idx == AN_DURATION), "s");

        if (i) buf_add(&b, ", ");
        buf_add(&b, t);
        free(t);
        free(items[i]);
    }
    free(items);
    free(specified);
    return b.s;
}
