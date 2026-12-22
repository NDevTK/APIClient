/* css-fonts-4 §6.6 "Capitalization: the font-variant-caps property" over one face, Blink's OpenTypeCapsSupport and
 * SmallCapsIterator (Chromium 159.0.8154.112 third_party/blink/renderer/platform/fonts): the features the face has, and
 * for a face without them, the runs a synthesis draws as capitals at 0.7 of the font size, rounded to a whole pixel. */
#ifndef ENGINE_HOST_BROWSER_CORE_FONTS_SMALL_CAPS_H
#define ENGINE_HOST_BROWSER_CORE_FONTS_SMALL_CAPS_H

#include <stdbool.h>
#include <stdint.h>

#include <unicode/uscript.h>

#include "core/css/css_keyword.h"
#include "core/fonts/font_data.h"
#include "core/fonts/installed_font.h"

/* How one run of characters is shaped for a `font-variant-caps` value. A run ends where the next character's differs. */
typedef enum { SMALL_CAPS_KEEP_CASE = 0, SMALL_CAPS_TO_UPPER, SMALL_CAPS_TO_LOWER } SmallCapsCase;
typedef struct {
    CssKeyword feature;       /* the value whose features the face is asked for; `normal` for none */
    SmallCapsCase map;        /* the case its characters are mapped to before they are shaped */
    bool synthetic;           /* set at small_caps_font_size of the font size */
} SmallCapsRun;

/* The run a character of `face` and `script` is in under the computed `caps`, `synthesis` being
   `font-synthesis-small-caps: auto`. `has_upper` is whether the character changes when uppercased, or for a combining
   mark, whether the character before it does (small_caps_has_upper). */
SmallCapsRun small_caps_run(FontId face, UScriptCode script, CssKeyword caps, bool synthesis, bool has_upper);

/* Whether `cp`, whose predecessor answered `before`, changes when uppercased. */
bool small_caps_has_upper(uint32_t cp, bool before);

static inline bool small_caps_run_equal(SmallCapsRun a, SmallCapsRun b)
{
    return a.feature == b.feature && a.map == b.map && a.synthetic == b.synthetic;
}

/* The size a synthetic run of a `size` px font is set at. */
double small_caps_font_size(double size);

#endif
