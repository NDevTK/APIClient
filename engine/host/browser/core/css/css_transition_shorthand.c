/* CSS Transitions §2 "Transitions". See css_transition_shorthand.h. */
#include <ctype.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include "check.h"
#include "core/css/css_defaulting.h"
#include "core/css/css_easing_function.h"
#include "core/css/css_length.h"
#include "core/css/css_shorthand.h"
#include "core/css/css_style_declaration.h"
#include "core/css/css_time_value.h"
#include "core/css/css_transition_shorthand.h"

enum { TR_PROPERTY, TR_DURATION, TR_TIMING, TR_DELAY, TR_BEHAVIOR };

const char *const CSS_TRANSITION_SHORTHAND_LONGHANDS[CSS_TRANSITION_SHORTHAND_N] = {
    "transition-property", "transition-duration", "transition-timing-function", "transition-delay",
    "transition-behavior",
};

/* Each longhand's `Initial:` line (Level 1 §2.1-§2.4, Level 2 §2.5). */
static const char *const TR_INITIAL[CSS_TRANSITION_SHORTHAND_N] = { "all", "0s", "ease", "0s", "normal" };

static int tr_index(const char *longhand)
{
    int i;

    for (i = 0; i < CSS_TRANSITION_SHORTHAND_N; i++)
        if (strcmp(CSS_TRANSITION_SHORTHAND_LONGHANDS[i], longhand) == 0) return i;
    return -1;
}

static char *tr_strndup(const char *s, size_t n)
{
    char *d = malloc(n + 1);

    CHECK(d != NULL, "CSS Transitions: OOM copying a value");
    memcpy(d, s, n);
    d[n] = '\0';
    return d;
}

typedef struct { char *s; size_t n, cap; } TrBuf;

static void tr_add(TrBuf *b, const char *t)
{
    size_t k = strlen(t);

    if (b->n + k + 1 > b->cap) {
        b->cap = (b->n + k + 1) * 2;
        b->s = realloc(b->s, b->cap);
        CHECK(b->s != NULL, "CSS Transitions: OOM serializing a value");
    }
    memcpy(b->s + b->n, t, k + 1);
    b->n += k;
}

/* A comma-separated list's items, trimmed: the count, the items in `*items` (array and items OWNED). An empty
   item is kept as an empty string, which no item grammar admits. */
static int tr_items(const char *v, char ***items)
{
    size_t len = strlen(v), i, start = 0;
    int k = 0, depth = 0;

    *items = NULL;
    for (i = 0; i <= len; i++) {
        if (i < len && v[i] == '(') depth++;
        else if (i < len && v[i] == ')') depth--;
        if (i < len && (v[i] != ',' || depth != 0)) continue;
        {
            size_t s = start, e = i;

            while (s < e && isspace((unsigned char)v[s])) s++;
            while (e > s && isspace((unsigned char)v[e - 1])) e--;
            *items = realloc(*items, (size_t)(k + 1) * sizeof **items);
            CHECK(*items != NULL, "CSS Transitions: OOM splitting a list");
            (*items)[k++] = tr_strndup(v + s, e - s);
            start = i + 1;
        }
    }
    return k;
}

static void tr_items_free(char **items, int n)
{
    int i;

    for (i = 0; i < n; i++) free(items[i]);
    free(items);
}

/* CSS Syntax 3 §4.3.10's "would start an identifier" and the ident code points after it, over an unescaped
   identifier. */
static bool tr_ident(const char *w, size_t n)
{
    size_t i;
    unsigned char c0 = (unsigned char)w[0], c1 = n > 1 ? (unsigned char)w[1] : 0;

    if (n == 0) return false;
    if (c0 == '-' ? !(c1 == '-' || isalpha(c1) || c1 == '_' || c1 >= 0x80) : !(isalpha(c0) || c0 == '_' || c0 >= 0x80))
        return false;
    for (i = 0; i < n; i++) {
        unsigned char c = (unsigned char)w[i];

        if (!(isalnum(c) || c == '-' || c == '_' || c >= 0x80)) return false;
    }
    return true;
}

/* Level 1 §2.1's `none | <single-transition-property>#` item, `<single-transition-property> = all |
   <custom-ident>`: `none`, `all`, a supported property's name (lowercased), or a `<custom-ident>` as written.
   OWNED; NULL when the span is none of them. */
static char *tr_property_item(const char *w, size_t n)
{
    char *s, *lower;
    size_t i;

    if (!tr_ident(w, n)) return NULL;
    s = tr_strndup(w, n);
    lower = tr_strndup(w, n);
    for (i = 0; i < n; i++) lower[i] = (char)tolower((unsigned char)lower[i]);
    if (strcmp(lower, "none") == 0 || strcmp(lower, "all") == 0 ||
        (strncmp(lower, "--", 2) != 0 && cssom_supported_css_property_named(lower) != NULL)) {
        free(s);
        return lower;
    }
    free(lower);
    /* "The CSS-wide keywords are not valid <custom-ident>s. The default keyword is reserved". */
    if (css_custom_ident_excluded(s)) { free(s); return NULL; }
    return s;
}

static bool tr_is(const char *w, size_t n, const char *kw)
{
    return strlen(kw) == n && strncasecmp(w, kw, n) == 0;
}

/* One component as an item of longhand `idx`, serialized; NULL where that longhand's item grammar refuses it. */
static char *tr_item(int idx, const char *w, size_t n)
{
    switch (idx) {
    case TR_PROPERTY: return tr_property_item(w, n);
    case TR_DURATION: return css_time_value_specified(w, n, true);   /* `<time [0s,∞]>` */
    case TR_TIMING:   return css_easing_function_specified(w, n);
    case TR_DELAY:    return css_time_value_specified(w, n, false);
    case TR_BEHAVIOR:
        /* Level 2 §2.5's `<transition-behavior-value> = normal | allow-discrete`. */
        if (tr_is(w, n, "normal")) return tr_strndup("normal", 6);
        if (tr_is(w, n, "allow-discrete")) return tr_strndup("allow-discrete", 14);
        return NULL;
    default:
        DFAIL("a CSS Transitions item was asked of a longhand outside the five");
        return NULL;
    }
}

/* §2.6's `<single-transition>`, one item: each component goes to the first of behavior, duration, timing
   function, delay and property that admits it and is unset (Chrome 155's order). False outside the grammar. */
static bool tr_single(const char *g, char **slot)
{
    static const int ORDER[] = { TR_BEHAVIOR, TR_DURATION, TR_TIMING, TR_DELAY, TR_PROPERTY };
    const char *w[CSS_TRANSITION_SHORTHAND_N + 1];
    size_t wl[CSS_TRANSITION_SHORTHAND_N + 1];
    char *copy = tr_strndup(g, strlen(g));
    int n = css_shorthand_components(copy, w, wl, CSS_TRANSITION_SHORTHAND_N), i, t;
    bool ok = n >= 1;

    for (i = 0; ok && i < n; i++) {
        bool placed = false;

        for (t = 0; t < CSS_TRANSITION_SHORTHAND_N && !placed; t++) {
            int idx = ORDER[t];

            if (slot[idx] == NULL && (slot[idx] = tr_item(idx, w[i], wl[i])) != NULL) placed = true;
        }
        ok = placed;
    }
    free(copy);
    return ok;
}

/* `none` is admitted only as the whole property list (Level 1 §2.1, and Chrome's IsValidPropertyList). */
static bool tr_none_alone(char *const *items, int n)
{
    int i;

    for (i = 0; n > 1 && i < n; i++)
        if (strcmp(items[i], "none") == 0) return false;
    return true;
}

char *css_transition_shorthand_component(const char *value, const char *longhand)
{
    int idx = tr_index(longhand), n, i, j;
    char **groups, *slots[CSS_TRANSITION_SHORTHAND_N], **props;
    TrBuf b = { NULL, 0, 0 };
    bool ok = true;

    DCHECK(value != NULL, "a `transition` declaration was expanded with no value");
    if (idx < 0) return NULL;
    /* CSS Cascade's CSS-wide keyword sets every longhand to itself, ahead of §2.6's own grammar. */
    if (css_wide_keyword(value)) return tr_strndup(value, strlen(value));
    n = tr_items(value, &groups);
    props = calloc((size_t)n, sizeof *props);
    CHECK(props != NULL, "CSS Transitions: OOM expanding a shorthand");
    tr_add(&b, "");
    for (i = 0; ok && i < n; i++) {
        memset(slots, 0, sizeof slots);
        ok = tr_single(groups[i], slots);
        if (ok) {
            if (b.n) tr_add(&b, ", ");
            tr_add(&b, slots[idx] ? slots[idx] : TR_INITIAL[idx]);
            props[i] = slots[TR_PROPERTY] ? slots[TR_PROPERTY] : tr_strndup("all", 3);
            slots[TR_PROPERTY] = NULL;
        }
        for (j = 0; j < CSS_TRANSITION_SHORTHAND_N; j++) free(slots[j]);
    }
    if (ok) ok = tr_none_alone(props, n);
    tr_items_free(props, n);
    tr_items_free(groups, n);
    if (!ok) { free(b.s); return NULL; }
    return b.s;
}

bool css_transition_shorthand_validates_longhand(const char *longhand)
{
    return tr_index(longhand) >= 0;
}

char *css_transition_shorthand_longhand_value(const char *longhand, const char *value)
{
    int idx = tr_index(longhand), n, i;
    char **items;
    TrBuf b = { NULL, 0, 0 };
    bool ok = true;

    DCHECK(idx >= 0, "a CSS Transitions longhand value was asked for a name that is not one of the five");
    if (css_wide_keyword(value)) return tr_strndup(value, strlen(value));
    n = tr_items(value, &items);
    tr_add(&b, "");
    for (i = 0; ok && i < n; i++) {
        const char *w[2];
        size_t wl[2];
        char *t = NULL;

        if (css_shorthand_components(items[i], w, wl, 1) == 1) t = tr_item(idx, w[0], wl[0]);
        ok = t != NULL;
        if (ok) {
            if (b.n) tr_add(&b, ", ");
            tr_add(&b, t);
            free(items[i]);
            items[i] = t;
        }
    }
    if (ok && idx == TR_PROPERTY) ok = tr_none_alone(items, n);
    tr_items_free(items, n);
    if (!ok) { free(b.s); return NULL; }
    return b.s;
}

const char *css_transition_shorthand_initial(const char *longhand)
{
    int idx = tr_index(longhand);

    return idx < 0 ? NULL : TR_INITIAL[idx];
}

/* CSS-wide keywords across the five: the keyword when all five hold it, NULL (no representation) when only some
   do, and "" when none does. OWNED. */
static char *tr_wide(const char *const *values)
{
    int i, wide = 0;

    for (i = 0; i < CSS_TRANSITION_SHORTHAND_N; i++) {
        DCHECK(values[i] != NULL, "the `transition` shorthand was serialized with a longhand missing");
        wide += css_wide_keyword(values[i]);
    }
    if (wide == 0) return tr_strndup("", 0);
    for (i = 1; i < CSS_TRANSITION_SHORTHAND_N; i++)
        if (strcasecmp(values[i], values[0]) != 0) return NULL;
    return tr_strndup(values[0], strlen(values[0]));
}

/* Is item `v` of longhand `idx` one the specified shorthand omits (Chrome 155's layered serialization)? */
static bool tr_specified_default(int idx, const char *v)
{
    switch (idx) {
    case TR_PROPERTY: return strcmp(v, "all") == 0;
    case TR_DURATION:
    case TR_DELAY:    return css_time_value_literal_zero(v);
    case TR_TIMING:   return strcmp(v, "ease") == 0;
    default:          return strcmp(v, "normal") == 0;
    }
}

/* Would the duration's `<time [0s,∞]>` admit a specified delay item (a non-negative literal or a math function)? */
static bool tr_admits_duration(const char *delay)
{
    char *t = css_time_value_specified(delay, strlen(delay), true);
    bool admits = t != NULL;

    free(t);
    return admits;
}

char *css_transition_shorthand_value(const char *const *values)
{
    char **items[CSS_TRANSITION_SHORTHAND_N], *wide = tr_wide(values);
    int count[CSS_TRANSITION_SHORTHAND_N], layers = 0, i, j;
    TrBuf b = { NULL, 0, 0 };

    if (wide == NULL || *wide) return wide;
    free(wide);
    for (i = 0; i < CSS_TRANSITION_SHORTHAND_N; i++) {
        count[i] = tr_items(values[i], &items[i]);
        if (count[i] > layers) layers = count[i];
    }
    tr_add(&b, "");
    for (j = 0; j < layers; j++) {
        size_t at;

        /* A delay the duration's grammar would also admit is read as the duration when the text is parsed again,
           so a zero duration is written before it. */
        bool keep_duration = j < count[TR_DELAY] && !tr_specified_default(TR_DELAY, items[TR_DELAY][j]) &&
                             tr_admits_duration(items[TR_DELAY][j]);

        if (j) tr_add(&b, ", ");
        at = b.n;
        for (i = 0; i < CSS_TRANSITION_SHORTHAND_N; i++) {
            /* A list shorter than the longest contributes nothing to the items past its end. Chrome 155 omits the
               zero duration before such a delay too (`transition: 0s 1s` reads back `transition: 1s`, a 1s
               duration when parsed); this engine's declaration blocks are text a read parses again. */
            if (j >= count[i] || (tr_specified_default(i, items[i][j]) && !(i == TR_DURATION && keep_duration)))
                continue;
            if (b.n > at) tr_add(&b, " ");
            tr_add(&b, items[i][j]);
        }
        if (b.n == at) tr_add(&b, "all");
    }
    for (i = 0; i < CSS_TRANSITION_SHORTHAND_N; i++) tr_items_free(items[i], count[i]);
    return b.s;
}

char *css_transition_shorthand_resolved(const char *const *values)
{
    char **items[CSS_TRANSITION_SHORTHAND_N];
    int count[CSS_TRANSITION_SHORTHAND_N], i, j;
    TrBuf b = { NULL, 0, 0 };

    for (i = 0; i < CSS_TRANSITION_SHORTHAND_N; i++) {
        count[i] = tr_items(values[i], &items[i]);
        DCHECK(count[i] > 0 && !css_wide_keyword(values[i]),
               "a computed transition longhand is an empty list or a CSS-wide keyword — defaulting resolved it");
    }
    tr_add(&b, "");
    for (j = 0; j < count[TR_PROPERTY]; j++) {
        const char *prop = items[TR_PROPERTY][j], *dur = items[TR_DURATION][j % count[TR_DURATION]];
        const char *tf = items[TR_TIMING][j % count[TR_TIMING]], *delay = items[TR_DELAY][j % count[TR_DELAY]];
        const char *beh = items[TR_BEHAVIOR][j % count[TR_BEHAVIOR]];
        bool shows_delay = strcmp(delay, "0s") != 0, any = false;
        const char *parts[5];
        int k;

        parts[0] = strcmp(prop, "all") != 0 ? prop : NULL;
        parts[1] = shows_delay || strcmp(dur, "0s") != 0 ? dur : NULL;
        parts[2] = strcmp(tf, "ease") != 0 ? tf : NULL;
        parts[3] = shows_delay ? delay : NULL;
        parts[4] = strcmp(beh, "normal") != 0 ? beh : NULL;
        if (j) tr_add(&b, ", ");
        for (k = 0; k < 5; k++) {
            if (parts[k] == NULL) continue;
            if (any) tr_add(&b, " ");
            tr_add(&b, parts[k]);
            any = true;
        }
        if (!any) tr_add(&b, "all");
    }
    for (i = 0; i < CSS_TRANSITION_SHORTHAND_N; i++) tr_items_free(items[i], count[i]);
    return b.s;
}

char *css_transition_shorthand_computed(const CssMathResolver *res, const char *longhand, char *specified)
{
    int idx = tr_index(longhand), n, i;
    char **items;
    TrBuf b = { NULL, 0, 0 };

    DCHECK(idx >= 0, "a CSS Transitions computed value was asked for a name that is not one of the five");
    DCHECK(specified != NULL, "a CSS Transitions longhand reached its computed value with no specified value");
    if (idx == TR_PROPERTY || idx == TR_BEHAVIOR) return specified;
    n = tr_items(specified, &items);
    DCHECK(n > 0, "a specified transition list held no item — §2's grammar admits no empty list");
    tr_add(&b, "");
    for (i = 0; i < n; i++) {
        char *t;

        if (idx == TR_TIMING) {
            t = css_easing_function_computed(res, items[i]);
        } else {
            /* "list, each item a duration": the time in seconds, a duration's math function clamped to zero. */
            t = css_length_serialize_number(css_time_value_computed_s(res, items[i], idx == TR_DURATION), "s");
        }
        if (i) tr_add(&b, ", ");
        tr_add(&b, t);
        free(t);
    }
    tr_items_free(items, n);
    free(specified);
    return b.s;
}
