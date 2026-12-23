/* CSS COLOR — CSS Color Module Level 4's `<color>`: the PARSE, the conversion its callers ask for, and the
 * serializations a spec names.
 *
 * ONE PROBLEM: a string in, a colour out, and that colour back out as the string a spec names. It is its own
 * component because its callers are not one another's: HTML §4.10.5.1.14's colour well control sanitizes its
 * value through it, §4.10.5.1.14's constraint-validation clause decides SUFFERING FROM BAD INPUT by whether the
 * same parse returns failure, and the CSSOM and the canvas both reach for `<color>` on their own terms. Written
 * inside any one of them it would be that caller's private idea of what a colour is, and the first thing to go
 * wrong is the two disagreeing about which strings are colours at all.
 *
 * Lexbor owns the grammar, through `lxb_css_property_state_color` and the one `<color>` handler every colour
 * property's state calls: hex, the legacy and modern functions, the Lab family, §10.1's color(), css-color-5's
 * light-dark() and color-mix(), the named and system colours, `transparent` and `currentcolor`. This component
 * resolves what lexbor parsed (css_color_mix.h computes a mix).
 * What is NOT lexbor's either way is the numeric part — the named colours by §6.1's own table, and every
 * conversion between spaces (§7.1's and §8.1's HSL and HWB included) by §11 in its own component
 * (css_color_convert.c), all ported as data and arithmetic.
 *
 * A colour keeps the space it was written in, because §11 makes that observable: converting a colour to the
 * space it is already in is not a conversion, so its missing components (`none`) survive, while converting
 * between two spaces replaces each with zero. `lab()`, `lch()`, `oklab()` and `oklch()` therefore resolve to
 * their own spaces (§15.2 "Resolving Lab and LCH values", §15.3 "Resolving Oklab and OkLCh values"); the
 * legacy `hsl()` and `hwb()` resolve to sRGB (§7 "HSL Colors: hsl() and hsla() functions"' "HSL colors
 * resolve to sRGB"). A caller that needs another space converts at the point of use. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_COLOR_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_COLOR_H
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <lexbor/css/value.h>

#include "core/css/css_color_convert.h"
#include "core/css/css_color_scheme.h"

/* A `<color>`: three components in `space`, an alpha, and which of the four are MISSING.
   The components are NOT clamped into the [0, 1] reference range, because a colour that came from lab(),
   lch(), oklab(), oklch() or a wider `color()` space can legitimately lie outside the destination's gamut and
   §11 preserves that: it gamut maps only when the destination "is a physical output color space, such as a
   display", which a used value is not. The clip is the SERIALIZATION's, and each caller's spec says where —
   HTML §4.10.5.1.14 step 4.2 says "Round each of color's components so they are in the range 0 to 255,
   inclusive", while §16.5's `color()` form keeps the
   out-of-gamut number, which is why HTML's own example of a Display P3 well's value is
   `color(display-p3 1.84 -0.19 0.72 / 0.6)`.
   `a` IS clamped to [0, 1] — CSS Color 4 §16.1.2: "<alpha-value>s which were specified outside the valid range
   are clamped at parse time".
   `missing` is CSS Color 4 §4.4's missing components, the `none` keyword: a missing component "behaves as a
   zero value" for every purpose except two — §13.4's interpolation, and its own serialization, which "represents
   that component as being the none keyword". The zero is therefore stored in `c`/`a` as well, so nothing that
   computes with a colour has to consult the bitmap; only §11's conversion and the serializations do. */
typedef struct {
    CssColorSpace space;
    double c[3];
    double a;
    unsigned missing;
    /* §13.3's sRGB-interpolating colour: one of §16.2's sRGB values (hex, rgb(), rgba(), hsl(), hsla(), hwb(), a
       named or system colour, `transparent`) resolved with no missing component, whose computed value §16.2.2
       serializes as `rgb()`/`rgba()`. False for `color(srgb ...)` and a color-mix() result; a conversion to
       another space clears it. */
    bool legacy_srgb;
    /* The file:line of the css_color_make that made it, for an assert about the colour to name its producer. */
    const char *made_at;
} CssColor;

/* The one way a CssColor is made: every field is a parameter, so a field added later fails to compile at each
   producer rather than reaching a reader uninitialised. `made_at` is the caller's file:line. CSS_COLOR_INIT is
   the same field list as a constant initializer, for a static colour. */
#define CSS_COLOR_STR_(x) #x
#define CSS_COLOR_STR(x)  CSS_COLOR_STR_(x)
#define CSS_COLOR_HERE    __FILE__ ":" CSS_COLOR_STR(__LINE__)
#define CSS_COLOR_INIT(space, c0, c1, c2, a, missing, legacy_srgb, made_at)                                      \
    { (space), { (c0), (c1), (c2) }, (a), (missing), (legacy_srgb), (made_at) }

static inline CssColor css_color_make_at(CssColorSpace space, double c0, double c1, double c2, double a,
                                         unsigned missing, bool legacy_srgb, const char *made_at)
{
    CssColor c = CSS_COLOR_INIT(space, c0, c1, c2, a, missing, legacy_srgb, made_at);

    return c;
}

#define css_color_make(space, c0, c1, c2, a, missing, legacy_srgb)                                              \
    css_color_make_at((space), (c0), (c1), (c2), (a), (missing), (legacy_srgb), CSS_COLOR_HERE)

/* Whether `x` and `y` are one colour: every value field, never `made_at` or padding. */
static inline bool css_color_same(const CssColor *x, const CssColor *y)
{
    return x->space == y->space && x->c[0] == y->c[0] && x->c[1] == y->c[1] && x->c[2] == y->c[2] &&
           x->a == y->a && x->missing == y->missing && x->legacy_srgb == y->legacy_srgb;
}

#define CSS_COLOR_MISSING_ALPHA         (1u << 3)

/* CSS Color 4's "opaque black" — `rgb(0 0 0 / 100%)`, the colour §4.10.5.1.14 falls to when the parse fails. */
extern const CssColor CSS_COLOR_OPAQUE_BLACK;

/* CSS Color 4 §4.5's "parse a CSS <color> value", given a string and no context element: parse the input as a
   `<color>` and resolve it to a used colour, or answer false on failure. With no element §4.5 resolves against
   the initial values of the properties: `currentcolor` is `color`'s initial CanvasText, and the system colours
   and css-color-5 §7's light-dark() take `color-scheme`'s initial `normal`, the UA default light scheme. */
bool css_color_parse(const char *text, size_t len, CssColor *out);

/* CSS Color 4 §6.1's named colour the `len` bytes at `text` spell in any ASCII case, as 0xRRGGBB; false for any other
   word, a system colour's and `transparent` included. */
bool css_color_named_rgb(const char *text, size_t len, uint32_t *rgb);

/* §4.5 for a caller that has a context element: `currentcolor`, anywhere in the value, is `*current` (§6.4 "The
   currentcolor keyword"'s used value of `color`), and the system colours and light-dark() resolve in the
   element's used colour scheme `scheme` (core/css/css_color_scheme.h). A NULL `current` is `color`'s initial
   value in `scheme`. */
bool css_color_parse_in(const char *text, size_t len, const CssColor *current, CssColorScheme scheme,
                        CssColor *out);

/* §4.5's step 2 over a `<color>` lexbor's grammar already parsed (a component of a larger value, such as SVG 2
   §13.2's `<paint>`), with css_color_parse_in's context. False for a CSS-wide keyword, which is no colour. */
struct lxb_css_value_color;
bool css_color_resolve_parsed(const struct lxb_css_value_color *c, const CssColor *current, CssColorScheme scheme,
                              CssColor *out);

/* CSS Color 4 §10.1's `<predefined-rgb> | <xyz-space>` keyword `name`, ASCII case-insensitively, as the space
   it names. False for any other ident, the lab family and the polar spaces included. */
bool css_color_space_by_name(const char *name, size_t len, CssColorSpace *out);

/* CSS Color 4 §13.3's `<color-space>` keyword `name` (the `color()` keywords plus lab, oklab, hsl, hwb, lch and
   oklch), ASCII case-insensitively, as the space it names. False for any other ident. */
bool css_color_space_by_interpolation_name(const char *name, size_t len, CssColorSpace *out);

/* The lowercase name §16 writes for `space`: its first `color()` keyword, or its own function's name. STATIC. */
const char *css_color_space_name(CssColorSpace space);

/* Is `text` the one keyword `currentcolor`, read as CSS Syntax 3 reads an ident so an escape spelling it counts. */
bool css_color_is_currentcolor(const char *text, size_t len);

/* CSS Color 4 §11's CONVERTING COLORS, in place. Converting a colour to the space it is already in is NOT a
   conversion — §11 defines the algorithm only "where src and dest are different" — so it is an identity here,
   which is what keeps a missing component missing. Any other destination replaces every missing COMPONENT with
   zero (§11 step 2) and runs the pipeline in css_color_convert.c. The ALPHA is carried across untouched,
   missing or not: §11's steps are the source and destination colour spaces' transfer functions, matrices and
   white points, and alpha belongs to none of them. */
void css_color_convert(CssColor *c, CssColorSpace dest);

/* Blink's Color::Dark and Color::Light at Chromium 159.0.8154.112 (platform/graphics/color.cc): `c` in sRGB
   with each channel scaled by max(0, (v − 0.33) / v), or by min(1, v + 0.33) / v, where v is the largest
   channel, each quantized to 8 bits; Light answers rgb(84, 84, 84) for a black, keeping the alpha. The two
   tones of css-backgrounds-3 §3.2's 3-D border styles, which "UAs may choose their own algorithm" for
   (CSS 2.1 §8.5.3), are derived from them (core/paint/display_list_raster.c). */
CssColor css_color_dark(CssColor c);
CssColor css_color_light(CssColor c);

/* HTML §4.10.5.1.14's `serialize a color well control color` step 4.2: "Round each of color's components so
   they are in the range 0 to 255, inclusive. Components are to be rounded towards +∞" — the 8-bit quantization
   the Limited sRGB state's name refers to, applied to the three components and not to the alpha. This is also
   the one place the sRGB gamut clip happens, and the only place it is allowed to: a lab() or oklch() colour
   outside the gamut arrives with a component below 0 or above 1, and "in the range 0 to 255 inclusive" is what
   §4.10.5.1.14 does about it.
   A missing component stays missing: rounding it is a computation on its value, which §4.4 says "behaves as a
   zero value", and §4.4's other sentence — that a serialized missing component is still the `none` keyword —
   is unaffected by having computed with the zero. */
void css_color_quantize_8bit(CssColor *c);

/* CSS Color 4 §16.2.1's HTML-COMPATIBLE SERIALIZATION of an sRGB value: "#" followed by the two-digit lowercase
   hexadecimal representations of the red, green and blue components. Writes seven characters and a NUL.
   The colour must already be sRGB and already through §4.10.5.1.14 step 4.2's rounding — both are asserted,
   because this form has no way to express a component this step has not already put in 0..255.
   §16.2.1 states the form only for an alpha of 1, so an alpha other than 1 is a caller that skipped the step
   that makes it 1. A MISSING component is written as its zero: §16.2's "any missing values are converted to 0
   if the chosen serialization form cannot represent the none keyword", and this form cannot. */
void css_color_serialize_html(const CssColor *c, char out[8]);

/* The longest string §16.5's form can produce, plus its NUL: the longest colour space name, four components
   each of which is a `<number>` serialized in base ten with no exponent — so up to DBL_MAX's 309 integer
   digits, a sign, a point and six decimals — and the separators. */
#define CSS_COLOR_FUNCTION_MAX 1400

/* CSS Color 4 §16's serialization of a colour in its own non-legacy form, chosen by its space: §16.5's
   `color(<space> c0 c1 c2)` for a predefined space; §16.3's `lab()`/`lch()` and §16.4's `oklab()`/`oklch()`
   with L, a, b and C as `<number>`s; and for hsl and hwb, which only CSS Color 5 §11.1's color-mix() result
   can be in, that table's `color(srgb ...)`, or the modern `hsl()`/`hwb()` form with `%` components where a
   component is missing. An alpha other than 1 follows " / ". Numbers are base ten with six decimals (§16.1.2's
   figure, which meets every space's round-trip precision), trailing zeroes dropped, rounded towards +∞; a
   missing component is `none`. Answers the length written, not counting the NUL. */
size_t css_color_serialize_function(const CssColor *c, char out[CSS_COLOR_FUNCTION_MAX]);

/* CSS Color 4 §16.2's SERIALIZATION OF AN sRGB VALUE — the LEGACY comma form, `rgb(255, 0, 0)` or
   `rgba(255, 0, 0, 0.5)`, which is what a COMPUTED or USED colour serializes as and what a page comparing
   against getComputedStyle reads. §16.2.2 routes a colour with a MISSING component to the `color(srgb ...)`
   form instead, because the comma form cannot write `none`, so the answer is not always an `rgb()` and the
   buffer is the same one that form needs. The colour must already be sRGB (§11's conversion is the caller's).
   Returns the length written, not counting the NUL. */
size_t css_color_serialize_srgb(const CssColor *c, char out[CSS_COLOR_FUNCTION_MAX]);

/* CSS Color 4 §16's serialization of a computed or used colour: §16.2.2's legacy form for an sRGB-interpolating
   colour (`legacy_srgb`), and the colour's own function form otherwise (§16.5's `color(srgb ...)` included).
   Returns the length written, not counting the NUL. */
size_t css_color_serialize_computed(const CssColor *c, char out[CSS_COLOR_FUNCTION_MAX]);

/* The specified `<color>` `text` as CSSOM writes it: rgb(), hsl() and hwb() as the sRGB colour they are (CSS Color 4 §16.2.2),
   another function of plain components as it computes, its percentages numbers, and each math function of one simplified
   (css-values-4 §10.13), numbers in `form`. OWNED; NULL where `text` is no colour or is written so already.
   Named residual. Not covered: a colour inside light-dark(), color-mix() or a relative colour's `from`, and a sum with a
   channel keyword, whose number Chrome 159.0.8154.112 writes first (`calc(-55 + r)`). Next diff builds: this walk over the
   parsed colour. Absence shows as: `el.style.color` reading `light-dark(rgb(1 2 3), red)` as the page wrote it.
   Named residual. Not covered: css-color-5's alpha() and contrast-color(), which Chrome 159.0.8154.112 supports. Next diff
   builds: both beside the relative functions. Absence shows as: a declaration of either dropped. */
char *css_color_specified_serialize(const char *text, lxb_css_number_form_t form);

/* §13.6 "Hue Interpolation"'s four algorithms; §13.3 makes `shorter` the default. */
typedef enum {
    CSS_HUE_SHORTER = 0,
    CSS_HUE_LONGER,
    CSS_HUE_INCREASING,
    CSS_HUE_DECREASING
} CssHueInterpolation;

/* What a `<color-interpolation-method>` names: a space, and for a cylindrical one its hue algorithm. */
typedef struct {
    CssColorSpace space;
    CssHueInterpolation hue;
} CssColorInterpolationMethod;

/* CSS Color 4 §13.3 "Color Space for Interpolation"'s `<color-interpolation-method>`, exported because §13.3
   exports it for host syntaxes, over a run of component values (`in oklch`, `in oklch longer hue`). Answers
   how many it consumed (2 or 4), 0 for no match, because every caller meets the production inside a `||`.
   On a match `*out` is the method. The components are spans of the author's bytes, compared ASCII
   case-insensitively. */
unsigned css_color_interpolation_method_match(const char *const *w, const size_t *wl, unsigned n,
                                             CssColorInterpolationMethod *out);

#endif
