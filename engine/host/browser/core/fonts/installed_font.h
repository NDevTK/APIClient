/* css-fonts-4 §5 "Font Matching Algorithm"'s installed fonts — "The set of installed fonts available to the
 * Font Matching Algorithm is explicitly undefined", so it is this user agent's to state, and it is the faces
 * below, embedded by core/fonts/installed_font_data.c. Nothing is read from the host's font directory:
 * core/css/font_metrics.h states why. Which family name, generic family and alias each face answers, and which
 * Noto Sans CJK region a character falls back to, is core/fonts/font_matching.c's; this component owns only the
 * faces and their parsed tables.
 *
 * X(id, family, full, fact, bytes, index): `family` is the face's own family name (core/fonts/font_matching.c
 * matches it by css-fonts-4 §5.1 "Localized name matching"), `full` its full name (the input face's 'name' ID 4,
 * which the subsets drop; css-fonts-4 §4.3.3.1's `local()` matches it), `fact` the suffix of the face's
 * environment facts (core/frame/viewport.c), `bytes` the embedded file and `index` the face's position in it (a
 * font collection's TTCHeader order; 0 for a single font). A family's faces differ by the weight and slant they
 * state in 'OS/2'. */
#ifndef ENGINE_HOST_BROWSER_CORE_FONTS_INSTALLED_FONT_H
#define ENGINE_HOST_BROWSER_CORE_FONTS_INSTALLED_FONT_H

#include <stdbool.h>

#include "core/fonts/open_type_metrics.h"

#define INSTALLED_FONT_LIST(X)                                                                                        \
    X(LIBERATION_SERIF, "Liberation Serif", "Liberation Serif", "liberationSerif", LIBERATION_SERIF_SFNT, 0)          \
    X(LIBERATION_SANS, "Liberation Sans", "Liberation Sans", "liberationSans", LIBERATION_SANS_SFNT, 0)               \
    X(DEJAVU_SANS_MONO, "DejaVu Sans Mono", "DejaVu Sans Mono", "dejaVuSansMono", DEJAVU_SANS_MONO_SFNT, 0)           \
    X(DEJAVU_SANS, "DejaVu Sans", "DejaVu Sans", "dejaVuSans", DEJAVU_SANS_SFNT, 0)                                   \
    X(NOTO_SANS_CJK_JP, "Noto Sans CJK JP", "Noto Sans CJK JP", "notoSansCjkJp", NOTO_SANS_CJK_SFNT, 0)               \
    X(NOTO_SANS_CJK_KR, "Noto Sans CJK KR", "Noto Sans CJK KR", "notoSansCjkKr", NOTO_SANS_CJK_SFNT, 1)               \
    X(NOTO_SANS_CJK_SC, "Noto Sans CJK SC", "Noto Sans CJK SC", "notoSansCjkSc", NOTO_SANS_CJK_SFNT, 2)               \
    X(NOTO_SANS_CJK_TC, "Noto Sans CJK TC", "Noto Sans CJK TC", "notoSansCjkTc", NOTO_SANS_CJK_SFNT, 3)               \
    X(NOTO_SANS_CJK_HK, "Noto Sans CJK HK", "Noto Sans CJK HK", "notoSansCjkHk", NOTO_SANS_CJK_SFNT, 4)               \
    X(NOTO_SANS_MONO_CJK_JP, "Noto Sans Mono CJK JP", "Noto Sans Mono CJK JP", "notoSansMonoCjkJp",                   \
      NOTO_SANS_CJK_SFNT, 5)                                                                                          \
    X(NOTO_SANS_MONO_CJK_KR, "Noto Sans Mono CJK KR", "Noto Sans Mono CJK KR", "notoSansMonoCjkKr",                   \
      NOTO_SANS_CJK_SFNT, 6)                                                                                          \
    X(NOTO_SANS_MONO_CJK_SC, "Noto Sans Mono CJK SC", "Noto Sans Mono CJK SC", "notoSansMonoCjkSc",                   \
      NOTO_SANS_CJK_SFNT, 7)                                                                                          \
    X(NOTO_SANS_MONO_CJK_TC, "Noto Sans Mono CJK TC", "Noto Sans Mono CJK TC", "notoSansMonoCjkTc",                   \
      NOTO_SANS_CJK_SFNT, 8)                                                                                          \
    X(NOTO_SANS_MONO_CJK_HK, "Noto Sans Mono CJK HK", "Noto Sans Mono CJK HK", "notoSansMonoCjkHk",                   \
      NOTO_SANS_CJK_SFNT, 9)                                                                                          \
    X(LIBERATION_SERIF_BOLD, "Liberation Serif", "Liberation Serif Bold", "liberationSerifBold",                      \
      LIBERATION_SERIF_BOLD_SFNT, 0)                                                                                  \
    X(LIBERATION_SANS_BOLD, "Liberation Sans", "Liberation Sans Bold", "liberationSansBold",                          \
      LIBERATION_SANS_BOLD_SFNT, 0)                                                                                   \
    X(DEJAVU_SANS_MONO_BOLD, "DejaVu Sans Mono", "DejaVu Sans Mono Bold", "dejaVuSansMonoBold",                       \
      DEJAVU_SANS_MONO_BOLD_SFNT, 0)                                                                                  \
    X(DEJAVU_SANS_BOLD, "DejaVu Sans", "DejaVu Sans Bold", "dejaVuSansBold", DEJAVU_SANS_BOLD_SFNT, 0)                \
    X(LIBERATION_SERIF_ITALIC, "Liberation Serif", "Liberation Serif Italic", "liberationSerifItalic",                \
      LIBERATION_SERIF_ITALIC_SFNT, 0)                                                                                \
    X(LIBERATION_SERIF_BOLD_ITALIC, "Liberation Serif", "Liberation Serif Bold Italic", "liberationSerifBoldItalic",  \
      LIBERATION_SERIF_BOLD_ITALIC_SFNT, 0)                                                                           \
    X(LIBERATION_SANS_ITALIC, "Liberation Sans", "Liberation Sans Italic", "liberationSansItalic",                    \
      LIBERATION_SANS_ITALIC_SFNT, 0)                                                                                 \
    X(LIBERATION_SANS_BOLD_ITALIC, "Liberation Sans", "Liberation Sans Bold Italic", "liberationSansBoldItalic",      \
      LIBERATION_SANS_BOLD_ITALIC_SFNT, 0)                                                                            \
    X(DEJAVU_SANS_MONO_OBLIQUE, "DejaVu Sans Mono", "DejaVu Sans Mono Oblique", "dejaVuSansMonoOblique",              \
      DEJAVU_SANS_MONO_OBLIQUE_SFNT, 0)                                                                               \
    X(DEJAVU_SANS_MONO_BOLD_OBLIQUE, "DejaVu Sans Mono", "DejaVu Sans Mono Bold Oblique",                             \
      "dejaVuSansMonoBoldOblique", DEJAVU_SANS_MONO_BOLD_OBLIQUE_SFNT, 0)                                             \
    X(NOTO_SANS_CJK_JP_BOLD, "Noto Sans CJK JP", "Noto Sans CJK JP Bold", "notoSansCjkJpBold",                        \
      NOTO_SANS_CJK_BOLD_SFNT, 0)                                                                                     \
    X(NOTO_SANS_CJK_KR_BOLD, "Noto Sans CJK KR", "Noto Sans CJK KR Bold", "notoSansCjkKrBold",                        \
      NOTO_SANS_CJK_BOLD_SFNT, 1)                                                                                     \
    X(NOTO_SANS_CJK_SC_BOLD, "Noto Sans CJK SC", "Noto Sans CJK SC Bold", "notoSansCjkScBold",                        \
      NOTO_SANS_CJK_BOLD_SFNT, 2)                                                                                     \
    X(NOTO_SANS_CJK_TC_BOLD, "Noto Sans CJK TC", "Noto Sans CJK TC Bold", "notoSansCjkTcBold",                        \
      NOTO_SANS_CJK_BOLD_SFNT, 3)                                                                                     \
    X(NOTO_SANS_CJK_HK_BOLD, "Noto Sans CJK HK", "Noto Sans CJK HK Bold", "notoSansCjkHkBold",                        \
      NOTO_SANS_CJK_BOLD_SFNT, 4)                                                                                     \
    X(NOTO_SANS_MONO_CJK_JP_BOLD, "Noto Sans Mono CJK JP", "Noto Sans Mono CJK JP Bold", "notoSansMonoCjkJpBold",     \
      NOTO_SANS_CJK_BOLD_SFNT, 5)                                                                                     \
    X(NOTO_SANS_MONO_CJK_KR_BOLD, "Noto Sans Mono CJK KR", "Noto Sans Mono CJK KR Bold", "notoSansMonoCjkKrBold",     \
      NOTO_SANS_CJK_BOLD_SFNT, 6)                                                                                     \
    X(NOTO_SANS_MONO_CJK_SC_BOLD, "Noto Sans Mono CJK SC", "Noto Sans Mono CJK SC Bold", "notoSansMonoCjkScBold",     \
      NOTO_SANS_CJK_BOLD_SFNT, 7)                                                                                     \
    X(NOTO_SANS_MONO_CJK_TC_BOLD, "Noto Sans Mono CJK TC", "Noto Sans Mono CJK TC Bold", "notoSansMonoCjkTcBold",     \
      NOTO_SANS_CJK_BOLD_SFNT, 8)                                                                                     \
    X(NOTO_SANS_MONO_CJK_HK_BOLD, "Noto Sans Mono CJK HK", "Noto Sans Mono CJK HK Bold", "notoSansMonoCjkHkBold",     \
      NOTO_SANS_CJK_BOLD_SFNT, 9)

typedef enum {
#define INSTALLED_FONT_ID(id, family, full, fact, bytes, index) INSTALLED_FONT_##id,
    INSTALLED_FONT_LIST(INSTALLED_FONT_ID)
#undef INSTALLED_FONT_ID
    INSTALLED_FONT_COUNT
} InstalledFont;

/* The face's family name and full name, ASCII (asserted by core/fonts/font_matching.c's caseless match). */
const char *installed_font_family(InstalledFont f);
const char *installed_font_full_name(InstalledFont f);

/* The face's weight: its 'OS/2' usWeightClass, which every installed face carries (installed_font_init
   CHECKs it), and whether it is an italic or oblique one: its 'OS/2' fsSelection's bit 0. */
unsigned installed_font_weight(InstalledFont f);
bool installed_font_italic(InstalledFont f);

/* Reads every face's tables and makes its HarfBuzz font (core/fonts/harfbuzz_shaper.h), once per
   process: core/platform.c's declare column calls it before any flow, and a later runtime's finds them read.
   The readers below only read. */
void installed_font_init(void);

/* The face's index in its embedded file (`index` above), which HarfBuzz's face takes too. */
unsigned installed_font_face_index(InstalledFont f);

/* The face's OpenType tables. The bytes are generated from a pinned input, so a face that
   does not parse is a CHECK. */
const OpenTypeMetrics *installed_font_metrics(InstalledFont f);

#endif
