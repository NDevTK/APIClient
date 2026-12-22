/* WOFF "WOFF File Format 1.0" to OpenType bytes, for core/fonts/font_container.h: each table a zlib stream or its own
 * bytes. */
#ifndef ENGINE_HOST_BROWSER_CORE_FONTS_WOFF_DECODER_H
#define ENGINE_HOST_BROWSER_CORE_FONTS_WOFF_DECODER_H

#include "core/fonts/font_container.h"

typedef struct WoffDecoder WoffDecoder;
WoffDecoder *woff_decoder_new(const uint8_t *v, size_t len);
void woff_decoder_free(WoffDecoder *d);
FontContainerStatus woff_decoder_step(WoffDecoder *d, size_t work);
uint8_t *woff_decoder_take(WoffDecoder *d, size_t *len);

#endif
