/* SVG 2's geometry of an element in its user coordinate system: its attributes in user units (§8.9 "Units"), a
 * basic shape's or path's equivalent path (§9 "Paths", §10 "Basic Shapes"), §8.6's viewBox, the nearest SVG
 * viewport's size, and css-transforms-1 §5 "Transform reference box:
 * the transform-box property"'s reference box for an SVG element without associated CSS layout box. Read by the
 * painter (core/paint/svg_paint.c) and by the transform (core/css/css_transform_matrix.c), so a shape has one
 * geometry in both. Blink's LayoutSVGShape, SVGViewportResolver and TransformHelper::ComputeReferenceBox. */
/* Named residual. Not covered: §8.10's stroke bounding box of a stroked element and the viewport of an element inside a
 * `symbol`, each refused by name; and §7 "Geometry Properties"' `x`, `y`, `cx`, `cy`, `r`, `rx` and `ry` in a style sheet, the
 * attributes alone being read. Next diff builds: the stroke bounding box. How its absence would show: a page aborting at the
 * refusal of a stroked element whose transform-box is stroke-box or border-box. */
#ifndef ENGINE_HOST_BROWSER_CORE_SVG_SVG_GEOMETRY_H
#define ENGINE_HOST_BROWSER_CORE_SVG_SVG_GEOMETRY_H

#include <stdbool.h>

#include <lexbor/dom/interfaces/element.h>

#include "core/graphics/raster_path.h"
#include "core/svg/svg_length.h"
#include "core/svg/svg_matrix.h"

/* Whether `el`'s local name is `name`. */
bool svg_geometry_name_is(lxb_dom_element_t *el, const char *name);

/* The geometry attribute `name` of `el` in user units against a viewport of `vw` by `vh`, or `dflt` when absent or
   in error (SVG 2 §4.2: an attribute in error takes its initial value). */
double svg_geometry_length(lxb_dom_element_t *el, const char *name, SvgAxis axis, double vw, double vh, double dflt);

/* `width` or `height` of an element §6.6 gives them as presentation attributes on: the computed property, its
   `auto` answered by `dflt_pct` percent of the viewport. */
double svg_geometry_size(lxb_dom_element_t *el, const char *name, double vw, double vh, double dflt_pct);

/* SVG 2 §8.6 "The ‘viewBox’ attribute" of `el` into `vb` (min-x, min-y, width, height); false when absent or in
   error. */
bool svg_geometry_viewbox(lxb_dom_element_t *el, double vb[4]);

/* SVG 2 §8.2 "Computing the equivalent transform of an SVG viewport" for an element at (ex, ey) of size ew × eh
   with `vb`, under its preserveAspectRatio (§8.7: `none | x(Min|Mid|Max)Y(Min|Mid|Max)` and `meet | slice`,
   default `xMidYMid meet`; a value in error is the default). */
SvgMatrix svg_geometry_viewport_transform(lxb_dom_element_t *el, double ex, double ey, double ew, double eh,
                                          const double vb[4]);

/* Whether SVG element `el` is one of SVG 2 §3.2.1's renderable elements (no other element is rendered), and whether
   it is one of §9's and §10's shapes. */
bool svg_geometry_renderable(lxb_dom_element_t *el);
bool svg_geometry_is_shape(lxb_dom_element_t *el);

/* The path data `d` (SVG 2 §9.3) appended to `p`, an arc as cubics, up to its first error. */
void svg_geometry_path_data(const char *d, RasterPath *p);

/* Shape `el`'s equivalent path into `p`, in its user units against a viewport of `vw` by `vh`. False when the
   shape is not rendered (a zero or negative size, or no path data). */
bool svg_geometry_equivalent_path(lxb_dom_element_t *el, double vw, double vh, RasterPath *p);

/* The size, in user units, of the nearest SVG viewport of `el` (SVG 2 §8.9's percentage basis), from its
   ancestors: an outermost `svg`'s content box, a nested one's `width` and `height`, either's viewBox where it
   has one. */
void svg_geometry_viewport_size(lxb_dom_element_t *el, double *vw, double *vh);

/* css-transforms-1 §5's reference box of SVG element `el` without associated CSS layout box, under a viewport of
   `vw` by `vh`, into `box` (x, y, width, height in its user units). */
void svg_geometry_reference_box(lxb_dom_element_t *el, double vw, double vh, double box[4]);

/* Whether what that box reads under `el`'s own viewport can be read now, under a resting drive: the styles of
   `el`, of its nested viewports and, for a box other than the view box, of its SVG descendants, and the
   outermost svg's content box. False is "not yet", the question suspended for the caller's drive. */
bool svg_geometry_reference_box_ask(lxb_dom_element_t *el);

#endif /* ENGINE_HOST_BROWSER_CORE_SVG_SVG_GEOMETRY_H */
