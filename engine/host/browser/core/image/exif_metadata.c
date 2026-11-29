/* The EXIF fields Chromium reads. See exif_metadata.h. */
#include "core/image/exif_metadata.h"

#include <string.h>

#include "check.h"

/* FFI.rs's MAX_EXIF_SIZE. */
#define EXIF_MAX_SIZE ((size_t)4 * 1024 * 1024)
#define EXIF_ENTRY_SIZE 12

enum {
    TAG_ORIENTATION = 0x0112,
    TAG_X_RESOLUTION = 0x011a,
    TAG_Y_RESOLUTION = 0x011b,
    TAG_RESOLUTION_UNIT = 0x0128,
    TAG_EXIF_IFD = 0x8769,
    TAG_PIXEL_X_DIMENSION = 0xa002,
    TAG_PIXEL_Y_DIMENSION = 0xa003
};

enum { TYPE_SHORT = 3, TYPE_LONG = 4, TYPE_RATIONAL = 5 };

typedef struct {
    const uint8_t *data;
    size_t n;
    bool big;
} ExifReader;

/* read_u16 and read_u32: false where the value does not lie within the data. */
static bool er_u16(const ExifReader *r, uint64_t off, uint16_t *v)
{
    const uint8_t *p;

    if (off > r->n || r->n - off < 2) return false;
    p = r->data + off;
    *v = r->big ? (uint16_t)(p[0] << 8 | p[1]) : (uint16_t)(p[1] << 8 | p[0]);
    return true;
}

static bool er_u32(const ExifReader *r, uint64_t off, uint32_t *v)
{
    const uint8_t *p;

    if (off > r->n || r->n - off < 4) return false;
    p = r->data + off;
    *v = r->big ? (uint32_t)p[0] << 24 | (uint32_t)p[1] << 16 | (uint32_t)p[2] << 8 | p[3]
                : (uint32_t)p[3] << 24 | (uint32_t)p[2] << 16 | (uint32_t)p[1] << 8 | p[0];
    return true;
}

/* An unsigned RATIONAL at `off`, numerator over denominator in f32, 0 for a zero denominator. */
static bool er_rational(const ExifReader *r, uint64_t off, float *v)
{
    uint32_t num, den;

    if (!er_u32(r, off, &num) || !er_u32(r, off + 4, &den)) return false;
    *v = den != 0 ? (float)num / (float)den : 0.0f;
    return true;
}

/* A PixelX/YDimension entry's value, SHORT or LONG, inline at `at`. */
static bool er_dimension(const ExifReader *r, uint16_t type, uint64_t at, uint32_t *v)
{
    uint16_t v16;

    if (type == TYPE_SHORT && er_u16(r, at, &v16)) {
        *v = v16;
        return true;
    }
    return type == TYPE_LONG && er_u32(r, at, v);
}

/* parse_ifd: the entries of the IFD at `off`, until one does not lie within the data. The root's first Exif IFD
   pointer is followed, once, which bounds the work by the two IFDs' entry counts. */
static void er_ifd(const ExifReader *r, uint64_t off, bool is_root, ExifMetadata *out)
{
    uint16_t count;
    bool followed_exif_ifd = false;

    if (!er_u16(r, off, &count)) return;
    for (uint32_t i = 0; i < count; i++) {
        uint64_t e = off + 2 + (uint64_t)i * EXIF_ENTRY_SIZE;
        uint16_t tag, type, v16;
        uint32_t cnt, val;

        if (!er_u16(r, e, &tag) || !er_u16(r, e + 2, &type) || !er_u32(r, e + 4, &cnt) || !er_u32(r, e + 8, &val))
            break;
        if (cnt != 1) continue;
        switch (tag) {
        case TAG_ORIENTATION:
            if (!out->has_origin && type == TYPE_SHORT && er_u16(r, e + 8, &v16) && v16 >= 1 && v16 <= 8) {
                out->has_origin = true;
                out->origin = v16;
            }
            break;
        case TAG_RESOLUTION_UNIT:
            if (!out->has_resolution_unit && type == TYPE_SHORT && er_u16(r, e + 8, &v16)) {
                out->has_resolution_unit = true;
                out->resolution_unit = v16;
            }
            break;
        case TAG_X_RESOLUTION:
            if (!out->has_x_resolution && type == TYPE_RATIONAL)
                out->has_x_resolution = er_rational(r, val, &out->x_resolution);
            break;
        case TAG_Y_RESOLUTION:
            if (!out->has_y_resolution && type == TYPE_RATIONAL)
                out->has_y_resolution = er_rational(r, val, &out->y_resolution);
            break;
        case TAG_PIXEL_X_DIMENSION:
            if (!out->has_pixel_x_dimension)
                out->has_pixel_x_dimension = er_dimension(r, type, e + 8, &out->pixel_x_dimension);
            break;
        case TAG_PIXEL_Y_DIMENSION:
            if (!out->has_pixel_y_dimension)
                out->has_pixel_y_dimension = er_dimension(r, type, e + 8, &out->pixel_y_dimension);
            break;
        case TAG_EXIF_IFD:
            if (is_root && !followed_exif_ifd && type == TYPE_LONG) {
                followed_exif_ifd = true;
                er_ifd(r, val, false, out);
            }
            break;
        default:
            break;
        }
    }
}

bool exif_metadata_parse(const uint8_t *data, size_t n, ExifMetadata *out)
{
    ExifReader r = { data, n, false };
    uint16_t magic;
    uint32_t ifd;

    DCHECK(out != NULL && (data != NULL || n == 0), "EXIF was parsed with no bytes or nowhere to put the fields");
    memset(out, 0, sizeof *out);
    if (n == 0 || n > EXIF_MAX_SIZE || n < 8) return false;
    if (memcmp(data, "MM", 2) == 0) r.big = true;
    else if (memcmp(data, "II", 2) != 0) return false;
    if (!er_u16(&r, 2, &magic) || magic != 0x002a || !er_u32(&r, 4, &ifd)) return false;
    er_ifd(&r, ifd, true, out);
    return true;
}
