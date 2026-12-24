/* The decodes of this process's images, Blink's ImageDecodingStore: one for each content and goal, whichever document, world or
 * element asks. A decode is a function of its bytes, so its answer is no flow's state. What is a path's is how much of it the path
 * has paid for, counted in steps, and each step is charged to every path that takes it, at the same price whether the decode is made
 * then or stood already. Nothing here is parked: RAM pressure drops what was not in use, and a decode asked for again is made again, in a
 * residency span as far as its path had paid. */
#ifndef ENGINE_HOST_BROWSER_CORE_IMAGE_IMAGE_DECODING_STORE_H
#define ENGINE_HOST_BROWSER_CORE_IMAGE_IMAGE_DECODING_STORE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "core/image/image_decoder.h"

/* An ended decode. The store's: valid until the running step rests. */
typedef struct {
    ImageDecodeStatus status;
    ImageHeader       header;   /* a width of 0 where none was read */
    const uint8_t    *rgba;     /* the first frame, width * height * 4 bytes, or NULL where it has none or was not asked for */
} ImageDecoding;

/* Where a walk that steps one decode found it, so that its next step compares no bytes: a re-derivable cache of the walk's, which is
   never copied, freed with free() and dropped where the walk turns to other bytes. */
typedef struct { uint64_t id; } ImageDecodingHint;

/* One rest unit of a path's decode of the first frame of `bytes[0 .. n)`, which it took `*steps` of: charged, and counted there. The
   decode once the path has paid for all of it, which it then asks for with image_decoding_of alone, and NULL before. `*hint` is
   NULL or what an earlier step over the same bytes left, and is written. */
const ImageDecoding *image_decoding_step(const uint8_t *bytes, size_t n, uint32_t *steps, ImageDecodingHint **hint);
/* The decode a path has paid for. */
const ImageDecoding *image_decoding_of(const uint8_t *bytes, size_t n);

typedef enum {
    IMAGE_HEADER_RESTS,          /* a rest unit was spent; step again */
    IMAGE_HEADER_SIZED,          /* the header decoded to the natural size, and `*hdr` is written */
    IMAGE_HEADER_NONE            /* MIME Sniffing §6.1 matched no decodable format, or the header does not decode */
} ImageHeaderAnswer;

/* The same of the header, which answers what css-images-3 §4.1 "Object-Sizing Terminology"'s natural width and height derive from,
   and which the store lets go once it is answered. */
ImageHeaderAnswer image_decoding_header_step(const uint8_t *bytes, size_t n, uint32_t *steps, ImageHeader *hdr);

/* Drops the decodes, or with `unused` those nobody asked for since the last such call, so that one on its way or painted at each
   frame is not begun again at each. Called where no step runs. */
void image_decoding_store_shed(bool unused);

#endif
