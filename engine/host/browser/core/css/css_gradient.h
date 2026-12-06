/* css-images-4 §3 "Gradients": the six notations' grammar, their computed value and its serialization, and
 * the used gradient line a painter draws (§3.1 to §3.5).
 *
 * Three stages, because each has a different caller. The syntax is read with no element, since css_image.c
 * validates `<image>` at declaration time. The computed value resolves colours and lengths against an element
 * (css-images-3 §2: "the specified value with any <url>s, <color>s, and <length>s computed") and serializes as
 * Chrome 155 does (paint3-chrome/gradient-computed-chrome155.txt, paint4-chrome/grad2-chrome155.txt). The used
 * value resolves the gradient line and the stops' positions against a gradient box. */
#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_GRADIENT_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_GRADIENT_H
#include <stdbool.h>
#include <stddef.h>

#include "core/css/css_color.h"
#include "core/css/css_color_interpolation.h"
#include "core/css/css_length.h"
#include "core/css/css_position_value.h"

typedef enum { CSS_GRADIENT_LINEAR = 0, CSS_GRADIENT_RADIAL, CSS_GRADIENT_CONIC } CssGradientType;

/* §3.1's `to <side-or-corner>` per axis. */
typedef enum { CSS_GRADIENT_SIDE_NONE = 0, CSS_GRADIENT_SIDE_START, CSS_GRADIENT_SIDE_END } CssGradientSide;

/* css-images-3 §3.2.1's `<radial-shape>`, NONE where the author omitted it. */
typedef enum { CSS_GRADIENT_SHAPE_NONE = 0, CSS_GRADIENT_SHAPE_CIRCLE, CSS_GRADIENT_SHAPE_ELLIPSE } CssGradientShape;

/* css-images-3 §3.2.1's `<radial-extent>`, NONE where the size is explicit or omitted. */
typedef enum {
    CSS_GRADIENT_EXTENT_NONE = 0,
    CSS_GRADIENT_EXTENT_CLOSEST_SIDE,
    CSS_GRADIENT_EXTENT_CLOSEST_CORNER,
    CSS_GRADIENT_EXTENT_FARTHEST_SIDE,
    CSS_GRADIENT_EXTENT_FARTHEST_CORNER
} CssGradientExtent;

/* A span of the author's bytes; `n` 0 is absent. */
typedef struct {
    const char *p;
    size_t n;
} CssGradientSpan;

/* One entry of §3.5.1's stop list with a double-position stop already split into two stops ("equivalent to
   specifying two color stops with the same color, one for each position"): a stop has a colour, a transition
   hint has none. */
typedef struct {
    CssGradientSpan color;
    CssGradientSpan pos;
} CssGradientStopSyntax;

/* A gradient as written. Spans borrow the parsed text; `stops` is owned. */
typedef struct {
    CssGradientType type;
    bool repeating;
    CssGradientSpan angle;                  /* linear `<angle> | <zero>`, or conic `from` */
    CssGradientSide to_h, to_v;             /* linear `to`: START is left/top, END right/bottom */
    CssGradientShape shape;
    CssGradientExtent extent;
    CssGradientSpan size[2];                /* explicit radial size: one for a circle, two for an ellipse */
    bool has_at;
    CssGradientSpan at;                     /* css-values-4 §8.3's `<position>` after `at` */
    bool has_method;
    CssColorInterpolationMethod method;
    CssGradientStopSyntax *stops;
    size_t nstops;
} CssGradientSyntax;

/* Parses one component value as a `<gradient>`. False, with nothing owned, for a value that is not one: a
   non-gradient function name, or arguments outside the notation's production. */
bool css_gradient_parse(const char *text, size_t len, CssGradientSyntax *out);
void css_gradient_syntax_free(CssGradientSyntax *g);

/* A computed stop position: a `<length-percentage>`, or for a conic gradient an angle in degrees or a
   percentage. */
typedef struct {
    bool present;
    CssLength len;              /* linear and radial */
    bool is_pct;                /* conic: `pct` holds the percentage, else `deg` the angle */
    double deg, pct;
} CssGradientPosition;

typedef struct {
    bool hint;
    CssColor color;             /* a stop's computed colour; unused for a hint */
    bool srgb_interpolating;    /* css-color-4 §13.3: a legacy sRGB colour or currentcolor */
    CssGradientPosition pos;
} CssGradientStop;

/* A computed gradient. Angles are degrees; lengths are absolute or percentages; `at` is two computed
   `<length-percentage>`s, horizontal first. */
typedef struct {
    CssGradientType type;
    bool repeating;
    bool has_angle;
    double angle_deg;
    CssGradientSide to_h, to_v;
    CssGradientShape shape;
    CssGradientExtent extent;
    unsigned nsize;
    CssLength size[2];
    bool has_at;
    CssLength at[2];
    bool has_method;
    CssColorInterpolationMethod method;
    CssGradientStop *stops;
    size_t nstops;
} CssGradient;

/* What a computed value is resolved against: the element's realm and font for lengths, its used `color` for
   currentcolor (css-color-4 §6.4), and its colour scheme for system colours and light-dark(). */
typedef struct {
    JSContext *realm;
    const CssFontMetrics *font;
    const CssColor *current;
    CssColorScheme scheme;
} CssGradientContext;

/* The computed value of the gradient `g`. False where a colour or length the grammar admitted does not resolve
   (a var()-substituted value reaches here unvalidated); nothing is owned then. */
bool css_gradient_compute(const CssGradientSyntax *g, const CssGradientContext *ctx, CssGradient *out);
void css_gradient_free(CssGradient *g);

/* The computed value as Chrome 155's getComputedStyle writes it. OWNED. */
char *css_gradient_serialize(const CssGradient *g);

/* The interpolation method a gradient line is coloured in: the author's, else §3.5.2's default, which
   css-color-4 §13.3 makes gamma-encoded sRGB when every stop is sRGB-interpolating and Oklab otherwise. */
CssColorInterpolationMethod css_gradient_interpolation_method(const CssGradient *g);

/* ---- the used value ---- */

/* A stop or a transition hint at its used position on the gradient line, after §3.5.3's fixup. Positions are in
   the line's own unit: CSS pixels from the starting point for a linear gradient, from the centre along the ray
   for a radial one, and degrees from the `from` angle for a conic one. */
typedef struct {
    bool hint;
    double pos;
    CssColor color;
} CssGradientUsedStop;

/* A gradient drawn into a gradient box of `w` by `h` CSS pixels whose origin is its top-left corner: the
   gradient line (§3.1.1, §3.2.2, §3.3.2), the stops, the interpolation method and, for each pair of adjacent
   stops, its prepared interpolation. `pair[i]` joins the i-th and (i+1)-th stops that are not hints. */
typedef struct {
    CssGradientType type;
    bool repeating;
    double x0, y0;          /* linear: the starting point; radial and conic: the centre */
    double ux, uy;          /* linear: the unit direction of the gradient line */
    double rx, ry;          /* radial: the ending shape's radii */
    double from_deg;        /* conic: the rotation */
    double first, period;   /* repeating: the first stop's position and the distance to the last */
    CssColorInterpolationMethod method;
    CssGradientUsedStop *stops;
    size_t nstops;
    CssColorInterpolation *pair;
    size_t npairs;
} CssGradientUsed;

/* Resolves `g` against a `w` by `h` gradient box. `out` owns its stops until css_gradient_used_free. */
void css_gradient_used(const CssGradient *g, double w, double h, CssGradientUsed *out);
void css_gradient_used_free(CssGradientUsed *u);

/* The line coordinate of the gradient-box point (x, y): §3.1.1's perpendicular projection, §3.2.2's ellipse
   through the point (§3.2.3's degenerate shapes included, so it may be +inf), or §3.3.2's ray angle. */
double css_gradient_used_line_position(const CssGradientUsed *u, double x, double y);

/* §3.5.2 "Coloring the Gradient Line" at line coordinate `t`, repeated by §3.4 where the gradient repeats: in
   the interpolation space, then converted to sRGB (core/paint/display_list.h's ink). */
CssColor css_gradient_used_color_at(const CssGradientUsed *u, double t);

#endif
