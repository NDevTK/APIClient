/* THE DESTINATION — an RGBA bitmap and one source-over composite. See raster_surface.h for why the components
   are non-premultiplied, why the clamp and the quantization belong here rather than to the cascade, and why
   the rounding is stated. */
#include <limits.h>
#include <math.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/graphics/raster_surface.h"
#include "core/graphics/rasterizer.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

void raster_surface_init(RasterSurface *s, int width, int height)
{
    raster_surface_init_at(s, 0, 0, width, height);
}

void raster_surface_init_at(RasterSurface *s, int x, int y, int width, int height)
{
    size_t bytes;

    /* A NEGATIVE DIMENSION IS THIS CODEBASE'S OWN CONVERSION AND NOT A PAGE'S NUMBER. HTML's `width` and
       `height` content attributes are `unsigned long`, so whatever a page writes arrives non-negative; an int
       below zero here is the conversion that produced it having gone wrong. */
    DCHECK(width >= 0 && height >= 0, "a raster surface with a negative dimension");
    DCHECKF(x <= INT_MAX - width && y <= INT_MAX - height,
            "a %dx%d surface at device (%d, %d) ends past an int's range", width, height, x, y);
    s->width = width;
    s->height = height;
    s->x = x;
    s->y = y;
    s->px = NULL;
    if (width <= 0 || height <= 0) return;
    CHECK((size_t)width <= SIZE_MAX / 4 / (size_t)height,
          "a raster surface is larger than an address can name");
    bytes = (size_t)width * (size_t)height * 4;
    /* §4.12.5.1.22 "Drawing model"'s "infinite transparent black bitmap" — all four components zero. */
    s->px = (uint8_t *)lexbor_calloc(bytes, 1);
    CHECK(s->px != NULL, "out of memory allocating a raster surface");
}

void raster_surface_free(RasterSurface *s)
{
    free(s->px);
    s->px = NULL;
    s->width = 0;
    s->height = 0;
    s->x = 0;
    s->y = 0;
}

/* TOTAL, AND NaN GOES TO ZERO RATHER THAN THROUGH. `!(v > 0)` rather than `v < 0` is what makes it total: a
   NaN compares false against everything, so the ordinary spelling would pass it to the multiply and store an
   undefined byte. A component is a cascade's number and may legitimately be out of gamut (raster_surface.h),
   so this is the answer and an assert is not. */
static double rs_clamp01(double v)
{
    if (!(v > 0.0)) return 0.0;
    if (v > 1.0) return 1.0;
    return v;
}

uint8_t raster_surface_quantize(double v)
{
    /* The conversion truncates, which rounds half up a number that is not negative. It is one instruction on every
       host, where floor() is a call out of the module on an x86-64 without SSE4.1, and this runs per component. */
    int q = (int)(rs_clamp01(v) * 255.0 + 0.5);

    DCHECKF(q >= 0 && q <= 255, "a component clamped to [0, 1] quantized to %d", q);
    return (uint8_t)q;
}

void raster_paint_init(RasterPaint *p, RasterSurface *s, double r, double g, double b, double a)
{
    DCHECK(s != NULL, "a paint with no surface under it composites into nothing");
    p->surface = s;
    p->r = r;
    p->g = g;
    p->b = b;
    p->a = a;
    p->spans = 0;
    p->pixels = 0;
}

void raster_paint_span(void *user, int y, int x, int len, double coverage)
{
    RasterPaint *p = (RasterPaint *)user;
    const RasterSurface *s;
    double sr, sg, sb, as;
    uint8_t *row;
    int i;

    DCHECK(p != NULL && p->surface != NULL, "a paint span with no surface under it");
    s = p->surface;
    /* WHAT THE FILL HANDED THIS SINK IS THIS CODEBASE'S OWN ARITHMETIC, so it is asserted rather than
       tolerated: a span outside the region it was given the region's dimensions for is core/graphics/
       rasterizer.c having got its clipping wrong, which is exactly the defect HTML §4.12.5.1.22 "Drawing
       model"'s "When compositing onto the output bitmap, pixels that would fall outside of the output bitmap
       must be discarded" is discharged by.
       THE BOUNDS ARE A `CHECK` AND THE COVERAGE IS A `DCHECK`, AND THE LINE BETWEEN THEM IS WHAT THE NEXT
       STATEMENT DOES. The loop below WRITES THROUGH `x` and `y` in release as well as in dev, so a guard on
       them that is compiled out leaves an out-of-bounds heap write with nothing in front of it — which is
       CLAUDE.md §`CHECK`'s data integrity, a thing production must not proceed past. A coverage out of range
       is a wrong PIXEL and not a wrong ADDRESS, so it stays where an assertion about this engine's own logic
       belongs. Neither operand is anybody's page input: a span is a number core/graphics/rasterizer.c
       computed from a region this codebase allocated. */
    CHECKF(y >= s->y && y - s->y < s->height && x >= s->x && len >= 1 && x - s->x <= s->width - len,
           "a span outside the surface it is being composited into — row %d, columns %d..%d of a %dx%d "
           "surface at (%d, %d)", y, x, x + len - 1, s->width, s->height, s->x, s->y);
    DCHECKF(coverage > 0.0 && coverage <= 1.0,
            "a span of coverage %g — a run of zero coverage is ink nothing downstream could tell from its "
            "absence and is not emitted, and a coverage above one is a fold that did not saturate", coverage);
    if (s->px == NULL) return;

    p->spans++;
    p->pixels += (size_t)len;

    /* SOURCE-OVER ON STRAIGHT ALPHA, which is §4.12.5.1.17 "Compositing"'s initial operator. With
       non-premultiplied components the output colour is the alpha-weighted mean of the two colours divided by
       the output alpha, and the division is what premultiplied storage would have avoided — see
       raster_surface.h for why this pays it. */
    sr = rs_clamp01(p->r);
    sg = rs_clamp01(p->g);
    sb = rs_clamp01(p->b);
    as = rs_clamp01(p->a) * coverage;
    if (as <= 0.0) return;      /* a fully transparent paint changes no byte, whatever the coverage */

    row = raster_surface_at(s, x, y);
    if (as == 1.0) {            /* nothing of the backdrop is kept, so every pixel is the source's own */
        const uint8_t px[4] = {raster_surface_quantize(sr), raster_surface_quantize(sg),
                               raster_surface_quantize(sb), 255};

        for (i = 0; i < len; i++) memcpy(row + (size_t)i * 4, px, 4);
        return;
    }
    for (i = 0; i < len; i++) {
        uint8_t *q = row + (size_t)i * 4;
        double ad = (double)q[3] / 255.0;
        double keep = ad * (1.0 - as);
        double ao = as + keep;

        if (ao <= 0.0) {
            q[0] = q[1] = q[2] = q[3] = 0;
            continue;
        }
        q[0] = raster_surface_quantize((sr * as + ((double)q[0] / 255.0) * keep) / ao);
        q[1] = raster_surface_quantize((sg * as + ((double)q[1] / 255.0) * keep) / ao);
        q[2] = raster_surface_quantize((sb * as + ((double)q[2] / 255.0) * keep) / ao);
        q[3] = raster_surface_quantize(ao);
    }
}

void raster_surface_composite(RasterSurface *dst, const RasterSurface *src, double alpha)
{
    int r, c;

    DCHECKF(dst != NULL && src != NULL, "a surface composite from or onto nothing");
    DCHECKF(src->width == 0 || src->height == 0 ||
            (src->x >= dst->x && src->y >= dst->y && src->x - dst->x <= dst->width - src->width &&
             src->y - dst->y <= dst->height - src->height),
            "a %dx%d surface at (%d, %d) was composited onto a %dx%d one at (%d, %d) that does not hold it; a "
            "layer's bounds are intersected with its target's", src->width, src->height, src->x, src->y,
            dst->width, dst->height, dst->x, dst->y);
    DCHECKF(alpha >= 0.0 && alpha <= 1.0, "a surface was composited at alpha %g", alpha);
    if (dst->px == NULL || src->px == NULL) return;
    for (r = 0; r < src->height; r++) {
        const uint8_t *p = src->px + (size_t)r * (size_t)src->width * 4;
        uint8_t *q = raster_surface_at(dst, src->x, src->y + r);

        for (c = 0; c < src->width; c++, p += 4, q += 4) {
            double as = ((double)p[3] / 255.0) * alpha, ad, keep, ao;

            if (as <= 0.0) continue;
            ad = (double)q[3] / 255.0;
            keep = ad * (1.0 - as);
            ao = as + keep;
            q[0] = raster_surface_quantize((((double)p[0] / 255.0) * as + ((double)q[0] / 255.0) * keep) / ao);
            q[1] = raster_surface_quantize((((double)p[1] / 255.0) * as + ((double)q[1] / 255.0) * keep) / ao);
            q[2] = raster_surface_quantize((((double)p[2] / 255.0) * as + ((double)q[2] / 255.0) * keep) / ao);
            q[3] = raster_surface_quantize(ao);
        }
    }
}

void raster_surface_combine_alpha(RasterSurface *dst, const RasterSurface *src, RasterAlphaOp op)
{
    DCHECKF(src->width == 0 || src->height == 0 ||
            (src->x >= dst->x && src->y >= dst->y && src->x + src->width <= dst->x + dst->width &&
             src->y + src->height <= dst->y + dst->height),
            "a %dx%d mask at (%d, %d) is not inside the %dx%d surface at (%d, %d) it is combined with", src->width, src->height,
            src->x, src->y, dst->width, dst->height, dst->x, dst->y);
    for (int r = 0; r < dst->height; r++) {
        uint8_t *q = dst->px + (size_t)r * (size_t)dst->width * 4 + 3;
        int y = dst->y + r - src->y;

        for (int c = 0; c < dst->width; c++, q += 4) {
            int x = dst->x + c - src->x;
            double b = *q / 255.0, a = 0.0;

            if (x >= 0 && x < src->width && y >= 0 && y < src->height)
                a = src->px[((size_t)y * (size_t)src->width + (size_t)x) * 4 + 3] / 255.0;
            switch (op) {
            case RASTER_ALPHA_ADD:       b = a + b - a * b; break;
            case RASTER_ALPHA_SUBTRACT:  b = a * (1.0 - b); break;
            case RASTER_ALPHA_INTERSECT: b = a * b; break;
            case RASTER_ALPHA_EXCLUDE:   b = a + b - 2.0 * a * b; break;
            }
            *q = raster_surface_quantize(b);
        }
    }
}

void raster_surface_luminance_to_alpha(RasterSurface *s)
{
    for (size_t i = 0, n = (size_t)s->width * (size_t)s->height; i < n; i++) {
        uint8_t *q = s->px + i * 4;

        q[3] = raster_surface_quantize((0.2126 * q[0] + 0.7152 * q[1] + 0.0722 * q[2]) / 255.0 * (q[3] / 255.0));
    }
}

void raster_surface_get(const RasterSurface *s, int x, int y, uint8_t rgba[4])
{
    DCHECKF(x >= s->x && x - s->x < s->width && y >= s->y && y - s->y < s->height,
            "a read outside a %dx%d surface at (%d, %d) of device (%d, %d) — a coordinate handed to this entry "
            "is an index this codebase composed", s->width, s->height, s->x, s->y, x, y);
    if (s->px == NULL) { rgba[0] = rgba[1] = rgba[2] = rgba[3] = 0; return; }
    memcpy(rgba, raster_surface_at(s, x, y), 4);
}

size_t raster_surface_bytes(const RasterSurface *s)
{
    size_t n = 0;

    /* THE DIMENSIONS ARE THIS CODEBASE'S OWN, on `raster_surface_init`'s argument above: HTML's `width` and
       `height` content attributes are `unsigned long`, so a negative here is a conversion that went wrong
       rather than a number a page wrote. */
    DCHECKF(s->width >= 0 && s->height >= 0,
            "a %dx%d surface was asked for its byte extent — a negative dimension is this codebase's own "
            "conversion and never a page's number", s->width, s->height);
    if (s->width > 0 && s->height > 0) {
        /* A DCHECK AND NOT A CHECK, WHICH IS THE WHOLE DIFFERENCE BETWEEN THIS LINE AND `raster_surface_init`'s.
           There the product is a page's dimensions arriving for the first time and the refusal is always
           fatal; here the surface already EXISTS, so init has refused every un-representable one and this
           asserts that this codebase's own logic held. The zero-area arm above is what keeps the divisor
           non-zero. */
        DCHECKF((size_t)s->width <= SIZE_MAX / 4 / (size_t)s->height,
                "a %dx%d surface holds more bytes than an address can name, which raster_surface_init refuses "
                "outright — so this operand was not allocated by it", s->width, s->height);
        n = (size_t)s->width * (size_t)s->height * 4;
    }
    /* THE TWO-SIDED HALF, and it is the reason this entry is not one multiply. The struct's own declaration
       says a zero-area surface holds NULL rather than an empty allocation; asserted from BOTH ends, an extent
       of zero and an absent `px` stop being two facts that may drift, and every reader of the run below may
       take this bound without a NULL test of its own. */
    DCHECKF((n == 0) == (s->px == NULL),
            "a %dx%d surface reports %zu byte(s) of pixels and %s — the extent and the allocation are one "
            "fact, so a bound this entry hands a reader would be a run over memory that is not there",
            s->width, s->height, n, s->px == NULL ? "holds none" : "holds an allocation");
    return n;
}

uint64_t raster_surface_checksum(const RasterSurface *s)
{
    uint64_t h = UINT64_C(14695981039346656037);   /* FNV-1a 64-bit offset basis */
    /* THE BOUND IS ASKED FOR AND NOT DERIVED, and the `s->px == NULL` return that opened this function is
       DELETED rather than kept in front of it: the extent's own assert makes a zero bound and an absent
       allocation the same state, so a loop that does not run is the whole of what the test was buying. */
    size_t n = raster_surface_bytes(s), i;

    for (i = 0; i < n; i++) {
        h ^= (uint64_t)s->px[i];
        h *= UINT64_C(1099511628211);              /* FNV-1a 64-bit prime */
    }
    return h;
}
