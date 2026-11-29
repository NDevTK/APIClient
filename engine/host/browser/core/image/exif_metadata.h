/* The EXIF fields Chromium reads from an image, Skia's SkExif::Metadata as Chrome 155 parses it: the Rust parser
 * (Skia rust/exif/exif_parse.rs and FFI.rs at Chromium 155's Skia pin 29ed1e87), which Chromium selects unless
 * kForceSkExifCppParsing (content/common/skia_utils.cc), ported to C. The data is a TIFF stream, "MM" or "II": the
 * root IFD's entries and those of the one Exif IFD its first 0x8769 entry points to, each field taken from the
 * first entry of its tag whose type and count are the ones the field is read as. Every byte is input; an entry or
 * a value that does not lie within the data is skipped, never asserted on. */
/* Named residual. Not covered: the Apple MakerNote's HDR headroom (tag 0x927c), which Skia reads for an HDR gain
 * map. Next diff builds: the field, with the gain-map compositing that reads it. Absence shows as: an Apple HDR
 * photo drawn on an HDR output at its base image's brightness. */
#ifndef ENGINE_HOST_BROWSER_CORE_IMAGE_EXIF_METADATA_H
#define ENGINE_HOST_BROWSER_CORE_IMAGE_EXIF_METADATA_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/* rust_exif::ExifMetadata: each value is meaningful only beside its `has_` flag. */
typedef struct {
    bool has_origin;
    uint32_t origin;              /* Orientation 0x0112, 1 to 8 */
    bool has_resolution_unit;
    uint16_t resolution_unit;     /* ResolutionUnit 0x0128: 2 is inch, 3 centimetre */
    bool has_x_resolution, has_y_resolution;
    float x_resolution, y_resolution;   /* XResolution 0x011a and YResolution 0x011b, 0 for a zero denominator */
    bool has_pixel_x_dimension, has_pixel_y_dimension;
    uint32_t pixel_x_dimension, pixel_y_dimension;   /* PixelXDimension 0xa002 and PixelYDimension 0xa003 */
} ExifMetadata;

/* parse_exif over `data[0 .. n)`: false, with no field set, for data that is empty, over FFI.rs's 4 MiB, or
   whose TIFF header does not parse; true otherwise, with the fields found set. */
bool exif_metadata_parse(const uint8_t *data, size_t n, ExifMetadata *out);

#endif
