/* The fonts of the machine: css-fonts-4 §5's "available installed fonts", asked as Blink asks Skia's SkFontMgr on Linux for them.
 * Three questions, each answered with one face: what a family name gives at a style, what draws a character no named family has,
 * and what a face's own name gives.
 *
 * Two platforms answer. The machine's own is the zone's (host/fonts), asked through a store the host installs; the environment's
 * `font-table` names it by the hash of its fonts and their settings, so a visit's instances ask one and a recipe or a park
 * states the one it was made on. Without one stated the fonts are those compiled into this binary (installed_font.h), under the
 * answers a fontconfig over them alone gives: fixtures, corpora and any run with no table are laid out the same everywhere.
 *
 * An answer is a function of the question and the table, and is asked for once in a process. A table one of whose
 * fonts was changed during the visit answers so, and the questions from then on are the compiled-in fonts', which the environment
 * then states as its later reading of `font-table`. */
#ifndef ENGINE_HOST_BROWSER_CORE_FONTS_FONT_PLATFORM_H
#define ENGINE_HOST_BROWSER_CORE_FONTS_FONT_PLATFORM_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "core/fonts/font_data.h"

/* SkFontStyle: a CSS weight of 1 to 1000, a width of 1 (ultra-condensed) to 9 (ultra-expanded), and whether the face leans. */
typedef enum { FONT_SLANT_UPRIGHT = 0, FONT_SLANT_ITALIC, FONT_SLANT_OBLIQUE } FontSlant;
typedef struct {
    int weight, width;
    FontSlant slant;
} FontPlatformStyle;
#define FONT_WIDTH_NORMAL 5

typedef struct {
    FontId id;
    FontPlatformStyle style;   /* the platform's word for what the face is */
} FontPlatformFace;

/* The face of the family `name` nearest `want` (SkFontMgr::matchFamilyStyle), by the platform's aliases too; false where it has
   no such family. */
bool font_platform_match(const char *name, FontPlatformStyle want, FontPlatformFace *out);
/* The face that draws `cp` for content in `locale` ("" for none), whose families have none (gfx::GetFallbackFontForChar). */
bool font_platform_fallback(uint32_t cp, const char *locale, FontPlatformFace *out);
/* The face whose full or PostScript name is `name` (css-fonts-4 §4.3.3.1 "Local font fallback"). */
bool font_platform_unique(const char *name, FontId *out);
/* The family of the platform's user interface, §2.1.2's `system-ui`. Borrowed. */
const char *font_platform_system_family(void);

/* The machine's platform. `ask` answers the `n` bytes of a question with FONT_REPLY_BYTES of reply, whose first is a
   FontReply, and `read` the whole file a reply named by its key, `len` bytes into `to`. font_platform.c holds the two forms, which host/fonts reads and writes. */
typedef enum { FONT_REPLY_NONE = 0, FONT_REPLY_FACE, FONT_REPLY_GONE } FontReply;
#define FONT_KEY_BYTES 64
#define FONT_REPLY_BYTES (1 + FONT_KEY_BYTES + 8 + 4 * 4)
typedef struct {
    void (*ask)(const uint8_t *question, size_t n, uint8_t reply[FONT_REPLY_BYTES]);
    void (*read)(const uint8_t key[FONT_KEY_BYTES], uint8_t *to, size_t len);
} FontPlatformStore;
void font_platform_set_store(const FontPlatformStore *store);

#endif
