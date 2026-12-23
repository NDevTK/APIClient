/* css-masking-1's `mask` and its longhands. See css_mask_shorthand.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_component_value.h"
#include "core/css/css_defaulting.h"
#include "core/css/css_fill_layer.h"
#include "core/css/css_mask_shorthand.h"

enum { MK_IMAGE, MK_POSITION, MK_SIZE, MK_REPEAT, MK_ORIGIN, MK_CLIP, MK_COMPOSITE, MK_MODE };

const char *const CSS_MASK_SHORTHAND_LONGHANDS[CSS_MASK_SHORTHAND_N] = {
    "mask-image", "mask-position", "mask-size", "mask-repeat", "mask-origin", "mask-clip", "mask-composite", "mask-mode",
};

/* The `Initial:` lines of css-masking-1 §7.1 to §7.8, as a specified value writes them. */
static const char *const MK_INITIAL[CSS_MASK_SHORTHAND_N] = {
    "none", "0% 0%", "auto", "repeat", "border-box", "border-box", "add", "match-source",
};

/* css-masking-1 §7.6's `<coord-box>` and css-shapes-1's `<geometry-box>` less `margin-box`, which Chrome refuses, with the
   legacy names of the first three. */
static const char *const BOX[] = { "border-box", "padding-box", "content-box", "fill-box", "stroke-box", "view-box",
                                   "border", "padding", "content" };
/* §7.5 "Masking Area: the mask-clip property": a box, `no-clip`, or the legacy `text`. */
static const char *const CLIP_ONLY[] = { "no-clip", "text" };
/* §7.8 "Compositing mask layers: the mask-composite property", and the legacy operators of -webkit-mask-composite. */
static const char *const COMPOSITE[] = { "add", "subtract", "intersect", "exclude", "clear", "copy", "source-over", "source-in",
                                         "source-out", "source-atop", "destination-over", "destination-in", "destination-out",
                                         "destination-atop", "xor", "plus-lighter" };
/* §7.2 "Masking Mode: the mask-mode property". */
static const char *const MODE[] = { "alpha", "luminance", "match-source" };

static unsigned mk_match_keyword(const char *const *set, unsigned set_n, const char *const *w, const size_t *wl, unsigned n,
                                 char **out)
{
    const char *kw = n > 0 ? css_fill_layer_keyword(set, set_n, w[0], wl[0]) : NULL;

    if (kw == NULL) return 0;
    *out = css_fill_layer_strdup(kw);
    return 1;
}

/* The term of longhand `idx` at `w`, as css_fill_layer.h's matchers answer. */
static unsigned mk_match(int idx, const char *const *w, const size_t *wl, unsigned n, char **out)
{
    unsigned took;

    switch (idx) {
    case MK_IMAGE:     return css_fill_layer_match_image(w, wl, n, out);
    case MK_POSITION:  return css_fill_layer_match_position(w, wl, n, out);
    case MK_SIZE:      return css_fill_layer_match_size(w, wl, n, out);
    case MK_REPEAT:    return css_fill_layer_match_repeat(w, wl, n, out);
    case MK_ORIGIN:    return mk_match_keyword(BOX, COUNTOF(BOX), w, wl, n, out);
    case MK_CLIP:
        took = mk_match_keyword(BOX, COUNTOF(BOX), w, wl, n, out);
        return took != 0 ? took : mk_match_keyword(CLIP_ONLY, COUNTOF(CLIP_ONLY), w, wl, n, out);
    case MK_COMPOSITE: return mk_match_keyword(COMPOSITE, COUNTOF(COMPOSITE), w, wl, n, out);
    default:
        DCHECK(idx == MK_MODE, "a mask term was asked of no longhand of css_mask_shorthand.c");
        return mk_match_keyword(MODE, COUNTOF(MODE), w, wl, n, out);
    }
}

typedef struct { char *v[CSS_MASK_SHORTHAND_N]; } MaskLayer;

static void mk_layer_free(MaskLayer *l)
{
    for (int i = 0; i < CSS_MASK_SHORTHAND_N; i++) free(l->v[i]);
    memset(l, 0, sizeof *l);
}

/* One `<mask-layer>`: a term the layer does not name stays NULL. "If one <geometry-box> value and the no-clip keyword are
   present then <geometry-box> sets mask-origin and no-clip sets mask-clip to that value", and one box alone sets both. */
static bool mk_layer_parse(const char *text, size_t len, MaskLayer *out)
{
    static const int ORDER[] = { MK_POSITION, MK_REPEAT, MK_ORIGIN, MK_CLIP, MK_COMPOSITE, MK_MODE, MK_IMAGE };
    const char *w[CSS_FILL_LAYER_MAX_WORDS];
    size_t wl[CSS_FILL_LAYER_MAX_WORDS];
    int n = css_component_values(text, len, w, wl, CSS_FILL_LAYER_MAX_WORDS);
    unsigned i = 0, k;

    memset(out, 0, sizeof *out);
    if (n <= 0) return false;
    while (i < (unsigned)n) {
        unsigned took = 0;

        for (k = 0; k < COUNTOF(ORDER) && took == 0; k++)
            if (out->v[ORDER[k]] == NULL) took = mk_match(ORDER[k], w + i, wl + i, (unsigned)n - i, &out->v[ORDER[k]]);
        if (took == 0) break;
        i += took;
        /* `[ / <bg-size> ]?` follows a position and nothing else. */
        if (ORDER[k - 1] == MK_POSITION && i < (unsigned)n && wl[i] == 1 && w[i][0] == '/') {
            took = mk_match(MK_SIZE, w + i + 1, wl + i + 1, (unsigned)n - i - 1, &out->v[MK_SIZE]);
            if (took == 0) break;
            i += 1 + took;
        }
    }
    if (i < (unsigned)n) {
        mk_layer_free(out);
        return false;
    }
    if (out->v[MK_ORIGIN] != NULL && out->v[MK_CLIP] == NULL) out->v[MK_CLIP] = css_fill_layer_strdup(out->v[MK_ORIGIN]);
    return true;
}

static int mk_index(const char *longhand)
{
    for (int i = 0; i < CSS_MASK_SHORTHAND_N; i++)
        if (strcmp(CSS_MASK_SHORTHAND_LONGHANDS[i], longhand) == 0) return i;
    return -1;
}

bool css_mask_shorthand_validates_longhand(const char *longhand) { return mk_index(longhand) >= 0; }

const char *css_mask_shorthand_initial(const char *longhand)
{
    int idx = mk_index(longhand);

    return idx >= 0 ? MK_INITIAL[idx] : NULL;
}

char *css_mask_shorthand_component(const char *value, const char *longhand)
{
    int idx = mk_index(longhand);
    size_t len = strlen(value), pos = 0, gl;
    const char *g;
    CssFillLayerBuf b;
    MaskLayer layer;

    if (idx < 0) return NULL;
    if (css_wide_keyword(value)) return css_fill_layer_strdup(value);
    css_fill_layer_buf_init(&b);
    while (css_comma_list_next(value, len, &pos, &g, &gl)) {
        if (!mk_layer_parse(g, gl, &layer)) {
            free(b.s);
            return NULL;
        }
        if (b.n > 0) css_fill_layer_buf_addz(&b, ", ");
        css_fill_layer_buf_addz(&b, layer.v[idx] != NULL ? layer.v[idx] : MK_INITIAL[idx]);
        mk_layer_free(&layer);
    }
    return b.s;
}

char *css_mask_shorthand_longhand_value(const char *longhand, const char *value)
{
    int idx = mk_index(longhand);
    size_t len = strlen(value), pos = 0, gl;
    const char *g;
    CssFillLayerBuf b;

    DCHECK(idx >= 0, "a longhand that is not `mask`'s was asked of its grammar");
    if (css_wide_keyword(value)) return css_fill_layer_strdup(value);
    css_fill_layer_buf_init(&b);
    while (css_comma_list_next(value, len, &pos, &g, &gl)) {
        const char *w[CSS_FILL_LAYER_MAX_WORDS];
        size_t wl[CSS_FILL_LAYER_MAX_WORDS];
        int n = css_component_values(g, gl, w, wl, CSS_FILL_LAYER_MAX_WORDS);
        char *v = NULL;
        unsigned took = n > 0 ? mk_match(idx, w, wl, (unsigned)n, &v) : 0;

        if (took == 0 || took != (unsigned)n) {
            free(v);
            free(b.s);
            return NULL;
        }
        if (b.n > 0) css_fill_layer_buf_addz(&b, ", ");
        css_fill_layer_buf_addz(&b, v);
        free(v);
    }
    return b.s;
}

/* One layer's text: each term away from its initial, in `mask`'s order, with an origin before a clip that differs from it and a
   size after its position; a layer with none is its image. */
static void mk_layer_write(CssFillLayerBuf *b, char *const *t)
{
    size_t from = b->n;
    bool said[CSS_MASK_SHORTHAND_N], first = true;
    int i;

    for (i = 0; i < CSS_MASK_SHORTHAND_N; i++) said[i] = strcmp(t[i], MK_INITIAL[i]) != 0;
    if (said[MK_SIZE]) said[MK_POSITION] = true;
    if (said[MK_CLIP] || said[MK_ORIGIN]) {
        said[MK_ORIGIN] = said[MK_ORIGIN] || strcmp(t[MK_CLIP], "no-clip") != 0;
        said[MK_CLIP] = strcmp(t[MK_ORIGIN], t[MK_CLIP]) != 0;
    }
    for (i = 0; i < CSS_MASK_SHORTHAND_N; i++) {
        if (!said[i]) continue;
        if (!first) css_fill_layer_buf_addz(b, i == MK_SIZE ? " / " : " ");
        css_fill_layer_buf_addz(b, t[i]);
        first = false;
    }
    if (b->n == from) css_fill_layer_buf_addz(b, MK_INITIAL[MK_IMAGE]);
}

char *css_mask_shorthand_value(const char *const *values)
{
    unsigned layers = 0, count = 0, k;
    CssFillLayerBuf b;
    int i;

    /* CSSOM §6.7.2: lists of different lengths are no `mask`'s. */
    for (i = 0; i < CSS_MASK_SHORTHAND_N; i++) {
        free(css_fill_layer_group_at(values[i], 0, &count));
        if (i == 0) layers = count;
        else if (count != layers) return NULL;
    }
    css_fill_layer_buf_init(&b);
    for (k = 0; k < layers; k++) {
        char *t[CSS_MASK_SHORTHAND_N];

        for (i = 0; i < CSS_MASK_SHORTHAND_N; i++) t[i] = css_fill_layer_group_at(values[i], k, NULL);
        if (k > 0) css_fill_layer_buf_addz(&b, ", ");
        mk_layer_write(&b, t);
        for (i = 0; i < CSS_MASK_SHORTHAND_N; i++) free(t[i]);
    }
    return b.s;
}
