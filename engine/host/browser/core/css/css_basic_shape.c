/* css-shapes-1 §3's `<basic-shape>` and css-masking-1 §5.1's clip-path grammar. See css_basic_shape.h. */
#include <ctype.h>
#include <math.h>
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include <lexbor/core/base.h>

#include "check.h"
#include "core/css/css_basic_shape.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_dimension.h"
#include "core/css/css_length.h"
#include "core/css/css_math.h"
#include "core/css/css_position_value.h"
#include "core/css/css_shorthand.h"
#include "core/json_buf.h"
#include "core/svg/svg_geometry.h"

/* One component value of a function's arguments, with `,` and `/` each a token of their own. */
typedef struct { const char *s; size_t n; } BsTok;

/* CSS Syntax §4's component values of `text`, split on whitespace outside any function or string, with a
   comma or a solidus outside one standing alone. Answers the count; `max` bounds it and a longer list is -1. */
static int bs_tokens(const char *text, size_t n, BsTok *out, int max)
{
    const char *p = text, *end = text + n;
    int k = 0;

    while (p < end) {
        const char *s;
        int depth = 0;

        while (p < end && isspace((unsigned char)*p)) p++;
        if (p == end) break;
        s = p;
        if (*p == ',' || *p == '/') p++;
        else
            while (p < end && (depth > 0 || (!isspace((unsigned char)*p) && *p != ',' && *p != '/'))) {
                if (*p == '"' || *p == '\'') {
                    char q = *p++;

                    while (p < end && *p != q) p += (*p == '\\' && p + 1 < end) ? 2 : 1;
                    if (p < end) p++;
                    continue;
                }
                if (*p == '(') depth++;
                else if (*p == ')' && depth > 0) depth--;
                p++;
            }
        if (k == max) return -1;
        out[k].s = s;
        out[k].n = (size_t)(p - s);
        k++;
    }
    return k;
}

static bool bs_is(BsTok t, const char *kw)
{
    size_t n = strlen(kw);

    return t.n == n && strncasecmp(t.s, kw, n) == 0;
}

static bool bs_is_any(BsTok t, const char *const *kw, size_t n)
{
    size_t i;

    for (i = 0; i < n; i++)
        if (bs_is(t, kw[i])) return true;
    return false;
}

static char *bs_dup(BsTok t)
{
    char *p = lexbor_malloc(t.n + 1);

    CHECK(p != NULL, "css-shapes-1 §3: OOM copying a basic-shape component");
    memcpy(p, t.s, t.n);
    p[t.n] = '\0';
    return p;
}

/* A `<length-percentage>`, or with `percent` false a `<length>`; `non_negative` refuses a literal below zero
   (a math function is clamped where the value is used). */
static bool bs_length(BsTok t, bool percent, bool non_negative)
{
    char *c = bs_dup(t);
    bool ok = percent ? css_length_is_length_percentage(c) : css_length_is_length(c);

    free(c);
    return ok && !(non_negative && t.s[0] == '-' && memchr(t.s, '(', t.n) == NULL);
}

static bool bs_angle(BsTok t)
{
    size_t u = t.n;
    double d;
    char *c;
    bool ok;

    while (u > 0 && isalpha((unsigned char)t.s[u - 1])) u--;
    if (u > 0 && u < t.n && css_shorthand_number(t.s, u, &d) && css_angle_unit(t.s + u, t.n - u)) return true;
    if (memchr(t.s, '(', t.n) == NULL) return false;
    c = bs_dup(t);
    ok = css_math_matches(c, t.n, LXB_CSS_MATH_PRODUCTION_ANGLE);
    free(c);
    return ok;
}

/* css-values-4 §8.3 "2D Positioning: the <position> type", whole over the `k` tokens. */
static bool bs_position(const BsTok *t, int k)
{
    int i;

    if (k < 1 || k > 4) return false;
    for (i = 0; i < k; i++)
        if (bs_is(t[i], ",") || bs_is(t[i], "/")) return false;
    return css_position_is(t[0].s, (size_t)(t[k - 1].s + t[k - 1].n - t[0].s), false);
}

/* css-backgrounds-3's `<'border-radius'>`: `<length-percentage [0,∞]>{1,4} [ / <length-percentage [0,∞]>{1,4}
   ]?`. */
static bool bs_border_radius(const BsTok *t, int k)
{
    int i, side = 0, run = 0;

    for (i = 0; i < k; i++) {
        if (bs_is(t[i], "/")) {
            if (side == 1 || run == 0) return false;
            side = 1;
            run = 0;
            continue;
        }
        if (!bs_length(t[i], true, true) || ++run > 4) return false;
    }
    return run > 0;
}

static int bs_find(const BsTok *t, int k, const char *kw)
{
    int i;

    for (i = 0; i < k; i++)
        if (bs_is(t[i], kw)) return i;
    return k;
}

/* inset(), xywh() and rect(): four or fewer edges, then `[ round <'border-radius'> ]?`. */
static bool bs_rect_family(const char *fn, const BsTok *t, int k)
{
    int r = bs_find(t, k, "round"), i;

    if (r < k && !bs_border_radius(t + r + 1, k - r - 1)) return false;
    if (strcmp(fn, "inset") == 0) {
        if (r < 1 || r > 4) return false;
        for (i = 0; i < r; i++)
            if (!bs_length(t[i], true, false)) return false;
        return true;
    }
    if (r != 4) return false;
    if (strcmp(fn, "xywh") == 0)
        return bs_length(t[0], true, false) && bs_length(t[1], true, false) && bs_length(t[2], true, true) &&
               bs_length(t[3], true, true);
    for (i = 0; i < 4; i++)
        if (!bs_is(t[i], "auto") && !bs_length(t[i], true, false)) return false;
    return true;
}

/* circle() and ellipse(): `<radial-size>? [ at <position> ]?`. Chrome 159.0.8154.112 admits of css-images-4's `<radial-size>` a
   length or a side for a circle, two of either for an ellipse, and no corner. */
static bool bs_radial(bool circle, const BsTok *t, int k)
{
    static const char *const EXTENT[] = { "closest-side", "farthest-side" };
    int a = bs_find(t, k, "at"), i;

    if (a != 0 && a != (circle ? 1 : 2)) return false;
    for (i = 0; i < a; i++) {
        if (!bs_is_any(t[i], EXTENT, COUNTOF(EXTENT)) && !bs_length(t[i], true, true)) return false;
    }
    return a == k || bs_position(t + a + 1, k - a - 1);
}

static bool bs_fill_rule(BsTok t)
{
    return bs_is(t, "nonzero") || bs_is(t, "evenodd");
}

/* The comma-separated groups of `t`, each as a start and a count into it. */
static int bs_groups(const BsTok *t, int k, int *start, int *count, int max)
{
    int g = 0, i, s = 0;

    for (i = 0; i <= k; i++)
        if (i == k || bs_is(t[i], ",")) {
            if (g == max) return -1;
            start[g] = s;
            count[g] = i - s;
            g++;
            s = i + 1;
        }
    return g;
}

static bool bs_pair(const BsTok *t, int k)
{
    return k == 2 && bs_length(t[0], true, false) && bs_length(t[1], true, false);
}

/* `<command-end-point> = [ to <position> | by <coordinate-pair> ]` over the whole of `t`. */
static bool bs_end_point(const BsTok *t, int k)
{
    if (k < 2) return false;
    if (bs_is(t[0], "to")) return bs_position(t + 1, k - 1);
    return bs_is(t[0], "by") && bs_pair(t + 1, k - 1);
}

/* `<relative-control-point> = <coordinate-pair> [ from [ start | end | origin ] ]?`, and with `absolute` the
   `<control-point>` that also admits a `<position>`. */
static bool bs_control_point(const BsTok *t, int k, bool absolute)
{
    static const char *const ANCHOR[] = { "start", "end", "origin" };

    if (k == 4 && bs_is(t[2], "from") && bs_is_any(t[3], ANCHOR, COUNTOF(ANCHOR)) && bs_pair(t, 2)) return true;
    if (bs_pair(t, k)) return true;
    return absolute && bs_position(t, k);
}

/* curve's and smooth's `[ to <position> | by <coordinate-pair> ] with ...`; smooth admits no `with` and one
   control point, curve needs one and admits two. */
static bool bs_curve(bool smooth, const BsTok *t, int k)
{
    int w = bs_find(t, k, "with"), s;
    bool to;

    if (!bs_end_point(t, w)) return false;
    to = bs_is(t[0], "to");
    if (w == k) return smooth;
    s = bs_find(t + w + 1, k - w - 1, "/") + w + 1;
    if (!bs_control_point(t + w + 1, s - w - 1, to)) return false;
    if (s == k) return true;
    return !smooth && bs_control_point(t + s + 1, k - s - 1, to);
}

/* `arc <command-end-point> [ [ of <length-percentage>{1,2} ] && <arc-sweep>? && <arc-size>? && [rotate
   <angle>]? ]`. The end point runs to the first of the bracket's keywords. */
static bool bs_arc(const BsTok *t, int k)
{
    static const char *const KW[] = { "of", "cw", "ccw", "large", "small", "rotate" };
    int e = 1, i;
    bool of = false, sweep = false, size = false, rotate = false;

    while (e < k && !bs_is_any(t[e], KW, COUNTOF(KW))) e++;
    if (!bs_end_point(t, e)) return false;
    for (i = e; i < k; i++) {
        if (bs_is(t[i], "of") && !of) {
            int r = 0;

            of = true;
            while (r < 2 && i + 1 < k && bs_length(t[i + 1], true, false)) { i++; r++; }
            if (r == 0) return false;
        }
        else if ((bs_is(t[i], "cw") || bs_is(t[i], "ccw")) && !sweep) sweep = true;
        else if ((bs_is(t[i], "large") || bs_is(t[i], "small")) && !size) size = true;
        else if (bs_is(t[i], "rotate") && !rotate && i + 1 < k && bs_angle(t[i + 1])) { rotate = true; i++; }
        else return false;
    }
    return of;
}

/* §3.1.1's `<shape-command>`. */
static bool bs_command(const BsTok *t, int k)
{
    static const char *const HTO[] = { "left", "center", "right", "x-start", "x-end" };
    static const char *const VTO[] = { "top", "center", "bottom", "y-start", "y-end" };
    bool h;

    if (k < 1) return false;
    if (bs_is(t[0], "close")) return k == 1;
    if (bs_is(t[0], "move") || bs_is(t[0], "line")) return bs_end_point(t + 1, k - 1);
    if ((h = bs_is(t[0], "hline")) || bs_is(t[0], "vline")) {
        if (k != 3) return false;
        if (bs_is(t[1], "by")) return bs_length(t[2], true, false);
        return bs_is(t[1], "to") && (bs_length(t[2], true, false) ||
                                     (h ? bs_is_any(t[2], HTO, COUNTOF(HTO)) : bs_is_any(t[2], VTO, COUNTOF(VTO))));
    }
    if (bs_is(t[0], "curve")) return bs_curve(false, t + 1, k - 1);
    if (bs_is(t[0], "smooth")) return bs_curve(true, t + 1, k - 1);
    if (bs_is(t[0], "arc")) return bs_arc(t + 1, k - 1);
    return false;
}

/* polygon(), path() and shape(), each over its comma groups. */
static bool bs_listed(const char *fn, const BsTok *t, int k)
{
    int *start, *count, g, i, first = 0;
    bool ok = true;

    start = lexbor_malloc(sizeof *start * (size_t)(k + 1));
    count = lexbor_malloc(sizeof *count * (size_t)(k + 1));
    CHECK(start != NULL && count != NULL, "css-shapes-1 §3.1: OOM splitting a basic shape's arguments");
    g = bs_groups(t, k, start, count, k + 1);
    if (strcmp(fn, "polygon") == 0) {
        /* `<'fill-rule'>? [ round <length> ]? , [<length-percentage> <length-percentage>]#` */
        const BsTok *p = t + start[0];
        int n = count[0], j = 0;

        if (n > 0 && bs_fill_rule(p[0])) j++;
        if (j + 1 < n && bs_is(p[j], "round") && bs_length(p[j + 1], false, true)) j += 2;
        if (j > 0) {
            if (j != n) ok = false;
            first = 1;
        }
        if (g - first < 1) ok = false;
        for (i = first; ok && i < g; i++) ok = bs_pair(t + start[i], count[i]);
    }
    else if (strcmp(fn, "path") == 0) {
        /* `<'fill-rule'>? , <string>` */
        if (g == 2) ok = count[0] == 1 && bs_fill_rule(t[start[0]]);
        else ok = g == 1;
        ok = ok && count[g - 1] == 1 && css_shorthand_string(t[start[g - 1]].s, t[start[g - 1]].n);
    }
    else {
        /* `<'fill-rule'>? from <position> , <shape-command>#` */
        const BsTok *p = t + start[0];
        int n = count[0], j = n > 0 && bs_fill_rule(p[0]) ? 1 : 0;

        ok = g >= 2 && j < n && bs_is(p[j], "from") && bs_position(p + j + 1, n - j - 1);
        for (i = 1; ok && i < g; i++) ok = bs_command(t + start[i], count[i]);
    }
    free(start);
    free(count);
    return ok;
}

bool css_basic_shape_is(const char *text, size_t n)
{
    static const char *const FN[] = { "inset", "xywh", "rect", "circle", "ellipse", "polygon", "path", "shape" };
    const char *open = memchr(text, '(', n);
    char name[8];
    size_t name_n, i;
    BsTok *t;
    int k;
    bool ok = false;

    DCHECK(text != NULL, "css-shapes-1 §3's <basic-shape> question was asked of no text");
    if (open == NULL || text[n - 1] != ')') return false;
    name_n = (size_t)(open - text);
    if (name_n == 0 || name_n >= sizeof name) return false;
    for (i = 0; i < name_n; i++) name[i] = (char)tolower((unsigned char)text[i]);
    name[name_n] = '\0';
    for (i = 0; i < COUNTOF(FN) && strcmp(name, FN[i]) != 0; i++)
        ;
    if (i == COUNTOF(FN)) return false;
    t = lexbor_malloc(sizeof *t * (n + 1));
    CHECK(t != NULL, "css-shapes-1 §3.1: OOM splitting a basic shape's arguments");
    k = bs_tokens(open + 1, n - name_n - 2, t, (int)n + 1);
    if (k >= 0) {
        if (i < 3) ok = bs_rect_family(name, t, k);
        else if (i < 5) ok = bs_radial(i == 3, t, k);
        else ok = bs_listed(name, t, k);
    }
    free(t);
    return ok;
}

/* css-masking-1 §5.1's `<geometry-box> = <shape-box> | fill-box | stroke-box | view-box`, with css-shapes-1's
   `<shape-box> = <visual-box> | margin-box` and css-box-4's `<visual-box> = content-box | padding-box |
   border-box`. */
static bool bs_geometry_box(BsTok t)
{
    static const char *const BOX[] = { "content-box", "padding-box", "border-box", "margin-box", "fill-box",
                                       "stroke-box", "view-box" };

    return bs_is_any(t, BOX, COUNTOF(BOX));
}

static bool bs_url(BsTok t)
{
    return t.n > 5 && t.s[t.n - 1] == ')' && (strncasecmp(t.s, "url(", 4) == 0 || strncasecmp(t.s, "src(", 4) == 0);
}

char *css_clip_path_specified(const char *value)
{
    BsTok t[3];
    int k;
    char *out;
    size_t len;

    DCHECK(value != NULL, "css-masking-1 §5.1's clip-path grammar was asked about no value");
    k = bs_tokens(value, strlen(value), t, 3);
    if (k == 1 && (bs_is(t[0], "none") || bs_url(t[0]) || bs_geometry_box(t[0]) ||
                   css_basic_shape_is(t[0].s, t[0].n)))
        return bs_is(t[0], "none") ? bs_dup((BsTok){ "none", 4 }) : bs_dup(t[0]);
    if (k != 2) return NULL;
    if (!((css_basic_shape_is(t[0].s, t[0].n) && bs_geometry_box(t[1])) ||
          (bs_geometry_box(t[0]) && css_basic_shape_is(t[1].s, t[1].n))))
        return NULL;
    len = t[0].n + 1 + t[1].n;
    out = lexbor_malloc(len + 1);
    CHECK(out != NULL, "css-masking-1 §5.1: OOM copying a clip-path value");
    memcpy(out, t[0].s, t[0].n);
    out[t[0].n] = ' ';
    memcpy(out + t[0].n + 1, t[1].s, t[1].n);
    out[len] = '\0';
    return out;
}

void css_clip_path_parts(const char *computed, CssClipPathParts *out)
{
    BsTok t[2];
    int k = bs_tokens(computed, strlen(computed), t, 2);

    DCHECKF(k == 1 || k == 2, "the computed `clip-path: %s` is not the one or two components its grammar admits", computed);
    memset(out, 0, sizeof *out);
    for (int i = 0; i < k; i++) {
        if (bs_url(t[i])) out->url = true;
        else if (bs_geometry_box(t[i])) { out->box = t[i].s; out->box_n = t[i].n; }
        else if (css_basic_shape_is(t[i].s, t[i].n)) { out->shape = t[i].s; out->shape_n = t[i].n; }
    }
}

/* ---- the computed value ------------------------------------------------------------------------------------------ */

static CssLength bs_computed(lxb_dom_element_t *el, BsTok t)
{
    char *text = bs_dup(t);
    CssLength len = { .kind = CSS_LENGTH_ABSOLUTE };
    bool ok = css_computed_length_text_on(el, text, &len);

    DCHECKF(ok, "`%s` of a basic shape is not the <length-percentage> its grammar admitted", text);
    free(text);
    return len;
}

/* `len` as a percentage and a length in pixels; false for a calculation of more. */
static bool bs_terms(const CssLength *len, double *pct, double *px)
{
    *pct = len->kind == CSS_LENGTH_ABSOLUTE ? 0 : len->pct;
    *px = len->kind == CSS_LENGTH_PERCENTAGE ? 0 : len->px.px;
    return len->tree == NULL;
}

static char *bs_sum(double pct, double px, bool has_pct)
{
    return !has_pct ? css_length_serialize_px(px) : px == 0 ? css_length_serialize_pct(pct) : css_length_serialize_calc(pct, px);
}

/* The four values `v` as one to four, the ones the others give left out. */
static void bs_put_four(JsonBuf *b, char *const v[4])
{
    int n = strcmp(v[3], v[1]) != 0 ? 4 : strcmp(v[2], v[0]) != 0 ? 3 : strcmp(v[1], v[0]) != 0 ? 2 : 1;

    for (int i = 0; i < n; i++) {
        if (i > 0) json_buf_raw(b, " ");
        json_buf_raw(b, v[i]);
    }
}

/* The one to four values at `t` as four computed ones, OWNED. */
static void bs_computed_four(lxb_dom_element_t *el, const BsTok *t, int k, char *out[4])
{
    static const int FROM[4][4] = { { 0, 0, 0, 0 }, { 0, 1, 0, 1 }, { 0, 1, 2, 1 }, { 0, 1, 2, 3 } };

    for (int i = 0; i < 4; i++) {
        const CssLength len = bs_computed(el, t[FROM[k - 1][i]]);

        out[i] = css_length_serialize(&len);
    }
}

/* ` round <'border-radius'>`, or nothing where every radius is 0. */
static void bs_put_round(lxb_dom_element_t *el, JsonBuf *b, const BsTok *t, int k)
{
    const int slash = bs_find(t, k, "/");
    char *h[4], *v[4];
    bool none = true, same = true;

    bs_computed_four(el, t, slash, h);
    if (slash < k) bs_computed_four(el, t + slash + 1, k - slash - 1, v);
    else bs_computed_four(el, t, slash, v);
    for (int i = 0; i < 4; i++) {
        none = none && strcmp(h[i], "0px") == 0 && strcmp(v[i], "0px") == 0;
        same = same && strcmp(h[i], v[i]) == 0;
    }
    if (!none) {
        json_buf_raw(b, " round ");
        bs_put_four(b, h);
        if (!same) {
            json_buf_raw(b, " / ");
            bs_put_four(b, v);
        }
    }
    for (int i = 0; i < 4; i++) {
        free(h[i]);
        free(v[i]);
    }
}

/* The insets of the arguments of `fn`, which §3.2 computes a rect() and an xywh() to; false for a calculation no sum writes. */
static bool bs_insets(lxb_dom_element_t *el, const char *fn, const BsTok *t, int k, char *out[4])
{
    double pct[4], px[4];

    if (strcmp(fn, "inset") == 0) {
        bs_computed_four(el, t, k, out);
        return true;
    }
    for (int i = 0; i < 4; i++) {
        CssLength len;

        if (bs_is(t[i], "auto")) {
            pct[i] = i == 1 || i == 2 ? 100 : 0;
            px[i] = 0;
            continue;
        }
        len = bs_computed(el, t[i]);
        if (!bs_terms(&len, &pct[i], &px[i])) return false;
    }
    if (strcmp(fn, "xywh") == 0) {
        out[0] = bs_sum(pct[1], px[1], pct[1] != 0);
        out[1] = bs_sum(100 - pct[0] - pct[2], -px[0] - px[2], true);
        out[2] = bs_sum(100 - pct[1] - pct[3], -px[1] - px[3], true);
        out[3] = bs_sum(pct[0], px[0], pct[0] != 0);
    } else {
        out[0] = bs_sum(pct[0], px[0], pct[0] != 0);
        out[1] = bs_sum(100 - pct[1], -px[1], true);
        out[2] = bs_sum(100 - pct[2], -px[2], true);
        out[3] = bs_sum(pct[3], px[3], pct[3] != 0);
    }
    return true;
}

static void bs_put_radial(lxb_dom_element_t *el, JsonBuf *b, const BsTok *t, int k)
{
    const int a = bs_find(t, k, "at");
    bool closest = true;
    CssLength p[2];

    for (int i = 0; i < a; i++) closest = closest && bs_is(t[i], "closest-side");
    for (int i = 0; i < a && !closest; i++) {
        if (i > 0) json_buf_raw(b, " ");
        if (bs_length(t[i], true, false)) {
            const CssLength len = bs_computed(el, t[i]);
            char *text = css_length_serialize(&len);

            json_buf_raw(b, text);
            free(text);
        } else {
            json_buf_raw_n(b, t[i].s, t[i].n);
        }
    }
    if (a == k) return;
    json_buf_raw(b, closest ? "at" : " at");
    if (!css_computed_position_text_on(el, t[a + 1].s, (size_t)(t[k - 1].s + t[k - 1].n - t[a + 1].s), p)) return;
    for (int i = 0; i < 2; i++) {
        char *text = css_length_serialize(&p[i]);

        json_buf_raw(b, " ");
        json_buf_raw(b, text);
        free(text);
    }
}

static void bs_put_polygon(lxb_dom_element_t *el, JsonBuf *b, const BsTok *t, int k)
{
    bool gap = false;
    int i = bs_is(t[0], "nonzero") && k > 1 && bs_is(t[1], ",") ? 2 : 0;

    for (; i < k; i++) {
        if (bs_is(t[i], ",")) {
            json_buf_raw(b, ", ");
            gap = false;
            continue;
        }
        if (gap) json_buf_raw(b, " ");
        gap = true;
        if (bs_length(t[i], true, false)) {
            const CssLength len = bs_computed(el, t[i]);
            char *text = css_length_serialize(&len);

            json_buf_raw(b, text);
            free(text);
        } else {
            json_buf_raw_n(b, t[i].s, t[i].n);
        }
    }
}

/* The computed text of the <basic-shape> `s`. */
static void bs_put_shape(lxb_dom_element_t *el, JsonBuf *b, BsTok s)
{
    const char *open = memchr(s.s, '(', s.n);
    const size_t name_n = (size_t)(open - s.s);
    char name[8] = { 0 }, *inset[4];
    BsTok *t = lexbor_malloc(sizeof *t * (s.n + 1));
    int k, r;

    CHECK(t != NULL, "css-shapes-1 §3.2: OOM splitting a basic shape's arguments");
    for (size_t i = 0; i < name_n; i++) name[i] = (char)tolower((unsigned char)s.s[i]);
    k = bs_tokens(open + 1, s.n - name_n - 2, t, (int)s.n + 1);
    r = bs_find(t, k, "round");
    if (strcmp(name, "circle") == 0 || strcmp(name, "ellipse") == 0 || strcmp(name, "polygon") == 0) {
        json_buf_raw(b, name);
        json_buf_raw(b, "(");
        if (name[0] == 'p') bs_put_polygon(el, b, t, k);
        else bs_put_radial(el, b, t, k);
        json_buf_raw(b, ")");
    } else if ((strcmp(name, "inset") == 0 || strcmp(name, "rect") == 0 || strcmp(name, "xywh") == 0) &&
               bs_insets(el, name, t, r, inset)) {
        json_buf_raw(b, "inset(");
        bs_put_four(b, inset);
        for (int i = 0; i < 4; i++) free(inset[i]);
        if (r < k) bs_put_round(el, b, t + r + 1, k - r - 1);
        json_buf_raw(b, ")");
    } else {
        json_buf_raw_n(b, s.s, s.n);
    }
    free(t);
}

char *css_clip_path_computed(lxb_dom_element_t *el, const char *specified)
{
    CssClipPathParts p;
    JsonBuf b = { 0 };
    char *out;

    css_clip_path_parts(specified, &p);
    if (p.shape == NULL) return bs_dup((BsTok){ specified, strlen(specified) });
    bs_put_shape(el, &b, (BsTok){ p.shape, p.shape_n });
    if (p.box != NULL && !bs_is((BsTok){ p.box, p.box_n }, "border-box")) {
        json_buf_raw(&b, " ");
        json_buf_raw_n(&b, p.box, p.box_n);
    }
    out = json_buf_take(&b);
    CHECK(out != NULL, "css-shapes-1 §3.3: OOM writing a basic shape");
    return out;
}

/* ---- the used shape -------------------------------------------------------------------------------------------- */

/* Length `t` declared on `el` in pixels, a percentage of `basis`. */
static double bs_px(lxb_dom_element_t *el, BsTok t, double basis)
{
    char *text = bs_dup(t);
    CssLength len;
    bool ok = css_computed_length_text_on(el, text, &len);

    DCHECKF(ok, "`%s` of a basic shape is not the <length-percentage> its grammar admitted", text);
    free(text);
    if (!ok) return 0.0;
    return len.kind == CSS_LENGTH_ABSOLUTE ? len.px.px : css_length_resolve_pct(len, css_px(basis)).px;
}

/* `t`'s one to four values for the top, right, bottom and left, or a radius's four corners, as css-backgrounds-3 §4.1 expands
   both. */
static void bs_four(lxb_dom_element_t *el, const BsTok *t, int k, const double basis[4], double out[4])
{
    static const int FROM[4][4] = { { 0, 0, 0, 0 }, { 0, 1, 0, 1 }, { 0, 1, 2, 1 }, { 0, 1, 2, 3 } };

    for (int i = 0; i < 4; i++) out[i] = bs_px(el, t[FROM[k - 1][i]], basis[i]);
}

/* `round <'border-radius'>` over the shape's rectangle, its percentages of the reference box `w` by `h`, reduced where two
   curves overlap (css-backgrounds-3 §4.5 "Overlapping Curves"). */
static void bs_used_radii(lxb_dom_element_t *el, const BsTok *t, int k, double w, double h, CssBasicShapeUsed *out)
{
    int slash = bs_find(t, k, "/");
    const double bw[4] = { w, w, w, w }, bh[4] = { h, h, h, h };
    double rx[4], ry[4], f = 1.0;

    bs_four(el, t, slash, bw, rx);
    if (slash < k) bs_four(el, t + slash + 1, k - slash - 1, bh, ry);
    else bs_four(el, t, slash, bh, ry);
    for (int c = 0; c < 4; c++) {
        rx[c] = fmax(0.0, rx[c]);
        ry[c] = fmax(0.0, ry[c]);
    }
    for (int c = 0; c < 4; c += 2) {
        double side = rx[c] + rx[c + 1], end = ry[c == 0 ? 0 : 1] + ry[c == 0 ? 3 : 2];

        if (side > out->rect[2]) f = fmin(f, out->rect[2] / side);
        if (end > out->rect[3]) f = fmin(f, out->rect[3] / end);
    }
    for (int c = 0; c < 4; c++) {
        out->radii[c][0] = rx[c] * f;
        out->radii[c][1] = ry[c] * f;
    }
}

static void bs_used_rect(lxb_dom_element_t *el, const char *fn, const BsTok *t, int k, const double box[4],
                         CssBasicShapeUsed *out)
{
    const double w = box[2], h = box[3], basis[4] = { h, w, h, w };
    int r = bs_find(t, k, "round");
    double e[4];   /* the top, right, bottom and left insets */

    if (strcmp(fn, "inset") == 0) {
        bs_four(el, t, r, basis, e);
    } else if (strcmp(fn, "xywh") == 0) {
        e[3] = bs_px(el, t[0], w);
        e[0] = bs_px(el, t[1], h);
        e[1] = w - e[3] - fmax(0.0, bs_px(el, t[2], w));
        e[2] = h - e[0] - fmax(0.0, bs_px(el, t[3], h));
    } else {
        /* §3.1's rect(): edges from the box's top and left, `auto` the box's own; "The second (right) and third
           (bottom) values are floored by the fourth (left) and second (top) values, respectively." */
        for (int i = 0; i < 4; i++) e[i] = bs_is(t[i], "auto") ? (i == 1 ? w : i == 2 ? h : 0.0) : bs_px(el, t[i], basis[i]);
        e[1] = w - fmax(e[1], e[3]);
        e[2] = h - fmax(e[2], e[0]);
    }
    out->rect[0] = box[0] + e[3];
    out->rect[1] = box[1] + e[0];
    out->rect[2] = fmax(0.0, w - e[1] - e[3]);
    out->rect[3] = fmax(0.0, h - e[0] - e[2]);
    if (r < k) bs_used_radii(el, t + r + 1, k - r - 1, w, h, out);
}

/* css-images-3 §3.2.1's `<radial-size>` of a circle or an ellipse centred `at` in the box `w` by `h`, `closest-side` where
   none is given. */
static void bs_used_radius(lxb_dom_element_t *el, bool circle, const BsTok *t, int a, const double at[2], double w, double h,
                           double r[2])
{
    const double near[2] = { fmin(fabs(at[0]), fabs(w - at[0])), fmin(fabs(at[1]), fabs(h - at[1])) };
    const double far[2] = { fmax(fabs(at[0]), fabs(w - at[0])), fmax(fabs(at[1]), fabs(h - at[1])) };
    const double diagonal = sqrt(w * w + h * h) / sqrt(2.0);

    for (int k = 0; k < 2; k++) {
        const BsTok *v = a > k ? &t[k] : a > 0 ? &t[0] : NULL;
        bool farthest = v != NULL && bs_is(*v, "farthest-side");

        if (v != NULL && !farthest && !bs_is(*v, "closest-side"))
            r[k] = fmax(0.0, bs_px(el, *v, circle ? diagonal : k == 0 ? w : h));
        else if (circle)
            r[k] = farthest ? fmax(far[0], far[1]) : fmin(near[0], near[1]);
        else
            r[k] = farthest ? far[k] : near[k];
    }
}

static void bs_used_radial(lxb_dom_element_t *el, bool circle, const BsTok *t, int k, const double box[4],
                           CssBasicShapeUsed *out)
{
    int a = bs_find(t, k, "at");
    double at[2] = { box[2] / 2.0, box[3] / 2.0 }, r[2];

    if (a < k) {
        const char *s = t[a + 1].s;
        CssLength p[2];
        bool ok = css_computed_position_text_on(el, s, (size_t)(t[k - 1].s + t[k - 1].n - s), p);

        DCHECKF(ok, "`%.*s` of a basic shape is not the <position> its grammar admitted", (int)t[a + 1].n, s);
        for (int i = 0; ok && i < 2; i++)
            at[i] = p[i].kind == CSS_LENGTH_ABSOLUTE ? p[i].px.px : css_length_resolve_pct(p[i], css_px(box[2 + i])).px;
    }
    bs_used_radius(el, circle, t, a, at, box[2], box[3], r);
    out->rect[0] = box[0] + at[0] - r[0];
    out->rect[1] = box[1] + at[1] - r[1];
    out->rect[2] = 2.0 * r[0];
    out->rect[3] = 2.0 * r[1];
    for (int c = 0; c < 4; c++) memcpy(out->radii[c], r, sizeof r);
}

static void bs_used_polygon(lxb_dom_element_t *el, const BsTok *t, int k, const double box[4], CssBasicShapeUsed *out)
{
    bool first = true;
    int i = 0;

    if (bs_fill_rule(t[0]) || bs_is(t[0], "round")) {
        out->evenodd = bs_is(t[0], "evenodd");
        i = bs_find(t, k, ",") + 1;
    }
    for (; i + 1 < k; i += 3) {
        double x = box[0] + bs_px(el, t[i], box[2]), y = box[1] + bs_px(el, t[i + 1], box[3]);

        if (first) raster_path_move_to(&out->path, x, y);
        else raster_path_line_to(&out->path, x, y);
        first = false;
    }
    raster_path_close_path(&out->path);
}

static void bs_used_path(const BsTok *t, int k, const double box[4], CssBasicShapeUsed *out)
{
    const double m[6] = { 1.0, 0.0, 0.0, 1.0, box[0], box[1] };
    char *d = bs_dup((BsTok){ t[k - 1].s + 1, t[k - 1].n - 2 });
    RasterPath p;

    out->evenodd = k > 1 && bs_is(t[0], "evenodd");
    raster_path_init(&p);
    svg_geometry_path_data(d, &p);
    raster_path_append_mapped(&out->path, p.v, p.n, m);
    raster_path_free(&p);
    free(d);
}

bool css_basic_shape_used(lxb_dom_element_t *el, const char *text, size_t n, const double box[4], CssBasicShapeUsed *out)
{
    const char *open = memchr(text, '(', n);
    char name[8] = { 0 };
    size_t name_n = (size_t)(open - text);
    bool ok = true;
    BsTok *t;
    int k;

    DCHECKF(css_basic_shape_is(text, n), "`%.*s` is not one <basic-shape>", (int)n, text);
    for (size_t i = 0; i < name_n; i++) name[i] = (char)tolower((unsigned char)text[i]);
    t = lexbor_malloc(sizeof *t * (n + 1));
    CHECK(t != NULL, "css-shapes-1 §3.1: OOM splitting a basic shape's arguments");
    k = bs_tokens(open + 1, n - name_n - 2, t, (int)n + 1);
    memset(out, 0, sizeof *out);
    raster_path_init(&out->path);
    out->is_path = strcmp(name, "polygon") == 0 || strcmp(name, "path") == 0;
    if (strcmp(name, "polygon") == 0) bs_used_polygon(el, t, k, box, out);
    else if (strcmp(name, "path") == 0) bs_used_path(t, k, box, out);
    else if (strcmp(name, "circle") == 0 || strcmp(name, "ellipse") == 0) bs_used_radial(el, name[0] == 'c', t, k, box, out);
    else if (strcmp(name, "shape") != 0) bs_used_rect(el, name, t, k, box, out);
    else {
        DFAIL("css-shapes-1 §3.1.1's shape() has no used shape: BUILD its commands onto the path");
        raster_path_free(&out->path);
        ok = false;
    }
    free(t);
    return ok;
}
