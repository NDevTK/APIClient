/* HTML §4.12.5.1.10 "Fill and stroke styles"' CanvasPattern: an image's pixels, its repetition and the pattern's own
 * transformation matrix. The page's object holds an immutable value, which setTransform replaces, as a CanvasGradient's
 * does. */
#ifndef ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_PATTERN_H
#define ENGINE_HOST_BROWSER_CORE_CANVAS_CANVAS_PATTERN_H

#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"
#include "core/canvas/canvas_image_source.h"

typedef struct {
    JSValue pixels;           /* owned */
    JSValue inputs;           /* canvas_inputs.h's list; owned */
    double  image[6];         /* the pixels' space into the pattern's */
    double  m[6];             /* setTransform's matrix */
    int32_t width, height;
    uint8_t straight, clean, repeat_x, repeat_y;
} CanvasPatternValue;

/* Once per agent, and once per realm for the interface's prototype and object. */
void canvas_pattern_init(JSContext *ctx);
void canvas_pattern_install_realm(JSContext *ctx);
void canvas_pattern_free(JSRuntime *rt);

/* A pattern of `image`, whose pixels and inputs are taken. Owned. */
JSValue canvas_pattern_new(JSContext *ctx, CanvasImage *image, bool repeat_x, bool repeat_y);
bool canvas_pattern_is(JSValueConst v);
/* The value a CanvasPattern holds now (owned), and a value's record (borrowed), NULL for something else. */
JSValue canvas_pattern_value(JSContext *ctx, JSValueConst pattern);
const CanvasPatternValue *canvas_pattern_value_of(JSValueConst value);

#endif
