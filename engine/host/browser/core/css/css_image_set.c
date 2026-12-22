/* The image-set() notation. See css_image_set.h. */
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include <lexbor/core/base.h>
#include <lexbor/css/css.h>

#include "check.h"
#include "core/css/css_dimension.h"
#include "core/css/css_image.h"
#include "core/css/css_image_set.h"
#include "core/css/css_math.h"
#include "core/css/css_serialize.h"
#include "core/css/css_shorthand.h"
#include "core/css/css_value_parse.h"

/* The most components an option has, and one more that makes it none. */
#define IMAGE_SET_PARTS 4

static char *is_dup(const char *s, size_t n)
{
    char *out = lexbor_malloc(n + 1);

    CHECK(out != NULL, "css-images: OOM copying an image-set() option");
    memcpy(out, s, n);
    out[n] = '\0';
    return out;
}

/* The arguments of the function `name` that `w`/`n` is, or NULL for another component. */
static const char *is_function(const char *w, size_t n, const char *name, size_t *args_n)
{
    size_t k = strlen(name);

    if (n < k + 2 || strncasecmp(w, name, k) != 0 || w[k] != '(' || w[n - 1] != ')') return NULL;
    *args_n = n - k - 2;
    return w + k + 1;
}

/* A <string>'s decoded value, owned, or NULL for another component. */
static char *is_string(const char *w, size_t n)
{
    char *url, *out;

    while (n > 0 && *w == ' ') { w++; n--; }
    while (n > 0 && w[n - 1] == ' ') n--;
    if (n < 2 || (w[0] != '"' && w[0] != '\'') || w[n - 1] != w[0]) return NULL;
    url = lexbor_malloc(n + 6);
    CHECK(url != NULL, "css-images: OOM reading a string of an image-set()");
    memcpy(url, "url(", 4);
    memcpy(url + 4, w, n);
    memcpy(url + 4 + n, ")", 2);
    out = css_image_url(url, n + 5);
    free(url);
    return out;
}

static CssPx is_no_length(void *ctx, double n, const char *unit, size_t unit_len)
{
    (void)ctx; (void)n; (void)unit; (void)unit_len;
    DFAIL("a <resolution> math function holds a length (`calc(1x * sign(1em - 1px))`), whose size the element's font gives. "
          "Build the image-set() read with the element's metrics (css_length.h's css_length_math_leaf)");
    return css_px(0.0);
}

/* css-values-4 §7.4 "Resolution Units"' non-negative <resolution>, a math function's included. */
static bool is_resolution(const char *w, size_t n, double *dppx)
{
    const CssMathResolver none = { is_no_length, NULL, NULL };
    CssMathValue v;
    double num;
    size_t k = 0;

    if (css_math_eval(w, n, &none, LXB_CSS_MATH_PRODUCTION_RESOLUTION, &v)) {
        *dppx = v.num.px > 0.0 ? v.num.px : 0.0;
        return true;
    }
    while (k < n && !((w[k] >= 'a' && w[k] <= 'z') || (w[k] >= 'A' && w[k] <= 'Z'))) k++;
    /* An `e` that a digit follows is the number's exponent; no resolution unit starts with one. */
    if (k + 1 < n && (w[k] | 0x20) == 'e') {
        k++;
        while (k < n && !((w[k] >= 'a' && w[k] <= 'z') || (w[k] >= 'A' && w[k] <= 'Z'))) k++;
    }
    return k > 0 && k < n && css_shorthand_number(w, k, &num) && num >= 0.0 && css_resolution_dppx(w + k, n - k, num, dppx);
}

static bool is_option(const char *item, CssImageSetOption *o)
{
    const char *w[IMAGE_SET_PARTS], *args;
    size_t wl[IMAGE_SET_PARTS], an;
    int n = css_shorthand_components(item, w, wl, IMAGE_SET_PARTS);
    bool resolution = false;
    char *s;

    if (n < 1 || n > 3) return false;
    s = is_string(w[0], wl[0]);
    if (s != NULL) {
        o->image = css_serialize_url(s, strlen(s));
        free(s);
    } else {
        CssImageKind kind = css_image_kind(w[0], wl[0]);

        if (kind == CSS_IMAGE_NOT_AN_IMAGE || kind == CSS_IMAGE_SET) return false;
        o->image = is_dup(w[0], wl[0]);
    }
    o->dppx = 1.0;
    for (int i = 1; i < n; i++) {
        if (o->type == NULL && (args = is_function(w[i], wl[i], "type", &an)) != NULL) {
            o->type = is_string(args, an);
            if (o->type == NULL) return false;
        } else if (!resolution && is_resolution(w[i], wl[i], &o->dppx)) {
            resolution = true;
        } else {
            return false;
        }
    }
    return true;
}

bool css_image_set_parse(const char *text, size_t len, CssImageSet *out)
{
    const char *args;
    char *inner, **items = NULL;
    size_t an;
    bool ok;
    int n;

    *out = (CssImageSet){ 0 };
    args = is_function(text, len, "image-set", &an);
    if (args == NULL) args = is_function(text, len, "-webkit-image-set", &an);
    if (args == NULL) return false;
    inner = is_dup(args, an);
    n = css_comma_list_items(inner, &items);
    free(inner);
    ok = n > 0;
    if (ok) {
        out->v = lexbor_calloc((size_t)n, sizeof *out->v);
        CHECK(out->v != NULL, "css-images: OOM reading an image-set()");
    }
    for (int i = 0; i < n; i++) {
        if (ok) ok = is_option(items[i], &out->v[out->n++]);
        free(items[i]);
    }
    free(items);
    if (!ok) css_image_set_free(out);
    return ok;
}

void css_image_set_free(CssImageSet *s)
{
    for (size_t i = 0; i < s->n; i++) {
        free(s->v[i].image);
        free(s->v[i].type);
    }
    free(s->v);
    *s = (CssImageSet){ 0 };
}

/* The types Chrome for Testing 159.0.8154.112 on Linux asks for an option of, an SVG one not among them. */
static bool is_type_supported(const char *type)
{
    static const char *const TYPES[] = { "avif", "bmp", "gif", "jpeg", "jpg", "jxl", "pjpeg", "png", "apng", "webp", "x-icon",
                                         "vnd.microsoft.icon", "x-png", "x-xbitmap" };

    if (strncasecmp(type, "image/", 6) != 0) return false;
    for (size_t i = 0; i < sizeof TYPES / sizeof TYPES[0]; i++)
        if (!strcasecmp(type + 6, TYPES[i])) return true;
    return false;
}

const CssImageSetOption *css_image_set_select(const CssImageSet *s, double dppx)
{
    const CssImageSetOption *over = NULL, *most = NULL;

    DCHECKF(dppx > 0.0, "an image-set() was asked for its option at %g device pixels a CSS pixel", dppx);
    for (size_t i = 0; i < s->n; i++) {
        const CssImageSetOption *o = &s->v[i];

        if (o->type != NULL && !is_type_supported(o->type)) continue;
        if (o->dppx >= dppx && (over == NULL || o->dppx < over->dppx)) over = o;
        if (most == NULL || o->dppx > most->dppx) most = o;
    }
    return over != NULL ? over : most;
}
