/* One face's data, whatever its bytes came from: an installed face or a web font's. Blink's SimpleFontData, whose tables
 * and HarfBuzz font every reader of glyphs and metrics takes through the face's id. See font_data.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_FONTS_FONT_DATA_H
#define ENGINE_HOST_BROWSER_CORE_FONTS_FONT_DATA_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <harfbuzz/hb.h>

#include "core/fonts/open_type_metrics.h"

/* A compiled-in face (core/fonts/installed_font.h) by its own number, and above those the loaded ones, a web font's or one of the
   machine's. An id names one
   face for the process's life and is compared for equality only: which number a web face has depends on the order the
   process met them in, so it is neither stored in a path's state nor shown. */
typedef uint32_t FontId;
#define FONT_ID_NONE UINT32_MAX

bool font_data_is_installed(FontId f);
/* How Chrome draws a face that lacks what the element asks for (Blink's FontPlatformData synthetic_bold and
   synthetic_italic): thickened, slanted by a quarter of the height, or both. Neither moves an advance. */
typedef struct {
    bool bold, italic;
} FontSynthesis;
#define FONT_SYNTHETIC_SLANT 0.25

static inline bool font_synthesis_same(FontSynthesis a, FontSynthesis b) { return a.bold == b.bold && a.italic == b.italic; }

/* The face's OpenType tables, and its immutable HarfBuzz font at its default scale (unitsPerEm). */
const OpenTypeMetrics *font_data_metrics(FontId f);
hb_font_t *font_data_harfbuzz(FontId f);
/* The file of a face that has pictures of its glyphs ('sbix', 'CBDT'), and the face's place there; NULL for any other. */
const uint8_t *font_data_pictures(FontId f, size_t *len, unsigned *index);
/* What a message calls the face. */
const char *font_data_name(FontId f);

/* The face whose OpenType file has the SHA-256 `key`, hexadecimal, or FONT_ID_NONE. */
FontId font_data_web(const char *key);
/* The same, made from the file `sfnt[0, len)`, which it takes (lexbor_free), where there is none yet. FONT_ID_NONE where
   the file holds no face this engine can lay text out with. */
FontId font_data_web_add(const char *key, uint8_t *sfnt, size_t len);

/* The machine's font files, by the SHA-256 of their bytes: whether one is held, one more held with the bytes `sfnt[0, len)`,
   which it takes for the process's life, and a face of one, `index` its place in the file with, above the low 16 bits, one more
   than that of the variable font's named instance it is (fontconfig's FC_INDEX), 0 for none. FONT_ID_NONE as for a web font. */
bool font_data_file_is_held(const char *key);
void font_data_file_hold(const char *key, uint8_t *sfnt, size_t len);
FontId font_data_file_face(const char *key, uint32_t index);

/* The instance of the variable web face `f` at the design position `v[0, n)` (OpenType 'fvar'), a face of its own: of two
   values of one axis the later counts, a value is held to its axis's range, an axis not given is at its default, and one the
   face has not is ignored. `f` itself where the face has no axis, and at its default position. */
FontId font_data_instance(FontId f, const hb_variation_t *v, unsigned n);

/* `glyph`'s horizontal advance in the face, in design units. */
unsigned font_data_advance_width(FontId f, uint16_t glyph);

#endif
