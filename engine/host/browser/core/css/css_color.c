/* CSS COLOR — CSS Color Module Level 4's `<color>`. See css_color.h for why this is its own component.
 *
 * Most of the parse is lexbor's: `lxb_css_declaration_value_parse` runs the `color` property's grammar
 * (`lxb_css_property_state_color`) over the bytes as CSSOM §6.7.1 "Parsing CSS Values" does, and the
 * `lxb_css_value_color_t` is read out of the declaration it answers. A string that is not one `<color>`
 * (`red;`, `red !important`, `red blue`) answers none, so `input.value = 'red;'` sanitizes to `#000000` as a
 * browser's does.
 *
 * The arithmetic is the spec's. Lexbor hands back the parsed form (hex digits, a colour function's components, which may be
 * math functions or a relative colour's channel keywords), and this file gives them their reference ranges and clamps;
 * css_color_convert.h's §11 converts between spaces, css_math.h evaluates, and §6.1's named colours are data here.
 *
 * `currentcolor` AND THE `<system-color>`s ARE RESOLVED, NOT LOOKED UP. §4.5's parse algorithm resolves the
 * parsed colour to a USED colour against a context element, "or the initial values of the properties if not" —
 * and this entry has no context element to take (see css_color.h), so `currentcolor` is the initial value of
 * the `color` property, which §3.2 gives as CanvasText. The nineteen `<system-color>` keywords are read from
 * this UA's own colour theme in css_system_color.c. */
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/css/css.h>

#include "check.h"
#include "core/css/css_color.h"
#include "core/css/css_color_convert.h"
#include "core/css/css_color_mix.h"
#include "core/css/css_component_value.h"
#include "core/css/css_length.h"
#include "core/css/css_math.h"
#include "core/css/css_system_color.h"
#include "core/css/css_value_parse.h"
#include "core/json_buf.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

const CssColor CSS_COLOR_OPAQUE_BLACK =
    CSS_COLOR_INIT(CSS_COLOR_SPACE_SRGB, 0.0, 0.0, 0.0, 1.0, 0u, true, CSS_COLOR_HERE);

/* ---- CSS Color 4 §6.1's NAMED COLORS -------------------------------------------------------------------------
 *
 * The standard's own table, as data. Lexbor's value registry knows these names — it has to, to parse them — but
 * it keeps only the NAME, because serializing a named colour is echoing the keyword back. The numeric
 * equivalents are what a colour resolved to sRGB needs, and §6.1 is the one place they are defined.
 * SORTED BY NAME, so the lookup is a binary search and a mis-ordered edit is caught by the DCHECK at the miss. */
typedef struct { const char *name; unsigned rgb; } CssNamedColor;

static const CssNamedColor CSS_NAMED_COLORS[] = {
    { "aliceblue", 0xf0f8ff }, { "antiquewhite", 0xfaebd7 }, { "aqua", 0x00ffff },
    { "aquamarine", 0x7fffd4 }, { "azure", 0xf0ffff }, { "beige", 0xf5f5dc },
    { "bisque", 0xffe4c4 }, { "black", 0x000000 }, { "blanchedalmond", 0xffebcd },
    { "blue", 0x0000ff }, { "blueviolet", 0x8a2be2 }, { "brown", 0xa52a2a },
    { "burlywood", 0xdeb887 }, { "cadetblue", 0x5f9ea0 }, { "chartreuse", 0x7fff00 },
    { "chocolate", 0xd2691e }, { "coral", 0xff7f50 }, { "cornflowerblue", 0x6495ed },
    { "cornsilk", 0xfff8dc }, { "crimson", 0xdc143c }, { "cyan", 0x00ffff },
    { "darkblue", 0x00008b }, { "darkcyan", 0x008b8b }, { "darkgoldenrod", 0xb8860b },
    { "darkgray", 0xa9a9a9 }, { "darkgreen", 0x006400 }, { "darkgrey", 0xa9a9a9 },
    { "darkkhaki", 0xbdb76b }, { "darkmagenta", 0x8b008b }, { "darkolivegreen", 0x556b2f },
    { "darkorange", 0xff8c00 }, { "darkorchid", 0x9932cc }, { "darkred", 0x8b0000 },
    { "darksalmon", 0xe9967a }, { "darkseagreen", 0x8fbc8f }, { "darkslateblue", 0x483d8b },
    { "darkslategray", 0x2f4f4f }, { "darkslategrey", 0x2f4f4f }, { "darkturquoise", 0x00ced1 },
    { "darkviolet", 0x9400d3 }, { "deeppink", 0xff1493 }, { "deepskyblue", 0x00bfff },
    { "dimgray", 0x696969 }, { "dimgrey", 0x696969 }, { "dodgerblue", 0x1e90ff },
    { "firebrick", 0xb22222 }, { "floralwhite", 0xfffaf0 }, { "forestgreen", 0x228b22 },
    { "fuchsia", 0xff00ff }, { "gainsboro", 0xdcdcdc }, { "ghostwhite", 0xf8f8ff },
    { "gold", 0xffd700 }, { "goldenrod", 0xdaa520 }, { "gray", 0x808080 },
    { "green", 0x008000 }, { "greenyellow", 0xadff2f }, { "grey", 0x808080 },
    { "honeydew", 0xf0fff0 }, { "hotpink", 0xff69b4 }, { "indianred", 0xcd5c5c },
    { "indigo", 0x4b0082 }, { "ivory", 0xfffff0 }, { "khaki", 0xf0e68c },
    { "lavender", 0xe6e6fa }, { "lavenderblush", 0xfff0f5 }, { "lawngreen", 0x7cfc00 },
    { "lemonchiffon", 0xfffacd }, { "lightblue", 0xadd8e6 }, { "lightcoral", 0xf08080 },
    { "lightcyan", 0xe0ffff }, { "lightgoldenrodyellow", 0xfafad2 }, { "lightgray", 0xd3d3d3 },
    { "lightgreen", 0x90ee90 }, { "lightgrey", 0xd3d3d3 }, { "lightpink", 0xffb6c1 },
    { "lightsalmon", 0xffa07a }, { "lightseagreen", 0x20b2aa }, { "lightskyblue", 0x87cefa },
    { "lightslategray", 0x778899 }, { "lightslategrey", 0x778899 }, { "lightsteelblue", 0xb0c4de },
    { "lightyellow", 0xffffe0 }, { "lime", 0x00ff00 }, { "limegreen", 0x32cd32 },
    { "linen", 0xfaf0e6 }, { "magenta", 0xff00ff }, { "maroon", 0x800000 },
    { "mediumaquamarine", 0x66cdaa }, { "mediumblue", 0x0000cd }, { "mediumorchid", 0xba55d3 },
    { "mediumpurple", 0x9370db }, { "mediumseagreen", 0x3cb371 }, { "mediumslateblue", 0x7b68ee },
    { "mediumspringgreen", 0x00fa9a }, { "mediumturquoise", 0x48d1cc }, { "mediumvioletred", 0xc71585 },
    { "midnightblue", 0x191970 }, { "mintcream", 0xf5fffa }, { "mistyrose", 0xffe4e1 },
    { "moccasin", 0xffe4b5 }, { "navajowhite", 0xffdead }, { "navy", 0x000080 },
    { "oldlace", 0xfdf5e6 }, { "olive", 0x808000 }, { "olivedrab", 0x6b8e23 },
    { "orange", 0xffa500 }, { "orangered", 0xff4500 }, { "orchid", 0xda70d6 },
    { "palegoldenrod", 0xeee8aa }, { "palegreen", 0x98fb98 }, { "paleturquoise", 0xafeeee },
    { "palevioletred", 0xdb7093 }, { "papayawhip", 0xffefd5 }, { "peachpuff", 0xffdab9 },
    { "peru", 0xcd853f }, { "pink", 0xffc0cb }, { "plum", 0xdda0dd },
    { "powderblue", 0xb0e0e6 }, { "purple", 0x800080 }, { "rebeccapurple", 0x663399 },
    { "red", 0xff0000 }, { "rosybrown", 0xbc8f8f }, { "royalblue", 0x4169e1 },
    { "saddlebrown", 0x8b4513 }, { "salmon", 0xfa8072 }, { "sandybrown", 0xf4a460 },
    { "seagreen", 0x2e8b57 }, { "seashell", 0xfff5ee }, { "sienna", 0xa0522d },
    { "silver", 0xc0c0c0 }, { "skyblue", 0x87ceeb }, { "slateblue", 0x6a5acd },
    { "slategray", 0x708090 }, { "slategrey", 0x708090 }, { "snow", 0xfffafa },
    { "springgreen", 0x00ff7f }, { "steelblue", 0x4682b4 }, { "tan", 0xd2b48c },
    { "teal", 0x008080 }, { "thistle", 0xd8bfd8 }, { "tomato", 0xff6347 },
    { "turquoise", 0x40e0d0 }, { "violet", 0xee82ee }, { "wheat", 0xf5deb3 },
    { "white", 0xffffff }, { "whitesmoke", 0xf5f5f5 }, { "yellow", 0xffff00 },
    { "yellowgreen", 0x9acd32 },
};

/* The §6.1 entry for a keyword, or NULL. The keyword comes from lexbor's own value registry, which stores it
   ASCII-lowercased and canonical, so this is a plain comparison and not a case-folding one. */
static const CssNamedColor *css_named_color(const char *name)
{
    size_t lo = 0, hi = sizeof CSS_NAMED_COLORS / sizeof CSS_NAMED_COLORS[0];

    while (lo < hi) {
        size_t mid = lo + (hi - lo) / 2;
        int c = strcmp(name, CSS_NAMED_COLORS[mid].name);

        if (c == 0) return &CSS_NAMED_COLORS[mid];
        if (c < 0) hi = mid;
        else lo = mid + 1;
    }
    return NULL;
}

bool css_color_named_rgb(const char *text, size_t len, uint32_t *rgb)
{
    char name[24];   /* longer than the longest, `lightgoldenrodyellow` */
    const CssNamedColor *named;
    size_t i;

    if (len >= sizeof name) return false;
    for (i = 0; i < len; i++) name[i] = text[i] >= 'A' && text[i] <= 'Z' ? (char)(text[i] - 'A' + 'a') : text[i];
    name[len] = '\0';
    if (strlen(name) != len || (named = css_named_color(name)) == NULL) return false;
    *rgb = named->rgb;
    return true;
}

/* ---- CSS Color 4 §10's COLOUR SPACE KEYWORDS -----------------------------------------------------------------
 *
 * ONE TABLE, BOTH DIRECTIONS. `color()`'s grammar names ten keywords for nine spaces, and §16.5 serializes a
 * space back "with ASCII lowercase letters for ... the color space name" — so the keyword-to-space map and the
 * space-to-keyword map are the same fact and are read out of one place. The FIRST row for a space is the name
 * §16.5 writes, which is why `xyz-d65` precedes the `xyz` that §10.9 defines as the same space: the two
 * keywords are one space, and a serialization has to pick the one that says which white it is. */
typedef struct { const char *name; CssColorSpace space; } CssColorSpaceKeyword;

static const CssColorSpaceKeyword CSS_COLOR_SPACE_KEYWORDS[] = {
    { "srgb",              CSS_COLOR_SPACE_SRGB },
    { "srgb-linear",       CSS_COLOR_SPACE_SRGB_LINEAR },
    { "display-p3",        CSS_COLOR_SPACE_DISPLAY_P3 },
    { "display-p3-linear", CSS_COLOR_SPACE_DISPLAY_P3_LINEAR },
    { "a98-rgb",           CSS_COLOR_SPACE_A98_RGB },
    { "prophoto-rgb",      CSS_COLOR_SPACE_PROPHOTO_RGB },
    { "rec2020",           CSS_COLOR_SPACE_REC2020 },
    { "xyz-d50",           CSS_COLOR_SPACE_XYZ_D50 },
    { "xyz-d65",           CSS_COLOR_SPACE_XYZ_D65 },
    { "xyz",               CSS_COLOR_SPACE_XYZ_D65 },
};

/* §13.3's `<color-space>` members that `color()` does not name. Each is also the function name §16.3 and §16.4
   serialize a colour in that space with. */
static const CssColorSpaceKeyword CSS_COLOR_SPACE_OWN_FUNCTIONS[] = {
    { "lab",   CSS_COLOR_SPACE_LAB },
    { "oklab", CSS_COLOR_SPACE_OKLAB },
    { "hsl",   CSS_COLOR_SPACE_HSL },
    { "hwb",   CSS_COLOR_SPACE_HWB },
    { "lch",   CSS_COLOR_SPACE_LCH },
    { "oklch", CSS_COLOR_SPACE_OKLCH },
};

/* A CSS keyword is ASCII case-insensitive — §16.5's own example serializes `color(dIsPlAy-P3 ...)` — and the
   token's text is whatever the author wrote, so the comparison folds rather than the table. */
static bool css_ascii_ci_eq(const char *a, size_t alen, const char *b)
{
    size_t i;

    for (i = 0; i < alen; i++) {
        char c = a[i];

        if (c >= 'A' && c <= 'Z') c = (char)(c - 'A' + 'a');
        if (b[i] == '\0' || c != b[i]) return false;
    }
    return b[alen] == '\0';
}

bool css_color_space_by_name(const char *name, size_t len, CssColorSpace *out)
{
    size_t i;

    for (i = 0; i < sizeof CSS_COLOR_SPACE_KEYWORDS / sizeof CSS_COLOR_SPACE_KEYWORDS[0]; i++) {
        if (css_ascii_ci_eq(name, len, CSS_COLOR_SPACE_KEYWORDS[i].name)) {
            *out = CSS_COLOR_SPACE_KEYWORDS[i].space;
            return true;
        }
    }
    /* §10.1: "If the <ident> names a non-existent color space ... this argument represents an invalid color."
       The grammar's own <predefined-rgb> and <xyz-space> productions are CLOSED keyword lists, so an ident
       outside them does not match the production at all and the parse fails — and for every caller of this
       component the two readings agree anyway, because §10.1's invalid colour has a used value of opaque black
       and that is exactly what a failed parse gives HTML §4.10.5.1.14. A CSS Color 5 <dashed-ident> custom
       space is the same answer for the same reason: there is no @color-profile rule in this engine for one to
       have been defined by, so every dashed-ident names a non-existent colour space. */
    return false;
}

bool css_color_space_by_interpolation_name(const char *name, size_t len, CssColorSpace *out)
{
    size_t i;

    if (css_color_space_by_name(name, len, out)) return true;
    for (i = 0; i < sizeof CSS_COLOR_SPACE_OWN_FUNCTIONS / sizeof CSS_COLOR_SPACE_OWN_FUNCTIONS[0]; i++) {
        if (css_ascii_ci_eq(name, len, CSS_COLOR_SPACE_OWN_FUNCTIONS[i].name)) {
            *out = CSS_COLOR_SPACE_OWN_FUNCTIONS[i].space;
            return true;
        }
    }
    return false;
}

const char *css_color_space_name(CssColorSpace space)
{
    size_t i;

    for (i = 0; i < sizeof CSS_COLOR_SPACE_KEYWORDS / sizeof CSS_COLOR_SPACE_KEYWORDS[0]; i++) {
        if (CSS_COLOR_SPACE_KEYWORDS[i].space == space) return CSS_COLOR_SPACE_KEYWORDS[i].name;
    }
    for (i = 0; i < sizeof CSS_COLOR_SPACE_OWN_FUNCTIONS / sizeof CSS_COLOR_SPACE_OWN_FUNCTIONS[0]; i++) {
        if (CSS_COLOR_SPACE_OWN_FUNCTIONS[i].space == space) return CSS_COLOR_SPACE_OWN_FUNCTIONS[i].name;
    }
    DFAIL("a CssColorSpace member has no name in either keyword table: a member was added to the enum and not "
          "to the table it is parsed and serialized through");
    return "srgb";
}

/* ---- CSS Color 4 §13.3 "Color Space for Interpolation"'s `<color-interpolation-method>` ------------------
 *
 * <color-interpolation-method> = in [ <rectangular-color-space> | <polar-color-space> <hue-interpolation-method>? ]
 * <hue-interpolation-method> = [ shorter | longer | increasing | decreasing ] hue
 *
 * The answer is a count of component values because every caller meets this production inside a `||`; zero is
 * "no match", since the production's first component is the literal `in`. */
static const char *const CSS_HUE_INTERPOLATION[] = {
    [CSS_HUE_SHORTER] = "shorter", [CSS_HUE_LONGER] = "longer",
    [CSS_HUE_INCREASING] = "increasing", [CSS_HUE_DECREASING] = "decreasing"
};

unsigned css_color_interpolation_method_match(const char *const *w, const size_t *wl, unsigned n,
                                             CssColorInterpolationMethod *out)
{
    CssColorInterpolationMethod m = { CSS_COLOR_SPACE_SRGB, CSS_HUE_SHORTER };
    unsigned h;

    DCHECK(n == 0 || (w != NULL && wl != NULL),
           "CSS Color 4 §13.3's <color-interpolation-method> was handed a component count with no components "
           "to read — the count and the arrays are one argument and have come apart at a caller");
    DCHECK(out != NULL, "CSS Color 4 §13.3's <color-interpolation-method> was matched with nowhere to put it");
    if (n < 2 || !css_ascii_ci_eq(w[0], wl[0], "in")) return 0;
    if (!css_color_space_by_interpolation_name(w[1], wl[1], &m.space)) return 0;
    *out = m;
    /* `<hue-interpolation-method>` is two components, both required, and polar-only: `in oklch shorter` and
       `in srgb shorter hue` match only as far as the space and leave the caller a component it refuses. */
    if (n < 4 || css_color_space_hue_index(m.space) < 0 || !css_ascii_ci_eq(w[3], wl[3], "hue")) return 2;
    for (h = 0; h < sizeof CSS_HUE_INTERPOLATION / sizeof CSS_HUE_INTERPOLATION[0]; h++) {
        if (css_ascii_ci_eq(w[2], wl[2], CSS_HUE_INTERPOLATION[h])) {
            out->hue = (CssHueInterpolation)h;
            return 4;
        }
    }
    return 2;
}

/* ---- the numeric pieces of a parsed colour ------------------------------------------------------------------ */

static double css_clamp01(double v) { return v < 0.0 ? 0.0 : (v > 1.0 ? 1.0 : v); }

static double css_clamp(double v, double lo, double hi) { return v < lo ? lo : (v > hi ? hi : v); }

/* A `<length>` inside a component's math function, which only a type-changing function (`sign(1px)`) can hold. */
static CssPx css_color_length(void *ctx, double n, const char *unit, size_t unit_len)
{
    double px;

    (void)ctx;
    if (css_length_absolute_px(unit, unit_len, n, &px)) return css_px(px);
    DFAIL("a colour component's math function has a relative <length>, and CSS Color 4 §4.5's colour parse holds no element "
          "to absolutize it against. BUILD the parse's context element and resolve it through core/css/css_length.h");
    return css_px(0.0);
}

/* A `<hue>` in degrees, in [0, 360) as CSS Color 4 §4.3 "Representing Cylindrical-coordinate Hues: the <hue> syntax" says:
   "calc(infinity) and calc(-infinity) normalize to 0 degrees". */
static double css_hue_normalized(double n)
{
    if (!isfinite(n)) return 0.0;
    n = fmod(n, 360.0);
    return n < 0.0 ? n + 360.0 : n;
}

/* The value of component `k` as a number whose 100% is `pct100`, an angle in degrees. `channel` holds the origin colour's
   channels in a relative colour. `none` sets `*missing` and answers §4.4's zero, as does a lone channel keyword whose channel
   is missing in the origin (`origin_missing`). */
static double css_color_value(const lxb_css_value_color_component_t *k, double pct100, const double *channel,
                              unsigned origin_missing, bool *missing)
{
    CssMathResolver res = { css_color_length, NULL, NULL, channel };
    CssMathValue v;
    lxb_css_math_production_t type;
    bool ok;

    *missing = false;
    switch (k->type) {
    case LXB_CSS_VALUE_NONE:        *missing = true; return 0.0;
    case LXB_CSS_VALUE__NUMBER:     return k->num;
    case LXB_CSS_VALUE__PERCENTAGE: return k->num * pct100 / 100.0;
    case LXB_CSS_VALUE__ANGLE:
        switch (k->unit) {
        case LXB_CSS_UNIT_DEG:  return k->num;
        case LXB_CSS_UNIT_GRAD: return k->num * 360.0 / 400.0;
        case LXB_CSS_UNIT_RAD:  return k->num * 180.0 / M_PI;
        case LXB_CSS_UNIT_TURN: return k->num * 360.0;
        default:
            DFAIL("a <hue> carried an angle unit that is not deg, grad, rad or turn — CSS Values 4 defines four");
            return 0.0;
        }
    case LXB_CSS_VALUE__MATH:
        break;
    default:
        DFAIL("a colour component came back from lexbor with a type its grammar does not give one");
        return 0.0;
    }
    if (k->math->kind == LXB_CSS_MATH_NODE_CHANNEL) {
        DCHECK(channel != NULL, "a channel keyword stands in a colour that is not relative");
        *missing = (origin_missing & (1u << k->math->channel)) != 0;
        return channel[k->math->channel];
    }
    type = lxb_css_math_type_matches(&k->math->type, LXB_CSS_MATH_PRODUCTION_NUMBER)       ? LXB_CSS_MATH_PRODUCTION_NUMBER
           : lxb_css_math_type_matches(&k->math->type, LXB_CSS_MATH_PRODUCTION_PERCENTAGE) ? LXB_CSS_MATH_PRODUCTION_PERCENTAGE
                                                                                         : LXB_CSS_MATH_PRODUCTION_ANGLE;
    ok = css_math_eval_tree(k->math, &res, type, &v);
    DCHECK(ok && v.tree == NULL, "a colour component's math function lexbor typed does not evaluate to a number");
    if (!ok) return 0.0;
    return type == LXB_CSS_MATH_PRODUCTION_PERCENTAGE ? (v.pct_term ? v.pct : v.num.px) * pct100 / 100.0 : v.num.px;
}

/* The space a colour function's components are in and what 100% of each is; a hue has none. */
static CssColorSpace css_color_function_space(const lxb_css_value_color_t *c, double pct100[3])
{
    static const struct { double pct100[3]; CssColorSpace space; } RGB = { { 255.0, 255.0, 255.0 }, CSS_COLOR_SPACE_SRGB },
        HSL = { { 0.0, 100.0, 100.0 }, CSS_COLOR_SPACE_HSL }, HWB = { { 0.0, 100.0, 100.0 }, CSS_COLOR_SPACE_HWB },
        LAB = { { 100.0, 125.0, 125.0 }, CSS_COLOR_SPACE_LAB }, OKLAB = { { 1.0, 0.4, 0.4 }, CSS_COLOR_SPACE_OKLAB },
        LCH = { { 100.0, 150.0, 0.0 }, CSS_COLOR_SPACE_LCH }, OKLCH = { { 1.0, 0.4, 0.0 }, CSS_COLOR_SPACE_OKLCH };
    const lxb_css_data_t *name;
    CssColorSpace space = CSS_COLOR_SPACE_SRGB;
    bool known;

#define CC_SPACE(row) (memcpy(pct100, (row).pct100, sizeof (row).pct100), (row).space)
    switch (c->type) {
    case LXB_CSS_VALUE_RGB: case LXB_CSS_VALUE_RGBA: return CC_SPACE(RGB);
    case LXB_CSS_VALUE_HSL: case LXB_CSS_VALUE_HSLA: return CC_SPACE(HSL);
    case LXB_CSS_VALUE_HWB:                          return CC_SPACE(HWB);
    case LXB_CSS_VALUE_LAB:                          return CC_SPACE(LAB);
    case LXB_CSS_VALUE_OKLAB:                        return CC_SPACE(OKLAB);
    case LXB_CSS_VALUE_LCH:                          return CC_SPACE(LCH);
    case LXB_CSS_VALUE_OKLCH:                        return CC_SPACE(OKLCH);
    default:                                         break;
    }
#undef CC_SPACE
    name = lxb_css_value_by_id(c->u.function.space);
    known = name != NULL && css_color_space_by_name((const char *)name->name, name->length, &space);
    CHECK(known, "lexbor's color() state kept a colour space CSS Color 4 §10.1 does not name");
    pct100[0] = pct100[1] = pct100[2] = 1.0;
    return space;
}

/* The colour a colour function names (CSS Color 4 §4.1), with `origin` the origin colour of a relative one (css-color-5
   §4.1), which is read in the function's own space. rgb(), hsl() and hwb() resolve to sRGB, clamped into its gamut, except
   where a colour component of hsl() or hwb() is missing: §16.2.2 "CSS serialization of sRGB values" keeps its function. A
   relative one resolves to color(srgb), unclamped, except hsl() or hwb() with anything missing, its alpha included (Chrome
   159.0.8154.112). The others keep their space, with §9.3's and §9.4's parse-time clamps of a
   lightness and a chroma. */
static CssColor css_color_function_used(const lxb_css_value_color_t *c, const CssColor *origin)
{
    const lxb_css_value_color_function_t *fn = &c->u.function;
    double pct100[3], channel[4];
    const CssColorSpace space = css_color_function_space(c, pct100);
    const bool rgb = space == CSS_COLOR_SPACE_SRGB && c->type != LXB_CSS_VALUE_COLOR;
    const bool polar = space == CSS_COLOR_SPACE_HSL || space == CSS_COLOR_SPACE_HWB;
    const int hue = css_color_space_hue_index(space);
    CssColor out = css_color_make(space, 0.0, 0.0, 0.0, 1.0, 0u, false), from;
    unsigned lost = 0u;
    bool missing;
    double v;
    int i;

    DCHECK((origin != NULL) == (fn->origin != NULL), "a relative colour was resolved without its origin, or one that has none with");
    if (origin != NULL) {
        from = *origin;
        css_color_convert(&from, space);
        for (i = 0; i < 3; i++) {
            channel[i] = rgb ? from.c[i] * 255.0 : from.c[i];
            if (from.missing & CSS_COLOR_MISSING_COMPONENT(i)) lost |= 1u << i;
        }
        channel[3] = from.a;
        if (from.missing & CSS_COLOR_MISSING_ALPHA) lost |= 1u << 3;
    }
    for (i = 0; i < 3; i++) {
        v = css_color_value(&fn->c[i], pct100[i], origin != NULL ? channel : NULL, lost, &missing);
        if (i == hue) v = css_hue_normalized(v);
        else if (rgb) v = origin != NULL ? v / 255.0 : css_clamp01(v / 255.0);
        else if (polar && origin == NULL) v = css_clamp(v, 0.0, 100.0);
        else if (i == 0 && c->type != LXB_CSS_VALUE_COLOR && !polar) v = css_clamp(v, 0.0, pct100[0]);
        else if (i == 1 && hue == 2 && v < 0.0) v = 0.0;
        out.c[i] = v;
        if (missing) out.missing |= CSS_COLOR_MISSING_COMPONENT(i);
    }
    if (fn->c[3].type != LXB_CSS_VALUE__UNDEF) {
        out.a = css_clamp01(css_color_value(&fn->c[3], 1.0, origin != NULL ? channel : NULL, lost, &missing));
        if (missing) out.missing |= CSS_COLOR_MISSING_ALPHA;
    } else if (origin != NULL) {
        /* css-color-5 §4.1: an omitted alpha "defaults to that of the origin color". */
        out.a = from.a;
        out.missing |= from.missing & CSS_COLOR_MISSING_ALPHA;
    }
    if (polar && (out.missing & (origin != NULL ? ~0u : ~CSS_COLOR_MISSING_ALPHA)) == 0u) {
        css_color_convert(&out, CSS_COLOR_SPACE_SRGB);
        for (i = 0; i < 3 && origin == NULL; i++) out.c[i] = css_clamp01(out.c[i]);
    }
    out.legacy_srgb = (rgb || polar) && origin == NULL && out.missing == 0u;
    return out;
}

/* ---- a parsed `<color>`, RESOLVED TO A USED COLOUR ----------------------------------------------------------- */

/* An sRGB colour with no missing components: a hex colour, a named colour or `transparent`. */
static bool css_color_srgb(const double rgb[3], double alpha, CssColor *out)
{
    *out = css_color_make(CSS_COLOR_SPACE_SRGB, rgb[0], rgb[1], rgb[2], alpha, 0u, true);
    return true;
}

/* Answers false when the value lexbor produced is not a `<color>` at all — which is the CSS-wide keywords, the
   only other thing `lxb_css_property_state_color` writes into this record. `initial` is a valid value of the
   `color` PROPERTY and is not a colour, so `<input type=color value=initial>` is opaque black in a browser. */
static bool css_color_leaf_to_used(const lxb_css_value_color_t *c, const CssColor *current,
                                   CssColorScheme scheme, CssColor *out)
{
    const lxb_css_data_t *kw;
    const CssNamedColor *named;
    double rgb[3];

    DCHECK(c->type != LXB_CSS_VALUE_LIGHT_DARK && c->type != LXB_CSS_VALUE_COLOR_MIX,
           "a colour that holds other colours reached the leaf resolution; css_color_to_used walks those");
    if (lxb_css_value_color_is_function(c)) {
        *out = css_color_function_used(c, NULL);
        return true;
    }
    switch (c->type) {
    case LXB_CSS_VALUE_INITIAL: case LXB_CSS_VALUE_INHERIT:
    case LXB_CSS_VALUE_UNSET:   case LXB_CSS_VALUE_REVERT:
        return false;

    case LXB_CSS_VALUE_HEX:
        /* Lexbor stores a three- or four-digit hex as its NIBBLES and a six- or eight-digit one as its bytes,
           which is exactly the distinction CSS Color 4 draws when it says the shorter forms are "the longer
           form with each digit DUPLICATED" — duplicating a hex digit is multiplying the nibble by 17. The
           three-digit form's alpha is the one field lexbor fills as a byte rather than a nibble. */
        switch (c->u.hex.type) {
        case LXB_CSS_PROPERTY_COLOR_HEX_TYPE_3:
            rgb[0] = c->u.hex.rgba.r * 17 / 255.0;
            rgb[1] = c->u.hex.rgba.g * 17 / 255.0;
            rgb[2] = c->u.hex.rgba.b * 17 / 255.0;
            return css_color_srgb(rgb, 1.0, out);
        case LXB_CSS_PROPERTY_COLOR_HEX_TYPE_4:
            rgb[0] = c->u.hex.rgba.r * 17 / 255.0;
            rgb[1] = c->u.hex.rgba.g * 17 / 255.0;
            rgb[2] = c->u.hex.rgba.b * 17 / 255.0;
            return css_color_srgb(rgb, c->u.hex.rgba.a * 17 / 255.0, out);
        case LXB_CSS_PROPERTY_COLOR_HEX_TYPE_6:
            rgb[0] = c->u.hex.rgba.r / 255.0;
            rgb[1] = c->u.hex.rgba.g / 255.0;
            rgb[2] = c->u.hex.rgba.b / 255.0;
            return css_color_srgb(rgb, 1.0, out);
        case LXB_CSS_PROPERTY_COLOR_HEX_TYPE_8:
            rgb[0] = c->u.hex.rgba.r / 255.0;
            rgb[1] = c->u.hex.rgba.g / 255.0;
            rgb[2] = c->u.hex.rgba.b / 255.0;
            return css_color_srgb(rgb, c->u.hex.rgba.a / 255.0, out);
        }
        DFAIL("a hex colour carried a digit count that is not three, four, six or eight — those are the four "
              "<hex-color> forms CSS Color 4 defines");
        return false;

    case LXB_CSS_VALUE_TRANSPARENT:
        /* CSS Color 4: "transparent black", the same colour as opaque black but fully transparent. */
        rgb[0] = rgb[1] = rgb[2] = 0.0;
        return css_color_srgb(rgb, 0.0, out);

    /* §4.5 step 2's used colour for the two kinds of value that need context: `currentcolor` is the caller's
       current colour, or `color`'s initial CanvasText; a `<system-color>` is §15.5's colour in the used
       colour scheme. */
    case LXB_CSS_VALUE_CURRENTCOLOR:
        *out = current != NULL ? *current : css_system_color(CSS_SYSTEM_COLOR_CANVASTEXT, scheme);
        return true;

    case LXB_CSS_VALUE_CANVAS:           *out = css_system_color(CSS_SYSTEM_COLOR_CANVAS, scheme);           return true;
    case LXB_CSS_VALUE_CANVASTEXT:       *out = css_system_color(CSS_SYSTEM_COLOR_CANVASTEXT, scheme);       return true;
    case LXB_CSS_VALUE_LINKTEXT:         *out = css_system_color(CSS_SYSTEM_COLOR_LINKTEXT, scheme);         return true;
    case LXB_CSS_VALUE_VISITEDTEXT:      *out = css_system_color(CSS_SYSTEM_COLOR_VISITEDTEXT, scheme);      return true;
    case LXB_CSS_VALUE_ACTIVETEXT:       *out = css_system_color(CSS_SYSTEM_COLOR_ACTIVETEXT, scheme);       return true;
    case LXB_CSS_VALUE_BUTTONFACE:       *out = css_system_color(CSS_SYSTEM_COLOR_BUTTONFACE, scheme);       return true;
    case LXB_CSS_VALUE_BUTTONTEXT:       *out = css_system_color(CSS_SYSTEM_COLOR_BUTTONTEXT, scheme);       return true;
    case LXB_CSS_VALUE_BUTTONBORDER:     *out = css_system_color(CSS_SYSTEM_COLOR_BUTTONBORDER, scheme);     return true;
    case LXB_CSS_VALUE_FIELD:            *out = css_system_color(CSS_SYSTEM_COLOR_FIELD, scheme);            return true;
    case LXB_CSS_VALUE_FIELDTEXT:        *out = css_system_color(CSS_SYSTEM_COLOR_FIELDTEXT, scheme);        return true;
    case LXB_CSS_VALUE_HIGHLIGHT:        *out = css_system_color(CSS_SYSTEM_COLOR_HIGHLIGHT, scheme);        return true;
    case LXB_CSS_VALUE_HIGHLIGHTTEXT:    *out = css_system_color(CSS_SYSTEM_COLOR_HIGHLIGHTTEXT, scheme);    return true;
    case LXB_CSS_VALUE_SELECTEDITEM:     *out = css_system_color(CSS_SYSTEM_COLOR_SELECTEDITEM, scheme);     return true;
    case LXB_CSS_VALUE_SELECTEDITEMTEXT: *out = css_system_color(CSS_SYSTEM_COLOR_SELECTEDITEMTEXT, scheme); return true;
    case LXB_CSS_VALUE_MARK:             *out = css_system_color(CSS_SYSTEM_COLOR_MARK, scheme);             return true;
    case LXB_CSS_VALUE_MARKTEXT:         *out = css_system_color(CSS_SYSTEM_COLOR_MARKTEXT, scheme);         return true;
    case LXB_CSS_VALUE_GRAYTEXT:         *out = css_system_color(CSS_SYSTEM_COLOR_GRAYTEXT, scheme);         return true;
    case LXB_CSS_VALUE_ACCENTCOLOR:      *out = css_system_color(CSS_SYSTEM_COLOR_ACCENTCOLOR, scheme);      return true;
    case LXB_CSS_VALUE_ACCENTCOLORTEXT:  *out = css_system_color(CSS_SYSTEM_COLOR_ACCENTCOLORTEXT, scheme);  return true;

    default:
        break;
    }

    kw = lxb_css_value_by_id(c->type);
    DCHECK(kw != NULL, "a parsed <color> carried a value id lexbor's own registry does not know");
    named = kw ? css_named_color((const char *)kw->name) : NULL;
    if (named) {
        rgb[0] = ((named->rgb >> 16) & 0xff) / 255.0;
        rgb[1] = ((named->rgb >> 8) & 0xff) / 255.0;
        rgb[2] = (named->rgb & 0xff) / 255.0;
        return css_color_srgb(rgb, 1.0, out);
    }
    DFAIL("a <color> lexbor's grammar accepted is neither one of the forms above nor a keyword in CSS Color 4 "
          "§6.1's named-colour table — the grammar has gained a member the table and the cases above have not, "
          "so add it to whichever of the two it belongs to");
    return false;
}

/* One open color-mix() or relative colour of css_color_to_used's walk: the colours of its arguments resolved so far. */
typedef struct {
    const lxb_css_value_color_t *color;
    CssColor got[2];
    unsigned n;
} CcMixFrame;

/* The origin of a relative colour, or NULL. */
static const lxb_css_value_color_t *css_color_origin(const lxb_css_value_color_t *c)
{
    return lxb_css_value_color_is_function(c) ? c->u.function.origin : NULL;
}

/* §4.5 step 2 over a parsed `<color>` at any depth, post-order with a heap stack (nesting is page input):
   css-color-5 §7's light-dark() is its first colour in a light used colour scheme and its second in a dark one,
   §3's color-mix() is the mix of its two colours resolved first, and §4.1's relative colour reads its origin resolved
   first. */
static bool css_color_to_used(const lxb_css_value_color_t *c, const CssColor *current, CssColorScheme scheme,
                              CssColor *out)
{
    CcMixFrame *open = NULL, *grown;
    size_t n = 0, cap = 0;
    CssColor got;
    bool ok = true;

    for (;;) {
        while (c->type == LXB_CSS_VALUE_LIGHT_DARK || c->type == LXB_CSS_VALUE_COLOR_MIX || css_color_origin(c) != NULL) {
            if (c->type == LXB_CSS_VALUE_LIGHT_DARK) {
                c = scheme == CSS_COLOR_SCHEME_DARK ? c->u.light_dark.dark : c->u.light_dark.light;
                continue;
            }
            if (n == cap) {
                cap = cap ? 2 * cap : 4;
                grown = lexbor_realloc(open, cap * sizeof *open);
                CHECK(grown != NULL, "css color: OOM resolving a nested color-mix()");
                open = grown;
            }
            open[n].color = c;
            open[n].n = 0;
            n++;
            c = c->type == LXB_CSS_VALUE_COLOR_MIX ? c->u.mix.color[0] : css_color_origin(c);
        }
        if (!css_color_leaf_to_used(c, current, scheme, &got)) {
            ok = false;
            break;
        }
        /* Hand the colour to the innermost open one, which computes once it has its colours and is handed up. */
        while (n > 0) {
            const lxb_css_value_color_t *up = open[n - 1].color;

            open[n - 1].got[open[n - 1].n++] = got;
            if (up->type != LXB_CSS_VALUE_COLOR_MIX) {
                got = css_color_function_used(up, &open[n - 1].got[0]);
            } else {
                if (open[n - 1].n < 2) break;
                got = css_color_mix_compute(&up->u.mix, open[n - 1].got);
            }
            n--;
        }
        if (n == 0) break;
        c = open[n - 1].color->u.mix.color[1];
    }
    free(open);
    if (ok) *out = got;
    return ok;
}

bool css_color_resolve_parsed(const lxb_css_value_color_t *c, const CssColor *current, CssColorScheme scheme,
                              CssColor *out)
{
    DCHECK(c != NULL && out != NULL, "css color: a parsed colour was resolved from nothing or into nowhere");
    return css_color_to_used(c, current, scheme, out);
}

/* ---- the lexbor-driven reader --------------------------------------------------------------------------- */

/* CSSOM §6.7.1 "Parsing CSS Values" for the `color` property, whose grammar is `<color>`: lexbor's value parse,
   which answers no declaration where the bytes are not one `<color>` (trailing tokens, `!important` and an
   empty value included). */
static bool css_color_parse_lexbor(const char *text, size_t len, const CssColor *current, CssColorScheme scheme,
                                   CssColor *out)
{
    const lxb_css_rule_declaration_t *d;
    CssValueParse vp;
    bool ok = false;

    css_value_parse_begin(&vp);
    d = css_value_parse(&vp, LXB_CSS_PROPERTY_COLOR, text, len);
    if (d != NULL) ok = css_color_to_used((const lxb_css_value_color_t *)d->u.color, current, scheme, out);
    css_value_parse_end(&vp);
    return ok;
}

static char *css_color_dup(const char *s)
{
    size_t n = strlen(s) + 1;
    char *out = lexbor_malloc(n);

    CHECK(out != NULL, "css color: OOM writing a specified colour");
    memcpy(out, s, n);
    return out;
}

/* `text` with each of its math functions simplified, or NULL where that changes nothing. */
static char *css_color_math_simplified(const char *text, lxb_css_number_form_t form)
{
    static const lxb_css_math_production_t WANT[] = { LXB_CSS_MATH_PRODUCTION_NUMBER, LXB_CSS_MATH_PRODUCTION_PERCENTAGE,
                                                      LXB_CSS_MATH_PRODUCTION_ANGLE };
    const char *p = text, *const end = text + strlen(text), *e, *open;
    JsonBuf b = { 0 };
    char *out, *s;
    size_t i;

    while (p < end) {
        if (*p == ' ' || *p == ')') {
            json_buf_raw_n(&b, p++, 1);
            continue;
        }
        e = css_component_value_end(p, end);
        open = memchr(p, '(', (size_t)(e - p));
        if (open != NULL && lxb_css_math_function_by_name((const lxb_char_t *)p, (size_t)(open - p)) ==
                                LXB_CSS_MATH_FUNCTION__UNDEF)
            e = open + 1;
        for (i = 0, s = NULL; open != NULL && e != open + 1 && s == NULL && i < sizeof WANT / sizeof WANT[0]; i++)
            s = css_math_specified_serialize(p, (size_t)(e - p), WANT[i], form);
        if (s != NULL) json_buf_raw(&b, s);
        else json_buf_raw_n(&b, p, (size_t)(e - p));
        free(s);
        p = e;
    }
    out = json_buf_take(&b);
    CHECK(out != NULL, "css color: OOM writing a specified colour");
    if (strcmp(out, text) != 0) return out;
    free(out);
    return NULL;
}

char *css_color_specified_serialize(const char *text, lxb_css_number_form_t form)
{
    const lxb_css_rule_declaration_t *d;
    const lxb_css_value_color_t *c;
    char out[CSS_COLOR_FUNCTION_MAX];
    CssValueParse vp;
    CssColor used;
    bool resolves = false;

    DCHECK(text != NULL, "css color: no text was given for a specified colour");
    if (strchr(text, '(') == NULL) return NULL;
    css_value_parse_begin(&vp);
    d = css_value_parse(&vp, LXB_CSS_PROPERTY_COLOR, text, strlen(text));
    c = d != NULL ? (const lxb_css_value_color_t *)d->u.color : NULL;
    if (c != NULL && css_color_origin(c) == NULL)
        switch (c->type) {
        case LXB_CSS_VALUE_RGB: case LXB_CSS_VALUE_RGBA: case LXB_CSS_VALUE_HSL: case LXB_CSS_VALUE_HSLA:
        case LXB_CSS_VALUE_HWB:
            used = css_color_function_used(c, NULL);
            css_color_serialize_computed(&used, out);
            resolves = true;
            break;
        case LXB_CSS_VALUE_LAB: case LXB_CSS_VALUE_LCH: case LXB_CSS_VALUE_OKLAB: case LXB_CSS_VALUE_OKLCH: case LXB_CSS_VALUE_COLOR:
            if (strchr(strchr(text, '(') + 1, '(') != NULL) break;   /* a math function, which stays one */
            used = css_color_function_used(c, NULL);
            css_color_serialize_computed(&used, out);
            resolves = true;
            break;
        default:
            break;
        }
    css_value_parse_end(&vp);
    if (d == NULL) return NULL;
    if (!resolves) return css_color_math_simplified(text, form);
    return strcmp(out, text) != 0 ? css_color_dup(out) : NULL;
}

/* The next token, whitespace skipped, still unconsumed. Lexbor's tokenizer returns NULL only where it failed to
   allocate, so NULL is the allocation floor and not a parse answer. */
static const lxb_css_syntax_token_t *css_color_peek(lxb_css_syntax_tokenizer_t *tkz)
{
    const lxb_css_syntax_token_t *t = lxb_css_syntax_token_wo_ws(tkz);

    CHECK(t != NULL, "css color: OOM tokenizing a colour");
    return t;
}

/* ---- the entry points ------------------------------------------------------------------------------------ */

bool css_color_is_currentcolor(const char *text, size_t len)
{
    lxb_css_syntax_tokenizer_t *tkz = lxb_css_syntax_tokenizer_create();
    const lxb_css_syntax_token_t *t;
    bool is = false;

    CHECK(tkz != NULL, "css color: the CSS tokenizer allocation failed");
    CHECK(lxb_css_syntax_tokenizer_init(tkz) == LXB_STATUS_OK, "css color: the CSS tokenizer could not initialise");
    lxb_css_syntax_tokenizer_buffer_set(tkz, (const lxb_char_t *)text, len);
    t = css_color_peek(tkz);
    if (t->type == LXB_CSS_SYNTAX_TOKEN_IDENT &&
        css_ascii_ci_eq((const char *)lxb_css_syntax_token_ident(t)->data, lxb_css_syntax_token_ident(t)->length,
                        "currentcolor")) {
        lxb_css_syntax_token_consume(tkz);
        is = css_color_peek(tkz)->type == LXB_CSS_SYNTAX_TOKEN__EOF;
    }
    lxb_css_syntax_tokenizer_destroy(tkz);
    return is;
}

bool css_color_parse(const char *text, size_t len, CssColor *out)
{
    return css_color_parse_in(text, len, NULL, CSS_COLOR_SCHEME_LIGHT, out);
}

bool css_color_parse_in(const char *text, size_t len, const CssColor *current, CssColorScheme scheme,
                        CssColor *out)
{
    DCHECK(out != NULL, "css color: a parse was asked for with nowhere to put the result");
    return css_color_parse_lexbor(text, len, current, scheme, out);
}

/* Blink's QuantizeTo8Bit: truncation at 256 less one ulp, back over 255. */
static float css_color_quantize_blink(float v)
{
    return (float)(int)(v * nextafterf(256.0f, 0.0f)) / 255.0f;
}

/* Color::Dark and Color::Light's shared body: the channels scaled by `dark`'s multiplier of the largest. */
static CssColor css_color_shade(CssColor c, bool dark)
{
    CssColor out = c;
    float r, g, b, v, m;

    css_color_convert(&out, CSS_COLOR_SPACE_SRGB);
    r = (float)out.c[0];
    g = (float)out.c[1];
    b = (float)out.c[2];
    v = fmaxf(r, fmaxf(g, b));
    if (!dark && v == 0.0f)
        return css_color_make(CSS_COLOR_SPACE_SRGB, 84.0 / 255.0, 84.0 / 255.0, 84.0 / 255.0, out.a, 0u, true);
    m = dark ? (v == 0.0f ? 0.0f : fmaxf(0.0f, (v - 0.33f) / v)) : fminf(1.0f, v + 0.33f) / v;
    return css_color_make(CSS_COLOR_SPACE_SRGB, css_color_quantize_blink(r * m), css_color_quantize_blink(g * m),
                          css_color_quantize_blink(b * m), out.a, 0u, true);
}

CssColor css_color_dark(CssColor c)
{
    return css_color_shade(c, true);
}

CssColor css_color_light(CssColor c)
{
    return css_color_shade(c, false);
}

void css_color_convert(CssColor *c, CssColorSpace dest)
{
    double xyz[3];
    int i;

    DCHECK(c != NULL, "css color: a conversion was asked for with no colour");
    for (i = 0; i < 3; i++) {
        DCHECK(!(c->missing & CSS_COLOR_MISSING_COMPONENT(i)) || c->c[i] == 0.0,
               "a missing component carries a value other than zero — §11 step 2's `replace any missing "
               "component with zero` is a no-op in this component ONLY because §4.4's zero is stored beside "
               "the flag at every point a colour is built, and one of those points stored something else");
    }
    /* §11 defines the conversion "where src and dest are different". Where they are the same there is nothing
       to convert, and that is not a shortcut: it is the whole reason a missing component can survive to a
       serialization at all. */
    if (c->space == dest) return;

    /* §11.2 "To prepare a color col1 for conversion": its powerless components become missing, and then
       "Replace any missing component with zero" forgets every missing component. The alpha's flag is kept:
       alpha is in none of the two spaces' transfer functions, matrices or white points. */
    css_color_space_powerless(c->space, c->c, c->missing);
    c->missing &= CSS_COLOR_MISSING_ALPHA;
    css_color_space_to_xyz_d65(c->space, c->c, xyz);
    /* The last step's "This may produce missing components": §4.4's powerless ones in the result. */
    c->missing |= css_color_space_from_xyz_d65(dest, xyz, c->c);
    c->space = dest;
    c->legacy_srgb = false;
}

/* HTML §4.10.5.1.14 step 4.2's rounding: into the range 0 to 255 inclusive, to the nearest integer with a tie
   going towards +infinity — CSS Values 4's rule, which is `floor(x + 0.5)` and NOT C's `round`, whose tie goes
   away from zero and therefore answers -1.5 differently.
   A NaN is the one input the two comparisons below cannot place — both are false for it and the cast is then
   undefined — so it is asserted rather than silently becoming whatever the cast produced. */
static int css_round_255(double v)
{
    double n;

    DCHECK(!isnan(v), "a NaN colour component reached HTML §4.10.5.1.14 step 4.2's rounding — the range check "
                      "below cannot place it and the conversion that produced it should have asserted first");
    n = floor(v * 255.0 + 0.5);
    if (n < 0.0) return 0;
    if (n > 255.0) return 255;
    return (int)n;
}

void css_color_quantize_8bit(CssColor *c)
{
    int i;

    DCHECK(c != NULL, "css color: an 8-bit quantization was asked for with no colour");
    DCHECK(c->space == CSS_COLOR_SPACE_SRGB,
           "HTML §4.10.5.1.14 step 4.2's rounding reached a colour that is not sRGB — step 4.1 converts to "
           "'srgb' first and the two steps are in that order because `the range 0 to 255` is the Limited sRGB "
           "state's 8 bits per component, so its caller ran them the other way round or skipped 4.1");
    for (i = 0; i < 3; i++)
        c->c[i] = css_round_255(c->c[i]) / 255.0;
}

void css_color_serialize_html(const CssColor *c, char out[8])
{
    static const char HEX[] = "0123456789abcdef";
    int v[3], i;

    DCHECK(c->space == CSS_COLOR_SPACE_SRGB,
           "CSS Color 4 §16.2.1's HTML-compatible serialization is defined for an sRGB value, and the colour "
           "reaching it is in another colour space — HTML §4.10.5.1.14 step 4.1 converts to 'srgb' before it "
           "chooses this form, so its caller skipped the conversion");
    DCHECK(c->a == 1.0, "CSS Color 4 §16.2.1 states the HTML-compatible serialization only for an alpha of 1, "
                        "and a caller reaching it with any other alpha skipped the step that makes it 1 — for "
                        "HTML §4.10.5.1.14 that is `serialize a color well control color` step 3");
    for (i = 0; i < 3; i++) {
        DCHECK(c->c[i] >= 0.0 && c->c[i] <= 1.0
               && fabs(c->c[i] * 255.0 - floor(c->c[i] * 255.0 + 0.5)) < 1e-9,
               "a component that is not one of the 256 this form can write reached §16.2.1's serialization — "
               "HTML §4.10.5.1.14 step 4.2 rounds every component into 0 to 255 before step 6 serializes, so "
               "its caller skipped css_color_quantize_8bit");
        v[i] = css_round_255(c->c[i]);
    }
    out[0] = '#';
    for (i = 0; i < 3; i++) {
        out[1 + i * 2] = HEX[(v[i] >> 4) & 0xf];
        out[2 + i * 2] = HEX[v[i] & 0xf];
    }
    out[7] = 0;
}

/* §16.5's and §16.1.2's `<number>`: base ten, "." as the decimal separator, a leading zero that "must not be
   omitted", six decimal places with trailing fractional zeroes omitted along with a then-empty decimal point,
   and "rounded towards +∞, not truncated".
 *
 * THE ROUNDING IS DONE ON THE DECIMAL EXPANSION, not by scaling the double, because both of the obvious
 * shortcuts get the tie wrong and the tie is reachable. `printf("%.6f")` rounds a tie to EVEN, which answers
 * 0.007812 for the exactly-representable 0.0078125 where §16.5 asks for 0.007813; multiplying by a million
 * first rounds twice, and the second rounding can invent a tie the value did not have. So the value is printed
 * with far more decimals than the grid — enough that no double can be closer to a midpoint than the printed
 * digits can show — and the string is then rounded at the sixth decimal, with the midpoint going to the
 * GREATER of the two candidates, which is what "towards +∞" means for a negative component too. */
static size_t css_color_write_number_at(double v, size_t decimals, char *out, size_t cap)
{
    char buf[384];
    int n;
    size_t dot, first, tail, i, len;
    bool up = false;

    DCHECK(isfinite(v), "a non-finite component reached CSS Color 4 §16.5's serialization — §16.5 allows an "
                        "implementation-defined limit for values approaching infinity and this component does "
                        "not impose one, so build that limit where the components are computed");
    DCHECK(decimals >= 1 && decimals <= 20,
           "a decimal grid outside the two CSS Color 4 states — §16.1.2 and §16.5's six places, and §16.1.1's "
           "three for a LEGACY alpha — reached this rounding, whose thirty printed decimals are what bound it");
    n = snprintf(buf, sizeof buf, "%.30f", v);
    CHECK(n > 0 && (size_t)n + 2 <= sizeof buf,
          "css color: a <number>'s decimal expansion did not fit the buffer §16.5's serialization prints it in");
    len = (size_t)n;

    first = buf[0] == '-' ? 1u : 0u;
    for (dot = first; dot < len && buf[dot] != '.'; dot++) { }
    DCHECK(dot < len && len > dot + 30,
           "the decimal expansion of a <number> came back from snprintf without the thirty decimal places it "
           "was asked for — the rounding below indexes them by position");

    /* Round at the LAST decimal of the grid: the digits beyond it decide, and an exact midpoint goes upwards. */
    tail = dot + decimals + 1;
    if (buf[tail] > '5') {
        up = true;
    }
    else if (buf[tail] == '5') {
        for (i = tail + 1; i < len && buf[i] == '0'; i++) { }
        up = i < len ? true : (first == 0);   /* an exact midpoint: towards +∞, so up in magnitude only if + */
    }

    if (up) {
        i = dot + decimals;
        for (;;) {
            if (buf[i] == '.') { i--; continue; }
            if (buf[i] < '9') { buf[i]++; break; }
            buf[i] = '0';
            if (i == first) {
                /* Every digit carried — 9.9999996 becomes 10.000000 — so the number grew a place. */
                memmove(buf + first + 1, buf + first, len - first + 1);
                buf[first] = '1';
                dot++;
                len++;
                break;
            }
            i--;
        }
    }

    len = dot + decimals + 1;
    while (len > 0 && buf[len - 1] == '0') len--;
    if (len > 0 && buf[len - 1] == '.') len--;
    buf[len] = 0;
    /* A negative that rounds to zero on the grid serializes as 0: WPT's color-mix() computed values expect
       `color(srgb 1 0 0 / 0.5)` where an interpolation leaves -1e-17. */
    if (len == 2 && buf[0] == '-' && buf[1] == '0') {
        buf[0] = '0';
        buf[1] = 0;
        len = 1;
    }

    CHECK(len + 1 <= cap, "css color: §16.5's serialization ran out of room for a component");
    memcpy(out, buf, len + 1);
    return len;
}

/* §16.1.2 and §16.5's grid: "the serialized value must contain six decimal places (unless trailing zeroes have
   been removed)". */
static size_t css_color_write_number(double v, char *out, size_t cap)
{
    return css_color_write_number_at(v, 6, out, cap);
}

/* CSS Color 4 §16.2's SERIALIZATION OF AN sRGB VALUE, which is the form a COMPUTED or USED colour takes: "for
 * the computed and used value, the corresponding sRGB value is used", so a `red` that was a keyword in the
 * declared value is `rgb(255, 0, 0)` here, and `transparent` is `rgba(0, 0, 0, 0)`.
 * §16.2.2 STATES IT AS TWO FORMS AND THE MISSING COMPONENTS DECIDE WHICH. With none missing it is the LEGACY
 * comma form — `rgb()` when the clamped alpha is exactly 1 and `rgba()` otherwise, function name in ASCII
 * lowercase, the three components as `<number>`s in [0, 255] "regardless of the bit depth with which they are
 * stored", commas each followed by exactly one ASCII space, including the one before the alpha ("not slash").
 * With at least one component missing the legacy form "cannot represent none", so §16.2.2 sends the value to
 * the `color(srgb ...)` form instead — which is `css_color_serialize_function` and is why this delegates to it
 * rather than converting the `none` to a zero. That delegation is the whole reason both live in one file.
 * THE ALPHA IS §16.1.1's LEGACY ALPHA and not §16.1.2's: "the serialized value must contain at least two
 * decimal places (unless trailing zeroes have been removed)", which is the precision that round-trips an
 * integer percentage, rounded towards +∞ like every other number here.
 * Returns the length written, not counting the NUL. */
/* CSS Color 4 §16.1.1 "Serializing legacy alpha values" over the alpha as an 8-bit integer, which is how Chrome
   155 holds a legacy colour's alpha (paint4-chrome/alpha-chrome155.txt: 0.123 serializes as 0.12, 0.9254 as
   0.925, #00f8 as 0.533): the hundredth that rounds to the same byte, else the byte divided by 0.255 rounded to
   a thousandth. Integer arithmetic, so §16.1.1's "rounding up if two values are equally close" is exact. */
static double css_color_legacy_alpha(double a)
{
    long byte = (long)floor(a * 255.0 + 0.5), p;

    for (p = 0; p <= 100; p++)
        if ((p * 255 + 50) / 100 == byte) return (double)p / 100.0;
    return (double)((byte * 2000 + 255) / 510) / 1000.0;
}

size_t css_color_serialize_srgb(const CssColor *c, char out[CSS_COLOR_FUNCTION_MAX])
{
    int v[3], i, n;
    size_t len;

    DCHECK(c != NULL, "css color: an sRGB serialization was asked for with no colour");
    DCHECK(c->space == CSS_COLOR_SPACE_SRGB,
           "CSS Color 4 §16.2's serialization is stated for an sRGB value and the colour reaching it is in "
           "another colour space — §11's conversion is what puts a computed colour in sRGB, and the caller "
           "that chose this form over the one for its own space skipped it");
    /* §16.2.2's second branch, verbatim in its condition: "if the value has at least one missing color
       component, the serialization form is chosen to preserve those components as the none keyword". */
    if (c->missing != 0u) return css_color_serialize_function(c, out);
    DCHECK(c->a >= 0.0 && c->a <= 1.0,
           "an alpha outside [0, 1] reached §16.2's serialization — CSS Color 4 §16.1.2 states that an "
           "<alpha-value> outside the range is clamped at parse time, so it was not");
    for (i = 0; i < 3; i++) v[i] = css_round_255(c->c[i]);
    n = snprintf(out, CSS_COLOR_FUNCTION_MAX, "%s(%d, %d, %d", c->a == 1.0 ? "rgb" : "rgba",
                 v[0], v[1], v[2]);
    CHECK(n > 0 && (size_t)n < CSS_COLOR_FUNCTION_MAX, "css color: §16.2's components did not fit");
    len = (size_t)n;
    /* "if the alpha is exactly 1, the rgb() form is used, with an implicit alpha; otherwise, the rgba() form is
       used, with an explicit alpha value." */
    if (c->a != 1.0) {
        CHECK(len + 2 < CSS_COLOR_FUNCTION_MAX, "css color: §16.2's alpha separator did not fit");
        out[len++] = ',';
        out[len++] = ' ';
        len += css_color_write_number_at(css_color_legacy_alpha(c->a), 3, out + len, CSS_COLOR_FUNCTION_MAX - len);
    }
    CHECK(len + 2 <= CSS_COLOR_FUNCTION_MAX, "css color: §16.2's closing parenthesis did not fit");
    out[len++] = ')';
    out[len] = 0;
    return len;
}

size_t css_color_serialize_computed(const CssColor *c, char out[CSS_COLOR_FUNCTION_MAX])
{
    DCHECK(c != NULL, "css color: a computed-colour serialization was asked for with no colour");
    DCHECKF(!c->legacy_srgb || (c->space == CSS_COLOR_SPACE_SRGB && c->missing == 0u),
            "an sRGB-interpolating colour in space %d with missing components %#x, made at %s; only a legacy sRGB "
            "value with none is one, and a conversion clears the flag", (int)c->space, c->missing, c->made_at);
    return c->legacy_srgb ? css_color_serialize_srgb(c, out) : css_color_serialize_function(c, out);
}

/* `text` appended to `out` at `len`, answering the new length. */
static size_t css_color_put(char *out, size_t len, const char *text)
{
    size_t n = strlen(text);

    CHECK(len + n < CSS_COLOR_FUNCTION_MAX, "css color: a §16 serialization did not fit its buffer");
    memcpy(out + len, text, n + 1);
    return len + n;
}

size_t css_color_serialize_function(const CssColor *c, char out[CSS_COLOR_FUNCTION_MAX])
{
    unsigned pct = 0u;   /* components written as `<percentage>`s */
    size_t len = 0;
    int i;

    DCHECK(c != NULL, "css color: a §16 serialization was asked for with no colour");
    out[0] = 0;
    /* CSS Color 5 §11.1's table: a mix in hsl or hwb serializes as color(srgb ...), unless "at least one
       missing color component (including a missing alpha ...)" keeps CSS Color 4 §16.2.2's modern form, whose
       saturation and lightness, or whiteness and blackness, are `<percentage>`s. */
    if ((c->space == CSS_COLOR_SPACE_HSL || c->space == CSS_COLOR_SPACE_HWB) && c->missing == 0u) {
        CssColor srgb = *c;

        css_color_convert(&srgb, CSS_COLOR_SPACE_SRGB);
        return css_color_serialize_function(&srgb, out);
    }
    switch (c->space) {
    case CSS_COLOR_SPACE_HSL: case CSS_COLOR_SPACE_HWB:
        pct = CSS_COLOR_MISSING_COMPONENT(1) | CSS_COLOR_MISSING_COMPONENT(2);
        len = css_color_put(out, len, css_color_space_name(c->space));
        len = css_color_put(out, len, "(");
        break;
    case CSS_COLOR_SPACE_LAB: case CSS_COLOR_SPACE_OKLAB: case CSS_COLOR_SPACE_LCH: case CSS_COLOR_SPACE_OKLCH:
        /* §16.3 "Serializing Lab and LCH values" and §16.4 "Serializing Oklab and OkLCh values": the
           function's own lowercase name and each component a `<number>` in its reference range. */
        len = css_color_put(out, len, css_color_space_name(c->space));
        len = css_color_put(out, len, "(");
        break;
    default:
        /* §16.5 "Serializing values of the color() function". */
        len = css_color_put(out, len, "color(");
        len = css_color_put(out, len, css_color_space_name(c->space));
        len = css_color_put(out, len, " ");
        break;
    }
    for (i = 0; i < 3; i++) {
        if (i > 0) len = css_color_put(out, len, " ");
        if (c->missing & CSS_COLOR_MISSING_COMPONENT(i)) len = css_color_put(out, len, "none");
        else {
            len += css_color_write_number(c->c[i], out + len, CSS_COLOR_FUNCTION_MAX - len);
            if (pct & CSS_COLOR_MISSING_COMPONENT(i)) len = css_color_put(out, len, "%");
        }
    }
    /* §16.1: "If, after clamping to the range [0, 1] the alpha is 1, it is omitted from the serialization". A
       missing alpha is not 1 and is written `none`. */
    if ((c->missing & CSS_COLOR_MISSING_ALPHA) || c->a != 1.0) {
        len = css_color_put(out, len, " / ");
        if (c->missing & CSS_COLOR_MISSING_ALPHA) len = css_color_put(out, len, "none");
        else {
            DCHECK(c->a >= 0.0 && c->a <= 1.0,
                   "an alpha outside [0, 1] reached §16's serialization — CSS Color 4 §16.1.2 states that an "
                   "<alpha-value> outside the range is clamped at parse time, so it was not");
            len += css_color_write_number(c->a, out + len, CSS_COLOR_FUNCTION_MAX - len);
        }
    }
    return css_color_put(out, len, ")");
}
