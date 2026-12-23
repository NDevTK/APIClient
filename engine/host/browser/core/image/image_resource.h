/* One reply turned into an image's data: Blink's ImageResourceContent::CreateImage, which makes an SVGImage of a reply whose
 * supplied MIME type is image/svg+xml (MIME Sniffing §7 sniffs no XML type) and a BitmapImage of every other, by its bytes. A part
 * of the step machine that a request's processResponse is, whose struct holds it. */
#ifndef ENGINE_HOST_BROWSER_CORE_IMAGE_IMAGE_RESOURCE_H
#define ENGINE_HOST_BROWSER_CORE_IMAGE_IMAGE_RESOURCE_H

#include <stddef.h>

#include "quickjs.h"
#include "quickjs-step.h"

#include "core/image/image_decoder.h"
#include "core/image/image_size.h"
#include "core/loader/document_load.h"

typedef struct {
    JSValue       body;      /* the reply's body (owned), whose bytes the header decode borrows */
    size_t        revealed;  /* the header decode's coordinate */
    ImageDecoder *decoder;   /* the decode at `revealed`, a re-derivable cache (image_decoder_at) */
    bool          svg;
    JSValue       document;  /* the SVG document (owned), JS_UNDEFINED for a bitmap */
    DocumentLoad *load;      /* its load while the parse stands (owned) */
} ImageResourceLoad;

typedef enum {
    IMAGE_RESOURCE_RESTS,    /* a rest unit was spent; step again */
    IMAGE_RESOURCE_LOADED,   /* the reply is an image, of at least its natural size */
    IMAGE_RESOURCE_ERROR     /* it is none this engine reads */
} ImageResourceAnswer;

/* Begins over `reply`, the host's reply record or null for a network error, in the realm that asked for it. */
void image_resource_load_begin(JSContext *ctx, ImageResourceLoad *l, JSValueConst reply);

/* One rest unit. For LOADED, `*img` is the image's data (owned, core/image/bitmap_image.h's record) and `*hdr` its header, an
   SVG image's concrete size with no orientation. The load then holds nothing but its body. */
ImageResourceAnswer image_resource_load_step(JSContext *ctx, ImageResourceLoad *l, JSValueConst reply, JSValue *img,
                                             ImageHeader *hdr);

/* The load's part of its machine's visit, once it has begun. */
void image_resource_load_visit(JSContext *ctx, ImageResourceLoad *l, JSStepVisit *v);

/* `img`'s natural dimensions as it is drawn: a bitmap's in its drawn orientation, `respect` saying whether the element's
   `image-orientation` is `from-image`. */
ImageNaturalSize image_resource_natural_size(JSContext *ctx, JSValueConst img, bool respect);

#endif
