/* css-images-3 §4.5 "Sizing Objects: the object-fit property". See object_fit.h. */
#include "core/layout/object_fit.h"

#include <stdbool.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_keyword.h"
#include "core/layout/replaced_element.h"

/* §4.3.2 "Cover and Contain Constraint Sizing" against the constraint rectangle `bw` x `bh`: the largest
   (contain) or smallest (cover) rectangle with the natural aspect ratio, or the rectangle itself without one. */
static void of_constrain(const ReplacedElement *r, CssPx bw, CssPx bh, bool cover, CssPx *w, CssPx *h)
{
    CssPx at_height;

    if (!r->has_ratio) {
        *w = bw;
        *h = bh;
        return;
    }
    at_height = css_px_scale(bh, r->ratio);
    *w = cover ? css_px_max(bw, at_height) : css_px_min(bw, at_height);
    *h = css_px_scale(*w, 1.0 / r->ratio);
}

/* §4.3.1 "Default Sizing Algorithm" with no specified size and the default object size `bw` x `bh`, which is
   §4.5's `none`. */
static void of_default_sizing(const ReplacedElement *r, CssPx bw, CssPx bh, CssPx *w, CssPx *h)
{
    /* "If the object has a natural height or width, its size is resolved as if its natural dimensions were
       given as the specified size." */
    if (r->has_width && r->has_height) {
        *w = r->width;
        *h = r->height;
    } else if (r->has_width) {
        *w = r->width;
        *h = r->has_ratio ? css_px_scale(r->width, 1.0 / r->ratio) : bh;
    } else if (r->has_height) {
        *h = r->height;
        *w = r->has_ratio ? css_px_scale(r->height, r->ratio) : bw;
    } else {
        /* "Otherwise, its size is resolved as a contain constraint against the default object size." */
        of_constrain(r, bw, bh, false, w, h);
    }
}

void object_fit_rect(lxb_dom_element_t *el, const CssPx box[4], CssPx own_w, CssPx own_h, CssPx out[4])
{
    ReplacedElement r = replaced_element_content_of(el);
    CssKeyword fit = css_computed_keyword(el, "object-fit");
    CssPx w, h;

    DCHECK(r.replaced, "css-images-3 §4.5's object rectangle was asked of an element HTML §15.4 does not make a "
                       "replaced element, whose content box holds boxes rather than an object");
    switch (fit) {
    case CSS_KEYWORD_FILL:
        w = box[2];
        h = box[3];
        break;
    case CSS_KEYWORD_CONTAIN:
    case CSS_KEYWORD_COVER:
        of_constrain(&r, box[2], box[3], fit == CSS_KEYWORD_COVER, &w, &h);
        break;
    case CSS_KEYWORD_NONE:
        of_default_sizing(&r, box[2], box[3], &w, &h);
        break;
    case CSS_KEYWORD_SCALE_DOWN:
        /* "Size the content as if none or contain were specified, whichever would result in a smaller concrete
           object size", with Chrome 155's `none` arm at the object's own size (object_fit.h). Both arms keep
           the natural aspect ratio, so the smaller is the one of smaller width. */
        of_constrain(&r, box[2], box[3], false, &w, &h);
        if (r.has_ratio) {
            w = css_px_min(w, own_w);
            h = css_px_scale(w, 1.0 / r.ratio);
        } else if (own_w.px < w.px) {
            /* Without a ratio there is no common shape, so the arms are told apart by width, as Blink does. */
            w = own_w;
            h = own_h;
        }
        break;
    default:
        DFAILF("object-fit computed %d, a keyword outside css-images-3 §4.5's set that css_keyword.c admits",
               (int)fit);
        w = box[2];
        h = box[3];
        break;
    }
    /* §4.6: the object is placed in the content box by `object-position`, at its initial `50% 50%`.
       Named residual. Not covered: a declared `object-position`. Next diff builds: the property (`<position>`,
       computed as for background-position) and its offsets here, (box - object) times each percentage plus each
       length. How its absence would show: an object with a declared object-position painted centred. */
    out[0] = css_px_add(box[0], css_px_scale(css_px_sub(box[2], w), 0.5));
    out[1] = css_px_add(box[1], css_px_scale(css_px_sub(box[3], h), 0.5));
    out[2] = w;
    out[3] = h;
}
