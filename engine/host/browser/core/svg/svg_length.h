/* The attribute values SVG 2's geometry is written in: an attribute's text, css-syntax-3's number, and SVG 2 §8.9
 * "Units"' lengths in user units. Read by the SVG painter (core/paint/svg_paint.c) and its paint servers
 * (core/paint/svg_paint_server.c), so a length means one thing in a shape and in the gradient that paints it. */
#ifndef ENGINE_HOST_BROWSER_CORE_SVG_SVG_LENGTH_H
#define ENGINE_HOST_BROWSER_CORE_SVG_SVG_LENGTH_H

#include <stdbool.h>

#include <lexbor/dom/interfaces/element.h>

/* Which basis a percentage takes: the viewport's width, its height, or its normalized diagonal. */
typedef enum { SVG_AXIS_X, SVG_AXIS_Y, SVG_AXIS_OTHER } SvgAxis;

/* The value of attribute `name` of `el`, NUL-terminated and OWNED, or NULL when absent. */
char *svg_attr(lxb_dom_element_t *el, const char *name);

/* Whether `c` is SVG 2's whitespace (§4.2 "Attribute syntax": space, tab, line feed, form feed, carriage return). */
bool svg_wsp(char c);

/* css-syntax-3's number at `*p` (sign, digits, fraction, exponent), advancing past it; false when there is none. */
bool svg_number(const char **p, double *out);

/* SVG 2 §8.9 "Units": `text` as a `<length-percentage> | <number>` in user units of `el`, a percentage of the
   viewport `vw` by `vh` by `axis`, a css-values-4 §10 math function among them. False for a value outside the
   grammar, which SVG 2 §4.2 "Attribute syntax" makes an error. */
bool svg_length(lxb_dom_element_t *el, const char *text, SvgAxis axis, double vw, double vh, double *out);

#endif /* ENGINE_HOST_BROWSER_CORE_SVG_SVG_LENGTH_H */
