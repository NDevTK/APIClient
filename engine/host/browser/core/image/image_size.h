/* css-images-3 §4 "Sizing": an image's natural dimensions (§4.1 "Object-Sizing Terminology") and the concrete object
 * size §4.3 "Concrete Object Size Resolution" gives them. A bitmap has all three natural dimensions and a gradient none; an
 * SVG image can have any of them. */
#ifndef ENGINE_HOST_BROWSER_CORE_IMAGE_IMAGE_SIZE_H
#define ENGINE_HOST_BROWSER_CORE_IMAGE_IMAGE_SIZE_H

#include <stdbool.h>

typedef struct {
    bool   has_width, has_height, has_ratio;   /* a degenerate ratio is no ratio */
    double width, height;                      /* CSS pixels */
    double ratio;                              /* width over height */
} ImageNaturalSize;

/* The natural dimensions of an image that has both and their ratio. */
ImageNaturalSize image_natural_size(double width, double height);

/* §4.3.1 "Default Sizing Algorithm": the concrete size into `out` for the specified size `spec`, whose component `has[k]` says
   is a definite one, over the default object size `dflt`. */
void image_concrete_size(const ImageNaturalSize *n, const bool has[2], const double spec[2], const double dflt[2],
                         double out[2]);

/* §4.3.2 "Cover and Contain Constraint Sizing" against `area`: the area itself for an image with no ratio. */
void image_constrain_size(const ImageNaturalSize *n, const double area[2], bool cover, double out[2]);

#endif
