/* css-shapes-1 §3 "Basic Shapes"' `<basic-shape>` grammar (§3.1 "Supported Shapes" and §3.1.1 "The shape()
 * Function"), and css-masking-1 §5.1 "Clipping Shape: the clip-path property"'s `<clip-source> | [
 * <basic-shape> || <geometry-box> ] | none` over it. */

#ifndef ENGINE_HOST_BROWSER_CORE_CSS_CSS_BASIC_SHAPE_H
#define ENGINE_HOST_BROWSER_CORE_CSS_CSS_BASIC_SHAPE_H

#include <stdbool.h>
#include <stddef.h>

#include <lexbor/dom/interfaces/element.h>

#include "core/graphics/raster_path.h"

/* Whether `text` (its first `n` bytes) is one `<basic-shape>` function. */
bool css_basic_shape_is(const char *text, size_t n);

/* `value` against clip-path's grammar: the specified value with one space between components, or NULL for a
   value outside it (page input, so the declaration is dropped). OWNED. */
char *css_clip_path_specified(const char *value);

/* The computed value of `specified`, which css_clip_path_specified answered, on `el`: css-shapes-1 §3.2 "Computed Values of Basic
   Shapes" (lengths absolute, a position as two offsets from the top left, rect() and xywh() as inset()) in §3.3 "Serialization of
   Basic Shapes"' shortest form, with no border-box beside it. OWNED.
   Named residual. Not covered: path()'s string and shape(), which stand as specified, and a <url> made absolute. Next diff builds:
   §3.3's path data. Absence shows as: `clip-path: path("M0 0L1 1")` reading back with no space where Chrome writes them. */
char *css_clip_path_computed(lxb_dom_element_t *el, const char *specified);

/* A basic shape in the coordinates its reference box is given in: a rectangle with elliptical corners (`rect` x, y, width and
   height, `radii` each corner's horizontal and vertical radius from the top left clockwise) or, where `is_path`, `path`, which
   the caller frees. */
typedef struct {
    bool       is_path, evenodd;
    double     rect[4], radii[4][2];
    RasterPath path;
} CssBasicShapeUsed;

/* css-shapes-1 §3.1's used shape of the `<basic-shape>` `text` (`n` bytes, a value css_basic_shape_is admits) declared on `el`,
   against reference box `box` (x, y, width, height). False for a shape this engine does not build.
   Named residual. Not covered: shape(), a polygon()'s `round`, and an escape in path()'s string. Next diff builds: shape()'s
   commands onto the path. Absence shows as: a box under `clip-path: shape()` drawn whole, which a run reports as a gap. */
bool css_basic_shape_used(lxb_dom_element_t *el, const char *text, size_t n, const double box[4], CssBasicShapeUsed *out);

/* The parts of a computed `clip-path`, borrowed from it: its basic shape (NULL for none) and its `<geometry-box>` keyword (NULL
   for none); `url` for a reference to a `clipPath` element. */
typedef struct {
    const char *shape, *box;
    size_t      shape_n, box_n;
    bool        url;
} CssClipPathParts;
void css_clip_path_parts(const char *computed, CssClipPathParts *out);

#endif
