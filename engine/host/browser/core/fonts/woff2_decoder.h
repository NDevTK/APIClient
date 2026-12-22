/* WOFF2 "WOFF File Format 2.0" to OpenType bytes, for core/fonts/font_container.h: the Brotli stream of every table
 * (core/compression/brotli_decoder.h), then the reverse of §5's transforms of 'glyf', 'loca' and 'hmtx'. */
#ifndef ENGINE_HOST_BROWSER_CORE_FONTS_WOFF2_DECODER_H
#define ENGINE_HOST_BROWSER_CORE_FONTS_WOFF2_DECODER_H

#include "core/fonts/font_container.h"

typedef struct Woff2Decoder Woff2Decoder;
Woff2Decoder *woff2_decoder_new(const uint8_t *v, size_t len);
void woff2_decoder_free(Woff2Decoder *d);
FontContainerStatus woff2_decoder_step(Woff2Decoder *d, size_t work);
uint8_t *woff2_decoder_take(Woff2Decoder *d, size_t *len);

#endif
