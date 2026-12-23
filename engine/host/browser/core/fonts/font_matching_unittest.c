#include "core/fonts/font_matching.h"
#include "core/fonts/font_platform.h"
#include "core/fonts/installed_font.h"

#include "check.h"
#include "core/css/css_style_declaration.h"
#include "core/graphics/raster_path.h"
#include "core/css/font_metrics.h"
#include "test_forced_selftest.h"

/* css-fonts-4 §5.2's installed font fallback under the content language: the region face Chrome for Testing
   155.0.8059.84 draws a Han, a kana and a Hangul character with in the default family, for each `lang`
   (paint3-chrome/cjklang.html and cjklang-chrome155.txt in the lane scratchpad). */
static void font_matching_language_selftest(void)
{
    static const struct { const char *lang; InstalledFont han, kana, hangul; } ROW[] = {
#define JP INSTALLED_FONT_NOTO_SANS_CJK_JP
#define KR INSTALLED_FONT_NOTO_SANS_CJK_KR
#define SC INSTALLED_FONT_NOTO_SANS_CJK_SC
#define TC INSTALLED_FONT_NOTO_SANS_CJK_TC
        { "", JP, JP, JP }, { "fr", JP, JP, JP }, { "zh-SG", SC, SC, SC }, { "zh-MO", TC, TC, TC },
        { "zh-Hans", SC, SC, SC }, { "zh-Hans-HK", SC, SC, SC }, { "zh-Hant-CN", TC, TC, TC },
        { "zh-Hant", TC, TC, TC }, { "ja-JP", JP, JP, JP }, { "ko-KR", KR, KR, KR }, { "ZH-tw", TC, TC, TC },
        { "zh_TW", TC, TC, TC }, { "cmn", SC, SC, SC }, { "yue", TC, TC, TC }, { "zh-yue", TC, TC, TC },
        { "en-HK", JP, JP, JP }, { "zh-HK", TC, TC, TC }, { "zh-hk", TC, TC, TC }, { "zh-CN", SC, SC, SC },
        { "und", JP, JP, JP }, { "x-foo", JP, JP, JP }, { "jp", JP, JP, JP }, { "zh-Latn", JP, JP, JP },
        { "ko-Kore", KR, KR, KR }, { "zh-TW", TC, TC, TC },
#undef JP
#undef KR
#undef SC
#undef TC
    };
    char *family = cssom_initial_value("font-family");

    for (size_t i = 0; i < COUNTOF(ROW); i++) {
        FontFallbackList l;
        InstalledFont got[3];

        font_matching_resolve(family, ROW[i].lang, strlen(ROW[i].lang), FONT_REQUEST_NORMAL, &l);
        got[0] = font_matching_font_for_character(&l, 0x9AA8, NULL);
        got[1] = font_matching_font_for_character(&l, 0x3042, NULL);
        got[2] = font_matching_font_for_character(&l, 0xAC00, NULL);
        font_fallback_list_free(&l);
        printf("@CJKLANG {\"lang\":\"%s\",\"got\":[\"%s\",\"%s\",\"%s\"]}\n", ROW[i].lang,
               installed_font_family(got[0]), installed_font_family(got[1]), installed_font_family(got[2]));
        CHECKF(got[0] == ROW[i].han && got[1] == ROW[i].kana && got[2] == ROW[i].hangul,
               "lang `%s`: Han, kana and Hangul fall back to %s, %s and %s where Chrome 155 draws %s, %s and %s",
               ROW[i].lang, installed_font_family(got[0]), installed_font_family(got[1]),
               installed_font_family(got[2]), installed_font_family(ROW[i].han),
               installed_font_family(ROW[i].kana), installed_font_family(ROW[i].hangul));
    }
    free(family);
}

TF_SELFTEST(font_matching_language_selftest);

/* css-fonts-4 §5.2 over the installed families at a computed `font-weight`: the face Chrome for Testing
   155.0.8059.84 draws each character with under the oracle fontconfig, read off its advance
   (paint6-chrome/weight.html and fallback.html in the lane scratchpad). */
static void font_matching_weight_selftest(void)
{
    static const struct {
        const char *family; double weight; uint32_t cp; InstalledFont want; bool synthetic; double slope; bool leans;
    } ROW[] = {
        { "sans-serif", 100, 'H', INSTALLED_FONT_LIBERATION_SANS, false },
        { "sans-serif", 500, 'H', INSTALLED_FONT_LIBERATION_SANS, false },
        { "sans-serif", 549.75, 'H', INSTALLED_FONT_LIBERATION_SANS, false },
        { "sans-serif", 550, 'H', INSTALLED_FONT_LIBERATION_SANS_BOLD, false },
        { "sans-serif", 700, 'H', INSTALLED_FONT_LIBERATION_SANS_BOLD, false },
        /* The bold face itself is thickened above 200 + 700 (paint6-chrome/heavy.html). */
        { "sans-serif", 900, 'H', INSTALLED_FONT_LIBERATION_SANS_BOLD, false },
        { "sans-serif", 901, 'H', INSTALLED_FONT_LIBERATION_SANS_BOLD, true },
        { "sans-serif", 1000, 'H', INSTALLED_FONT_LIBERATION_SANS_BOLD, true },
        { "serif", 549, 'H', INSTALLED_FONT_LIBERATION_SERIF, false },
        { "serif", 550, 'H', INSTALLED_FONT_LIBERATION_SERIF_BOLD, false },
        { "system-ui", 549, 'H', INSTALLED_FONT_DEJAVU_SANS, false },
        { "system-ui", 550, 'H', INSTALLED_FONT_DEJAVU_SANS_BOLD, false },
        { "\"DejaVu Sans\"", 550, 0x2031, INSTALLED_FONT_DEJAVU_SANS_BOLD, false },
        /* Character fallback takes the fallback family's regular face at every weight, thickened from 600. */
        { "\"Liberation Sans\"", 549, 0x2031, INSTALLED_FONT_DEJAVU_SANS, false },
        { "\"Liberation Sans\"", 599, 0x2031, INSTALLED_FONT_DEJAVU_SANS, false },
        { "\"Liberation Sans\"", 600, 0x2031, INSTALLED_FONT_DEJAVU_SANS, true },
        { "\"Liberation Sans\"", 700, 0x2031, INSTALLED_FONT_DEJAVU_SANS, true },
        /* A character the bold face lacks takes the first family's regular face, thickened from 600. */
        { "\"DejaVu Sans\"", 599, 0x1D5A0, INSTALLED_FONT_DEJAVU_SANS, false },
        { "\"DejaVu Sans\"", 700, 0x1D5A0, INSTALLED_FONT_DEJAVU_SANS, true },
        /* Noto Sans CJK with its Bold collection, under paint6-chrome/fonts.conf (cjkbold2.html, cjkbold3.html). */
        { "\"Noto Sans CJK JP\"", 549, 0x65E5, INSTALLED_FONT_NOTO_SANS_CJK_JP, false },
        { "\"Noto Sans CJK JP\"", 550, 0x65E5, INSTALLED_FONT_NOTO_SANS_CJK_JP_BOLD, false },
        { "\"Liberation Sans\"", 700, 0x65E5, INSTALLED_FONT_NOTO_SANS_CJK_JP, true },
        /* The computed `font-style` as an angle, in Chrome for Testing 159.0.8154.112. */
        { "serif", 400, 'f', INSTALLED_FONT_LIBERATION_SERIF_ITALIC, false, 14, false },
        { "serif", 700, 'f', INSTALLED_FONT_LIBERATION_SERIF_BOLD_ITALIC, false, 14, false },
        { "serif", 400, 'f', INSTALLED_FONT_LIBERATION_SERIF_ITALIC, false, 1, false },
        { "serif", 400, 'f', INSTALLED_FONT_LIBERATION_SERIF, false, -14, false },
        { "sans-serif", 700, 'f', INSTALLED_FONT_LIBERATION_SANS_BOLD_ITALIC, false, 40, false },
        { "monospace", 400, 'f', INSTALLED_FONT_DEJAVU_SANS_MONO_OBLIQUE, false, 14, false },
        { "monospace", 700, 'f', INSTALLED_FONT_DEJAVU_SANS_MONO_BOLD_OBLIQUE, false, 14, false },
        { "system-ui", 400, 'f', INSTALLED_FONT_DEJAVU_SANS, false, 14, true },
        { "system-ui", 700, 'f', INSTALLED_FONT_DEJAVU_SANS_BOLD, false, 14, true },
        { "system-ui", 400, 'f', INSTALLED_FONT_DEJAVU_SANS, false, 15, false },
        { "\"Liberation Sans\"", 700, 0x2031, INSTALLED_FONT_DEJAVU_SANS, true, 14, true },
        { "\"Liberation Sans\"", 400, 0x2031, INSTALLED_FONT_DEJAVU_SANS, false, 40, false },
        { "\"Liberation Sans\"", 400, 0x65E5, INSTALLED_FONT_NOTO_SANS_CJK_JP, false, 14, true },
    };
    FontId face;

    for (size_t i = 0; i < COUNTOF(ROW); i++) {
        FontFallbackList l;
        InstalledFont got;
        FontSynthesis synthetic;

        font_matching_resolve(ROW[i].family, NULL, 0, (FontRequest){ ROW[i].weight, 100.0, ROW[i].slope }, &l);
        got = font_matching_font_for_character(&l, ROW[i].cp, &synthetic);
        font_fallback_list_free(&l);
        printf("@FONTWEIGHT {\"family\":%s,\"weight\":%g,\"cp\":\"%04X\",\"got\":\"%s\",\"synthetic\":%s}\n",
               ROW[i].family[0] == '"' ? ROW[i].family : "\"generic\"", ROW[i].weight, (unsigned)ROW[i].cp,
               installed_font_full_name(got), synthetic.bold ? "true" : "false");
        CHECKF(got == ROW[i].want && synthetic.bold == ROW[i].synthetic && synthetic.italic == ROW[i].leans,
               "`font: %g %s` at %gdeg draws U+%04X with %s (synthetic bold %d, slant %d) where Chrome draws %s (%d, %d)",
               ROW[i].weight, ROW[i].family, ROW[i].slope, (unsigned)ROW[i].cp, installed_font_full_name(got),
               synthetic.bold, synthetic.italic, installed_font_full_name(ROW[i].want), ROW[i].synthetic, ROW[i].leans);
    }
    /* Synthetic bold thickens the outline by FreeType's strength, 42/64 px at 16px, keeping the left and bottom
       edges (FT_Outline_EmboldenXY moves each point outward by half and the whole outline right and up by half). */
    {
        RasterPath plain, bold;
        double a[4], b[4], k = 42.0 / 64.0;
        uint16_t h = open_type_metrics_glyph_id(installed_font_metrics(INSTALLED_FONT_DEJAVU_SANS), 'H');

        raster_path_init(&plain);
        raster_path_init(&bold);
        font_metrics_glyph_outline(INSTALLED_FONT_DEJAVU_SANS, h, 16.0, 0.0, 0.0, (FontSynthesis){ false, false }, &plain);
        font_metrics_glyph_outline(INSTALLED_FONT_DEJAVU_SANS, h, 16.0, 0.0, 0.0, (FontSynthesis){ true, false }, &bold);
        CHECK(raster_path_control_bounds(&plain, a) && raster_path_control_bounds(&bold, b),
              "DejaVu Sans's H drew no outline");
        printf("@FONTWEIGHT {\"embolden\":[%.4f,%.4f,%.4f,%.4f]}\n", b[0] - a[0], b[1] - a[1], b[2] - a[2],
               b[3] - a[3]);
        CHECKF(fabs(b[0] - a[0]) < 0.01 && fabs(b[3] - a[3]) < 0.01 && fabs(b[2] - a[2] - k) < 0.01 &&
               fabs(a[1] - b[1] - k) < 0.01, "synthetic bold moved H's bounds by (%g, %g, %g, %g) where FreeType's "
               "embolden keeps the left and bottom edges and moves the right and top by %g px", b[0] - a[0],
               b[1] - a[1], b[2] - a[2], b[3] - a[3], k);
        raster_path_free(&plain);
        raster_path_free(&bold);
    }
    /* css-fonts-4 §4.3.3.1's `local()` names a face by its full name, caselessly. */
    CHECK(font_platform_unique("dejavu sans bold", &face) && face == INSTALLED_FONT_DEJAVU_SANS_BOLD,
          "local(\"dejavu sans bold\") does not name DejaVu Sans Bold");
    CHECK(font_platform_unique("Liberation Sans", &face) && face == INSTALLED_FONT_LIBERATION_SANS,
          "local(\"Liberation Sans\") does not name the regular face");
}

TF_SELFTEST(font_matching_weight_selftest);
