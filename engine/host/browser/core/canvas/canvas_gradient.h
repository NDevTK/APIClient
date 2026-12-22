/* HTML §4.12.5.1.10 "Fill and stroke styles"' CanvasGradient. The page's object holds an immutable value, which
 * addColorStop replaces, so an operation recorded for the bitmap keeps the stops the gradient had when it was painted. */
#ifndef ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_GRADIENT_H
#define ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_GRADIENT_H

#include <stdbool.h>

#include "quickjs.h"
#include "core/paint/svg_paint_server.h"

typedef enum { CANVAS_GRADIENT_LINEAR, CANVAS_GRADIENT_RADIAL, CANVAS_GRADIENT_CONIC } CanvasGradientKind;

/* Once per agent, and once per realm for the interface's prototype and object. */
void canvas_gradient_init(JSContext *ctx);
void canvas_gradient_install_realm(JSContext *ctx);
void canvas_gradient_free(JSRuntime *rt);

/* A gradient with no stops over the factory's arguments in their order. Owned. */
JSValue canvas_gradient_new(JSContext *ctx, CanvasGradientKind kind, const double args[6], JSValue inputs);
/* The unknowns a value was made from, as canvas_inputs.h's list. Owned. */
JSValue canvas_gradient_inputs(JSContext *ctx, JSValueConst value);
/* Whether `v` is a CanvasGradient, for the fill and stroke styles' union. */
bool canvas_gradient_is(JSValueConst v);
/* The value a CanvasGradient holds now. Owned. */
JSValue canvas_gradient_value(JSContext *ctx, JSValueConst gradient);
/* A value's record, borrowed, or NULL where the gradient paints transparent black: no stops, or §4.12.5.1.10's
   gradients whose end points or circles coincide. */
const SvgGradient *canvas_gradient_paint(JSValueConst value);
bool canvas_gradient_value_is(JSValueConst v);

#endif
