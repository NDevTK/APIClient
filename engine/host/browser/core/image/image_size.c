/* css-images-3 §4's sizing of an image. See image_size.h. */
#include "core/image/image_size.h"

#include <math.h>

#include "check.h"

ImageNaturalSize image_natural_size(double width, double height)
{
    ImageNaturalSize n = { true, true, width > 0.0 && height > 0.0, width, height, 0.0 };

    DCHECK(width >= 0.0 && height >= 0.0, "an image's natural dimension is negative");
    if (n.has_ratio) n.ratio = width / height;
    return n;
}

void image_constrain_size(const ImageNaturalSize *n, const double area[2], bool cover, double out[2])
{
    out[0] = area[0];
    out[1] = area[1];
    if (!n->has_ratio) return;
    out[0] = cover ? fmax(area[0], area[1] * n->ratio) : fmin(area[0], area[1] * n->ratio);
    out[1] = out[0] / n->ratio;
}

void image_concrete_size(const ImageNaturalSize *n, const bool has[2], const double spec[2], const double dflt[2],
                         double out[2])
{
    double own[2];
    bool given[2];
    int k;

    /* "If the specified size has no constraints": "If the object has a natural height or width, its size is resolved as if its
       natural dimensions were given as the specified size." */
    if (!has[0] && !has[1]) {
        if (!n->has_width && !n->has_height) {
            image_constrain_size(n, dflt, false, out);
            return;
        }
        given[0] = n->has_width;
        given[1] = n->has_height;
        own[0] = n->width;
        own[1] = n->height;
    } else {
        for (k = 0; k < 2; k++) {
            given[k] = has[k];
            own[k] = has[k] ? spec[k] : 0.0;
        }
    }
    if (given[0] && given[1]) {
        out[0] = own[0];
        out[1] = own[1];
        return;
    }
    /* "If the specified size is only a width or height (but not both)": the other by the natural ratio, else the natural
       dimension, else the default object size's. */
    k = given[0] ? 0 : 1;
    out[k] = own[k];
    if (n->has_ratio) out[1 - k] = k == 0 ? own[0] / n->ratio : own[1] * n->ratio;
    else if (k == 0 ? n->has_height : n->has_width) out[1 - k] = k == 0 ? n->height : n->width;
    else out[1 - k] = dflt[1 - k];
}
