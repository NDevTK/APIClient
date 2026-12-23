/* filter-effects-1's filter functions as operations over premultiplied RGBA bytes: one resolved function, and the passes
 * that apply it to an image. The passes hold no state and rest nowhere; the walk that filters an image calls them a row or a
 * column at a time. */
#ifndef ENGINE_HOST_BROWSER_CORE_GRAPHICS_FILTER_EFFECT_H
#define ENGINE_HOST_BROWSER_CORE_GRAPHICS_FILTER_EFFECT_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "core/css/css_color.h"

typedef enum { FILTER_EFFECT_MATRIX, FILTER_EFFECT_BLUR, FILTER_EFFECT_SHADOW } FilterEffectKind;

/* Plain bytes, so a record holds a list of them. */
typedef struct {
    double   matrix[12];     /* MATRIX: red, green and blue out, each of red, green, blue and one, straight, in [0, 1] */
    double   opacity;        /* and what it multiplies alpha by */
    double   sigma;          /* BLUR and SHADOW: the standard deviation in pixels */
    double   dx, dy;         /* SHADOW */
    CssColor color;
    uint8_t  kind;           /* FilterEffectKind */
} FilterEffect;

/* filter-effects-1 §6.1 "Supported Filter Functions"' colour functions, by the matrices of §13 "Shorthands defined in terms
   of the filter element". `amount` is the function's computed argument, hue-rotate's in degrees. False for another name. */
bool filter_effect_color(const char *name, double amount, FilterEffect *out);

/* `n` pixels through a MATRIX, in place. */
void filter_effect_matrix_row(const FilterEffect *e, uint8_t *px, size_t n);

/* The convolution a blur of standard deviation `sigma` is, as Chrome 159 paints it: the three box blurs filter-effects-1 §9.14
   "Filter primitive feGaussianBlur" approximates a Gaussian with, but for a `canvas`'s below 2 pixels, a Gaussian. Answers the
   `*radius` + 1 weights of one half, which the caller frees with lexbor_free. */
float *filter_effect_blur_kernel(double sigma, bool canvas, int *radius);
/* Row or column `line` of the `width` by `height` pixels of `channels` bytes at `src`, convolved with a kernel's half and
   written to `dst`; a pixel outside is 0. */
void filter_effect_blur_line(uint8_t *dst, const uint8_t *src, int width, int height, int channels, const float *kernel,
                             int radius, bool vertical, int line);

#endif
