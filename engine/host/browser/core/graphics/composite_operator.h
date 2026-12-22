/* The operators of HTML §4.12.5.1.17 "Compositing"'s globalCompositeOperation: the Porter-Duff operators and blend
 * modes of compositing-1, over premultiplied RGBA bytes.
 *
 * The arithmetic is the one Chromium's raster pipeline does on eight-bit channels (measured in Chrome 159.0.8154.112
 * for every operator), so a page that reads its pixels back reads the bytes it would there. */
#ifndef ENGINE_HOST_BROWSER_CORE_GRAPHICS_COMPOSITE_OPERATOR_H
#define ENGINE_HOST_BROWSER_CORE_GRAPHICS_COMPOSITE_OPERATOR_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/* The operators in the order the standard lists them, with the keyword a page writes. */
#define COMPOSITE_OPERATORS(X)              \
    X(SOURCE_OVER, "source-over")           \
    X(SOURCE_IN, "source-in")               \
    X(SOURCE_OUT, "source-out")             \
    X(SOURCE_ATOP, "source-atop")           \
    X(DESTINATION_OVER, "destination-over") \
    X(DESTINATION_IN, "destination-in")     \
    X(DESTINATION_OUT, "destination-out")   \
    X(DESTINATION_ATOP, "destination-atop") \
    X(LIGHTER, "lighter")                   \
    X(COPY, "copy")                         \
    X(XOR, "xor")                           \
    X(MULTIPLY, "multiply")                 \
    X(SCREEN, "screen")                     \
    X(OVERLAY, "overlay")                   \
    X(DARKEN, "darken")                     \
    X(LIGHTEN, "lighten")                   \
    X(COLOR_DODGE, "color-dodge")           \
    X(COLOR_BURN, "color-burn")             \
    X(HARD_LIGHT, "hard-light")             \
    X(SOFT_LIGHT, "soft-light")             \
    X(DIFFERENCE, "difference")             \
    X(EXCLUSION, "exclusion")               \
    X(HUE, "hue")                           \
    X(SATURATION, "saturation")             \
    X(COLOR, "color")                       \
    X(LUMINOSITY, "luminosity")

#define COMPOSITE_OPERATOR_ID(id, name) COMPOSITE_##id,
typedef enum { COMPOSITE_OPERATORS(COMPOSITE_OPERATOR_ID) COMPOSITE_OPERATOR_COUNT } CompositeOperator;
#undef COMPOSITE_OPERATOR_ID

const char *composite_operator_name(CompositeOperator op);
/* The operator `name` (`len` bytes) spells, matched case-sensitively, or COMPOSITE_OPERATOR_COUNT for none. */
CompositeOperator composite_operator_of(const char *name, size_t len);

/* Whether the operator changes a pixel the source leaves transparent black, so that it is applied to the whole clipping
   region and not to the shape alone. */
bool composite_operator_is_unbounded(CompositeOperator op);

/* One source pixel: its premultiplied components in [0, 1], and the same quantized, which the operators defined
   over bytes read. */
typedef struct { float f[4]; uint8_t b[4]; } CompositeSource;
CompositeSource composite_source_of_color(double r, double g, double b, double a);   /* straight, in [0, 1] */
CompositeSource composite_source_of_bytes(const uint8_t premultiplied[4]);

/* `src` onto the premultiplied pixel at `dst`, of which the shape covers `coverage` (255 for all of it). */
void composite_pixel(CompositeOperator op, uint8_t *dst, const CompositeSource *src, uint8_t coverage);

/* The conversions between a bitmap's premultiplied bytes and the straight ones getImageData answers and
   putImageData takes. */
void composite_unpremultiply(uint8_t out[4], const uint8_t premultiplied[4]);
void composite_premultiply(uint8_t out[4], const uint8_t straight[4]);

#endif
