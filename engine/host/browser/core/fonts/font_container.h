/* The font files a page loads, to the OpenType bytes in them (sfnt, "the file"), as Blink's WebFontDecoder reads them
 * whatever their `format()` or media type says: WOFF2 and WOFF 1.0 by their signature, and a bare OpenType, TrueType or
 * collection file as it stands.
 *
 * A decode rests: a step does a stated amount of work, and its state is private bytes over the borrowed file.
 * Named residual. Not covered: Chromium's OpenType Sanitizer, which refuses a font whose tables are malformed or missing.
 * Next diff builds: its required tables and per-table checks as measured in Chrome. Absence shows as: a damaged font drawn
 * here where Chrome draws the fallback. */
#ifndef ENGINE_HOST_BROWSER_CORE_FONTS_FONT_CONTAINER_H
#define ENGINE_HOST_BROWSER_CORE_FONTS_FONT_CONTAINER_H

#include <stddef.h>
#include <stdint.h>

typedef struct FontContainer FontContainer;
typedef enum { FONT_CONTAINER_DECODING = 0, FONT_CONTAINER_DECODED, FONT_CONTAINER_INVALID } FontContainerStatus;

/* A decode of the file `v[0, len)`, borrowed until it is freed. */
FontContainer *font_container_new(const uint8_t *v, size_t len);
void font_container_free(FontContainer *c);
/* Decodes on for about `work` bytes. The answer after the first that is not FONT_CONTAINER_DECODING stays. */
FontContainerStatus font_container_step(FontContainer *c, size_t work);
/* The OpenType bytes of a decoded file, `*len` of them, handed to the caller (lexbor_free). Once. */
uint8_t *font_container_take(FontContainer *c, size_t *len);

#endif
