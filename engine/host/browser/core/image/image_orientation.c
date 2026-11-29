/* An image's EXIF orientation. See image_orientation.h. */
#include "core/image/image_orientation.h"

#include "check.h"

bool image_orientation_is_valid(int o)
{
    return o >= IMAGE_ORIENTATION_TOP_LEFT && o <= IMAGE_ORIENTATION_LEFT_BOTTOM;
}

bool image_orientation_uses_width_as_height(ImageOrientation o)
{
    DCHECKF(image_orientation_is_valid((int)o), "an image orientation of %d, which no EXIF reader here answers",
            (int)o);
    return o >= IMAGE_ORIENTATION_LEFT_TOP;
}

void image_orientation_drawn_size(ImageOrientation o, uint32_t w, uint32_t h, uint32_t *dw, uint32_t *dh)
{
    bool swap = image_orientation_uses_width_as_height(o);

    *dw = swap ? h : w;
    *dh = swap ? w : h;
}

/* TransformFromDefault maps an encoded pixel's centre to a drawn one; each arm is its inverse. For 6, the
   transform (0, 1, -1, 0, drawn width, 0) draws encoded (sx, sy) at (h - 1 - sy, sx). */
void image_orientation_source_pixel(ImageOrientation o, uint32_t w, uint32_t h, uint32_t x, uint32_t y, uint32_t *sx,
                                    uint32_t *sy)
{
    uint32_t dw, dh;

    image_orientation_drawn_size(o, w, h, &dw, &dh);
    DCHECKF(x < dw && y < dh, "drawn pixel %u,%u was asked of a %ux%u drawn image", x, y, dw, dh);
    switch (o) {
    case IMAGE_ORIENTATION_TOP_LEFT: *sx = x; *sy = y; return;
    case IMAGE_ORIENTATION_TOP_RIGHT: *sx = w - 1 - x; *sy = y; return;
    case IMAGE_ORIENTATION_BOTTOM_RIGHT: *sx = w - 1 - x; *sy = h - 1 - y; return;
    case IMAGE_ORIENTATION_BOTTOM_LEFT: *sx = x; *sy = h - 1 - y; return;
    case IMAGE_ORIENTATION_LEFT_TOP: *sx = y; *sy = x; return;
    case IMAGE_ORIENTATION_RIGHT_TOP: *sx = y; *sy = h - 1 - x; return;
    case IMAGE_ORIENTATION_RIGHT_BOTTOM: *sx = w - 1 - y; *sy = h - 1 - x; return;
    case IMAGE_ORIENTATION_LEFT_BOTTOM: *sx = w - 1 - y; *sy = x; return;
    }
    DFAIL("an image orientation outside EXIF's eight reached the drawn-pixel mapping");
    *sx = x;
    *sy = y;
}
