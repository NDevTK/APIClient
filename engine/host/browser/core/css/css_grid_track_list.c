/* css-grid-1 §7.2's `<track-list>`. See css_grid_track_list.h. */
#include <ctype.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include "check.h"
#include "core/css/css_component_value.h"
#include "core/css/css_grid_track_list.h"
#include "core/json_buf.h"
#include <lexbor/core/base.h>   /* lexbor_realloc: the allocator the engine gives its refusal edge */

/* A `<flex>`: a CSS number, then the unit `fr` (ASCII case-insensitive). False when `t` is not one. The
   number's grammar is css-syntax-3 §4.3.13 "Consume a number": digits, an optional fraction and an optional
   exponent, with an optional sign; `strtod`'s other spellings (hexadecimal, `inf`, `nan`) are refused. */
static bool gtl_flex(const char *t, size_t n, double *out)
{
    char buf[64], *end;
    size_t i = 0;

    if (n < 3 || n >= sizeof buf || strncasecmp(t + n - 2, "fr", 2) != 0) return false;
    memcpy(buf, t, n - 2);
    buf[n - 2] = '\0';
    if (buf[i] == '+' || buf[i] == '-') i++;
    if (!(isdigit((unsigned char)buf[i]) || (buf[i] == '.' && isdigit((unsigned char)buf[i + 1])))) return false;
    for (; buf[i] != '\0'; i++)
        if (!isdigit((unsigned char)buf[i]) && buf[i] != '.' && buf[i] != 'e' && buf[i] != 'E' &&
            buf[i] != '+' && buf[i] != '-')
            return false;
    *out = strtod(buf, &end);
    return *end == '\0';
}

static bool gtl_push(CssGridTrackList *l, size_t *cap, CssGridTrackSize t)
{
    if (l->n == *cap) {
        size_t c = *cap ? *cap * 2 : 4;
        CssGridTrackSize *grown = lexbor_realloc(l->tracks, c * sizeof *grown);

        CHECK(grown != NULL, "css-grid-1 §7.2: out of memory holding a track list");
        l->tracks = grown;
        *cap = c;
    }
    l->tracks[l->n++] = t;
    return true;
}

/* `name` (owned) on line `line` of `l`. */
static void gtl_name_push(CssGridTrackList *l, size_t *cap, size_t line, char *name)
{
    if (l->nnames == *cap) {
        size_t c = *cap ? *cap * 2 : 4;
        CssGridLineName *grown = lexbor_realloc(l->names, c * sizeof *grown);

        CHECK(grown != NULL, "css-grid-1 §7.2.2: out of memory holding a track list's line names");
        l->names = grown;
        *cap = c;
    }
    l->names[l->nnames].line = line;
    l->names[l->nnames++].name = name;
}

/* A `<line-names>`, `'[' <custom-ident>* ']'`, over the `n` bytes at `s`, each name put on line `out->n`.
   §7.2.2's `<custom-ident>` "excludes the keywords span and auto", and CSS Values 4 §4.2 "Unprefixed
   Author-defined Identifiers: the <custom-ident> type" excludes the CSS-wide keywords and `default`. False for
   text outside the grammar. */
static bool gtl_line_names(const char *text, const char *s, size_t n, CssGridTrackList *out, size_t *ncap)
{
    static const char *const EXCLUDED[] = { "span", "auto", "initial", "inherit", "unset", "revert",
                                            "revert-layer", "default" };
    const char *end = s + n - 1;

    if (n < 2 || s[0] != '[' || *end != ']') return false;
    for (s++; s < end;) {
        const char *e;
        size_t k, i;
        char *name;

        while (s < end && isspace((unsigned char)*s)) s++;
        for (e = s; e < end && !isspace((unsigned char)*e); e++)
            if (*e == '\\')
                DFAILF("css-grid-1 §7.2.2's line name in `%s` carries a CSS Syntax 3 escape. BUILD the "
                       "ident's unescaping (css-syntax-3 §4.3.12 \"Consume an ident sequence\")", text);
        k = (size_t)(e - s);
        if (k == 0) break;
        if (isdigit((unsigned char)s[0]) || (s[0] == '-' && k > 1 && isdigit((unsigned char)s[1])) ||
            (s[0] == '-' && k == 1))
            return false;
        for (i = 0; i < k; i++)
            if (!isalnum((unsigned char)s[i]) && s[i] != '-' && s[i] != '_' && (unsigned char)s[i] < 0x80)
                return false;
        for (i = 0; i < sizeof EXCLUDED / sizeof EXCLUDED[0]; i++)
            if (strlen(EXCLUDED[i]) == k && strncasecmp(s, EXCLUDED[i], k) == 0) return false;
        name = lexbor_malloc(k + 1);
        CHECK(name != NULL, "css-grid-1 §7.2.2: out of memory copying a line name");
        memcpy(name, s, k);
        name[k] = '\0';
        gtl_name_push(out, ncap, out->n, name);
        s = e;
    }
    return true;
}

void css_grid_track_list_free(CssGridTrackList *list)
{
    size_t i;

    DCHECK(list != NULL, "a track list was released with no list");
    for (i = 0; i < list->nnames; i++) free(list->names[i].name);
    free(list->names);
    list->names = NULL;
    list->nnames = 0;
    free(list->tracks);
    list->tracks = NULL;
    list->n = list->auto_at = list->auto_n = 0;
    list->auto_fit = list->subgrid = false;
}

/* A `<track-breadth>` (`inflexible` false) or an `<inflexible-breadth>` over the `n` bytes at `t`. False for
   text outside it. */
static bool gtl_breadth(JSContext *realm, const CssFontMetrics *font, const char *t, size_t n, bool inflexible,
                        CssGridBreadth *out)
{
    char *copy;
    bool ok;

    out->length.kind = CSS_LENGTH_KEYWORD;
    out->length.px = css_px(0.0);
    out->length.pct = 0.0;
    out->length.keyword = CSS_KEYWORD_AUTO;
    out->flex = 0.0;
    if (n == 4 && strncasecmp(t, "auto", 4) == 0) { out->kind = CSS_GRID_BREADTH_AUTO; return true; }
    if (n == 11 && strncasecmp(t, "min-content", 11) == 0) { out->kind = CSS_GRID_BREADTH_MIN_CONTENT; return true; }
    if (n == 11 && strncasecmp(t, "max-content", 11) == 0) { out->kind = CSS_GRID_BREADTH_MAX_CONTENT; return true; }
    if (gtl_flex(t, n, &out->flex)) {
        /* §7.2.1: "<flex [0,∞]> A non-negative dimension with the unit fr", and "As a maximum, a <flex> value
           sets the track's flex factor; it is invalid as a minimum." */
        out->kind = CSS_GRID_BREADTH_FLEX;
        return !inflexible && out->flex >= 0.0;
    }
    copy = lexbor_malloc(n + 1);
    CHECK(copy != NULL, "css-grid-1 §7.2: out of memory copying one track breadth");
    memcpy(copy, t, n);
    copy[n] = '\0';
    out->kind = CSS_GRID_BREADTH_LENGTH;
    /* `<length-percentage [0,∞]>`: no keyword, and a negative literal is outside the range. */
    ok = css_length_parse(realm, font, copy, CSS_KEYWORDS_NONE, &out->length) &&
         !(out->length.kind == CSS_LENGTH_ABSOLUTE && out->length.px.px < 0.0) &&
         !(out->length.kind == CSS_LENGTH_PERCENTAGE && out->length.pct < 0.0);
    free(copy);
    return ok;
}

/* The `n` bytes at `t` with ASCII white space trimmed from both ends, as a start and a length. */
static const char *gtl_trim(const char *t, size_t *n)
{
    while (*n > 0 && isspace((unsigned char)t[0])) { t++; (*n)--; }
    while (*n > 0 && isspace((unsigned char)t[*n - 1])) (*n)--;
    return t;
}

/* A `<track-size>` over the `n` bytes at `s`: `<track-breadth> | minmax( <inflexible-breadth> , <track-breadth> )
   | fit-content( <length-percentage [0,∞]> )`. False for text outside it. */
static bool gtl_track_size(JSContext *realm, const CssFontMetrics *font, const char *s, size_t n,
                           CssGridTrackSize *out)
{
    if (n > 8 && strncasecmp(s, "minmax(", 7) == 0 && s[n - 1] == ')') {
        const char *a = s + 7, *comma = NULL, *b;
        size_t an, bn, i;
        int depth = 0;

        for (i = 7; i < n - 1; i++) {
            if (s[i] == '(') depth++;
            else if (s[i] == ')') depth--;
            else if (s[i] == ',' && depth == 0) { comma = s + i; break; }
        }
        if (comma == NULL) return false;
        an = (size_t)(comma - a);
        a = gtl_trim(a, &an);
        b = comma + 1;
        bn = (size_t)(s + n - 1 - b);
        b = gtl_trim(b, &bn);
        return an > 0 && bn > 0 && gtl_breadth(realm, font, a, an, true, &out->min) &&
               gtl_breadth(realm, font, b, bn, false, &out->max);
    }
    if (n > 13 && strncasecmp(s, "fit-content(", 12) == 0 && s[n - 1] == ')') {
        const char *a = s + 12;
        size_t an = n - 13;

        a = gtl_trim(a, &an);
        if (an == 0 || !gtl_breadth(realm, font, a, an, true, &out->max) || out->max.kind != CSS_GRID_BREADTH_LENGTH)
            return false;
        out->max.kind = CSS_GRID_BREADTH_FIT_CONTENT;
        (void)gtl_breadth(realm, font, "auto", 4, true, &out->min);
        return true;
    }
    if (!gtl_breadth(realm, font, s, n, false, &out->max)) return false;
    if (out->max.kind == CSS_GRID_BREADTH_FLEX) return gtl_breadth(realm, font, "auto", 4, true, &out->min);
    out->min = out->max;
    return true;
}

/* §7.2's `<fixed-size>`: "<fixed-breadth> | minmax( <fixed-breadth> , <track-breadth> ) | minmax(
   <inflexible-breadth> , <fixed-breadth> )", so a track with a `<length-percentage>` on either side. */
static bool gtl_fixed_size(const CssGridTrackSize *t)
{
    return t->min.kind == CSS_GRID_BREADTH_LENGTH || t->max.kind == CSS_GRID_BREADTH_LENGTH;
}

/* The `<track-size>`s of the space-separated `n` bytes at `s`, appended to `out`. False for text outside the
   grammar. Line names land on the line before the next track; inside an `<auto-repeat>` they are refused by
   name. */
static bool gtl_track_sizes(JSContext *realm, const CssFontMetrics *font, const char *text, const char *s, size_t n,
                            CssGridTrackList *out, size_t *cap, size_t *ncap, bool autorep)
{
    const char *end = s + n;

    while (s < end && isspace((unsigned char)*s)) s++;
    while (s < end) {
        const char *e = css_component_value_end(s, end);
        CssGridTrackSize t;

        if (s[0] == '[') {
            if (autorep)
                DFAILF("css-grid-1 §7.2.2's line names inside an `<auto-repeat>` in the track list `%s`, which "
                       "§7.2.3.2 repeats with its tracks. BUILD them repeated by "
                       "core/layout/grid_explicit_tracks.h's count", text);
            if (!gtl_line_names(text, s, (size_t)(e - s), out, ncap)) return false;
        } else {
            if (!gtl_track_size(realm, font, s, (size_t)(e - s), &t)) return false;
            gtl_push(out, cap, t);
        }
        s = e;
        while (s < end && isspace((unsigned char)*s)) s++;
    }
    return true;
}

/* A `repeat()` over the `n` bytes at `s`, appended to `out`: §7.2.3.1's `repeat( [ <integer [1,∞]> | auto-fill |
   auto-fit ] , [ <line-names>? <track-size> ]+ <line-names>? )`. An integer count is expanded; an automatic one is
   recorded once, and "can only appear once in the track list". False for text outside the grammar. */
static bool gtl_repeat(JSContext *realm, const CssFontMetrics *font, const char *text, const char *s, size_t n,
                       CssGridTrackList *out, size_t *cap, size_t *ncap)
{
    const char *a = s + 7, *comma = memchr(s + 7, ',', n - 8), *body;
    size_t an, bn, first, nfirst, nbody, m, k, count = 0, i;
    char *endp, num[32];
    bool autorep = false, fit = false;

    if (comma == NULL) return false;
    an = (size_t)(comma - a);
    a = gtl_trim(a, &an);
    body = comma + 1;
    bn = (size_t)(s + n - 1 - body);
    if (an == 9 && strncasecmp(a, "auto-fill", 9) == 0) {
        autorep = true;
    } else if (an == 8 && strncasecmp(a, "auto-fit", 8) == 0) {
        autorep = fit = true;
    } else {
        if (an == 0 || an >= sizeof num) return false;
        for (i = 0; i < an; i++)
            if (!isdigit((unsigned char)a[i]) && !(i == 0 && a[i] == '+')) return false;
        memcpy(num, a, an);
        num[an] = '\0';
        count = (size_t)strtoull(num, &endp, 10);
        if (*endp != '\0' || count < 1) return false;
    }
    first = out->n;
    nfirst = out->nnames;
    if (!gtl_track_sizes(realm, font, text, body, bn, out, cap, ncap, autorep) || out->n == first) return false;
    if (autorep) {
        if (out->auto_n != 0) return false;
        out->auto_at = first;
        out->auto_n = out->n - first;
        out->auto_fit = fit;
        return true;
    }
    /* §7.2.3.1: the body's line names repeat with its tracks, so a trailing name of one repetition and a
       leading name of the next share a line. Only the names the body itself wrote are repeated. */
    m = out->n - first;
    nbody = out->nnames - nfirst;
    for (k = 1; k < count; k++) {
        for (i = 0; i < nbody; i++) {
            const CssGridLineName *b = &out->names[nfirst + i];
            size_t len = strlen(b->name);
            char *copy = lexbor_malloc(len + 1);

            CHECK(copy != NULL, "css-grid-1 §7.2.3.1: out of memory repeating a line name");
            memcpy(copy, b->name, len + 1);
            gtl_name_push(out, ncap, b->line + k * m, copy);
        }
        for (i = 0; i < m; i++) gtl_push(out, cap, out->tracks[first + i]);
    }
    return true;
}

/* css-grid-2 §7.2's `<line-names>+` of the `n` bytes at `s`, each one more line of `out`. */
static bool gtl_name_sets(const char *text, const char *s, size_t n, CssGridTrackList *out, size_t *ncap)
{
    const char *end = s + n;

    while (s < end && isspace((unsigned char)*s)) s++;
    if (s == end) return false;
    while (s < end) {
        const char *e = css_component_value_end(s, end);

        if (s[0] != '[' || !gtl_line_names(text, s, (size_t)(e - s), out, ncap)) return false;
        out->n++;
        for (s = e; s < end && isspace((unsigned char)*s); s++) {}
    }
    return true;
}

/* css-grid-2 §7.2.3's `<name-repeat>`, `repeat( [ <integer [1,∞]> | auto-fill ], <line-names>+ )`, of the `n` bytes at `s`. */
static bool gtl_name_repeat(const char *text, const char *s, size_t n, CssGridTrackList *out, size_t *ncap)
{
    const char *a = s + 7, *comma = memchr(a, ',', n - 8);
    size_t an, first = out->n, nfirst = out->nnames, sets, named;
    char num[32], *endp;
    unsigned long long count;

    if (comma == NULL) return false;
    an = (size_t)(comma - a);
    a = gtl_trim(a, &an);
    if (!gtl_name_sets(text, comma + 1, (size_t)(s + n - 1 - (comma + 1)), out, ncap)) return false;
    sets = out->n - first;
    named = out->nnames - nfirst;
    if (an == 9 && strncasecmp(a, "auto-fill", 9) == 0) {
        if (out->auto_n != 0) return false;
        out->auto_at = first;
        out->auto_n = sets;
        return true;
    }
    if (an == 0 || an >= sizeof num || !(isdigit((unsigned char)a[0]) || (a[0] == '+' && an > 1))) return false;
    memcpy(num, a, an);
    num[an] = '\0';
    count = strtoull(num, &endp, 10);
    if (*endp != '\0' || count < 1) return false;
    for (unsigned long long k = 1; k < count; k++) {
        for (size_t i = 0; i < named; i++) {
            const CssGridLineName *b = &out->names[nfirst + i];
            char *copy = lexbor_malloc(strlen(b->name) + 1);

            CHECK(copy != NULL, "css-grid-2 §7.2.3: out of memory repeating a line name");
            strcpy(copy, b->name);
            gtl_name_push(out, ncap, b->line + (size_t)k * sets, copy);
        }
        out->n += sets;
    }
    return true;
}

/* `<line-name-list>`, `[ <line-names> | <name-repeat> ]+`, or nothing. */
static bool gtl_line_name_list(const char *text, const char *s, CssGridTrackList *out)
{
    size_t ncap = 0;

    while (isspace((unsigned char)*s)) s++;
    while (*s != '\0') {
        const char *e = css_component_value_end(s, s + strlen(s));
        const size_t n = (size_t)(e - s);
        const bool repeat = n > 8 && strncasecmp(s, "repeat(", 7) == 0 && s[n - 1] == ')';

        if (!(repeat ? gtl_name_repeat(text, s, n, out, &ncap) : gtl_name_sets(text, s, n, out, &ncap))) return false;
        for (s = e; isspace((unsigned char)*s); s++) {}
    }
    return true;
}

size_t css_grid_subgrid_line(const CssGridTrackList *list, size_t lines, size_t line)
{
    const size_t rest = list->n - list->auto_n;
    size_t repeated;

    DCHECK(list->subgrid && line < lines, "a subgrid's line was asked of a track list, or past its last");
    if (list->auto_n == 0) return line < list->n ? line : SIZE_MAX;
    repeated = lines > rest ? (lines - rest) / list->auto_n * list->auto_n : 0;
    if (line < list->auto_at) return line;
    if (line < list->auto_at + repeated) return list->auto_at + (line - list->auto_at) % list->auto_n;
    line = line - repeated + list->auto_n;
    return line < list->n ? line : SIZE_MAX;
}

bool css_grid_track_list_parse(JSContext *realm, const CssFontMetrics *font, const char *text,
                               CssGridTrackList *out)
{
    size_t cap = 0, ncap = 0;
    const char *s = text;

    DCHECK(text != NULL && out != NULL, "a track list was parsed from nothing or into nothing");
    out->names = NULL;
    out->nnames = 0;
    out->tracks = NULL;
    out->n = out->auto_at = out->auto_n = 0;
    out->auto_fit = out->subgrid = false;
    while (isspace((unsigned char)*s)) s++;
    if (strcasecmp(s, "none") == 0) return false;
    if (strncasecmp(s, "subgrid", 7) == 0 && (s[7] == '\0' || s[7] == '[' || isspace((unsigned char)s[7]))) {
        out->subgrid = true;
        if (gtl_line_name_list(text, s + 7, out)) return true;
        css_grid_track_list_free(out);
        return false;
    }
    while (*s != '\0') {
        const char *e = css_component_value_end(s, s + strlen(s));
        size_t n;
        CssGridTrackSize t;
        bool ok;

        n = (size_t)(e - s);
        if (s[0] == '[') {
            ok = gtl_line_names(text, s, n, out, &ncap);
        } else if (n > 8 && strncasecmp(s, "repeat(", 7) == 0 && s[n - 1] == ')') {
            ok = gtl_repeat(realm, font, text, s, n, out, &cap, &ncap);
        } else {
            ok = gtl_track_size(realm, font, s, n, &t);
            if (ok) gtl_push(out, &cap, t);
        }
        if (!ok) { css_grid_track_list_free(out); return false; }
        s = e;
        while (isspace((unsigned char)*s)) s++;
    }
    if (out->n == 0) return false;
    /* §7.2's `<auto-track-list>`: beside an `<auto-repeat>` every track is a `<fixed-size>`, the repeated ones
       included, since "requires definite track sizes so that the number of repetitions can be calculated". */
    if (out->auto_n != 0) {
        size_t i;

        for (i = 0; i < out->n; i++)
            if (!gtl_fixed_size(&out->tracks[i])) { css_grid_track_list_free(out); return false; }
    }
    return true;
}

bool css_grid_track_sizes_parse(JSContext *realm, const CssFontMetrics *font, const char *text,
                                CssGridTrackList *out)
{
    size_t cap = 0;
    const char *s = text;

    DCHECK(text != NULL && out != NULL, "a track size list was parsed from nothing or into nothing");
    memset(out, 0, sizeof *out);
    while (isspace((unsigned char)*s)) s++;
    while (*s != '\0') {
        const char *e = css_component_value_end(s, s + strlen(s));
        CssGridTrackSize t;

        if (!gtl_track_size(realm, font, s, (size_t)(e - s), &t)) {
            css_grid_track_list_free(out);
            return false;
        }
        gtl_push(out, &cap, t);
        s = e;
        while (isspace((unsigned char)*s)) s++;
    }
    return out->n > 0;
}

void css_grid_track_listing_free(CssGridTrackListing *listing)
{
    DCHECK(listing != NULL, "a track listing was released with no record");
    free(listing->text);
    free(listing->form);
    free(listing->sizes);
    memset(listing, 0, sizeof *listing);
}

/* Whether the component at `s` is one of the functions whose arguments are track sizes and line names of their own. */
static bool gtl_nests(const char *s, size_t n)
{
    static const char *const NAMES[] = { "repeat(", "minmax(", "fit-content(" };
    size_t i;

    for (i = 0; i < sizeof NAMES / sizeof NAMES[0]; i++)
        if (n > strlen(NAMES[i]) && strncasecmp(s, NAMES[i], strlen(NAMES[i])) == 0) return true;
    return false;
}

void css_grid_track_list_computed(JSContext *realm, const CssFontMetrics *font, const char *specified,
                                  CssGridTrackListing *out)
{
    const char *p = specified, *const end = specified + strlen(specified), *e;
    JsonBuf text = { 0 }, form = { 0 };

    memset(out, 0, sizeof *out);
    while (p < end) {
        CssLength len;
        char *one = NULL;

        if (isspace((unsigned char)*p) || *p == ',' || *p == ')') {
            json_buf_raw_n(&text, p, 1);
            json_buf_raw_n(&form, p++, 1);
            continue;
        }
        e = css_component_value_end(p, end);
        if (gtl_nests(p, (size_t)(e - p))) e = (const char *)memchr(p, '(', (size_t)(e - p)) + 1;
        else one = strndup(p, (size_t)(e - p));
        if (one != NULL && one[0] != '[' && css_length_parse(realm, font, one, CSS_KEYWORDS_NONE, &len) &&
            len.kind != CSS_LENGTH_PERCENTAGE) {
            char *absolute = css_length_serialize(&len);

            json_buf_raw(&text, absolute);
            json_buf_raw(&form, len.kind == CSS_LENGTH_ABSOLUTE ? "<number>px" : one);
            free(absolute);
            out->sizes = lexbor_realloc(out->sizes, (out->n + 1) * sizeof *out->sizes);
            CHECK(out->sizes != NULL, "css-grid-1 §7.2.5: out of memory holding a listing's lengths");
            out->sizes[out->n++] = len.px;
        } else {
            json_buf_raw_n(&text, p, (size_t)(e - p));
            json_buf_raw_n(&form, p, (size_t)(e - p));
        }
        free(one);
        p = e;
    }
    out->text = json_buf_take(&text);
    out->form = json_buf_take(&form);
}
