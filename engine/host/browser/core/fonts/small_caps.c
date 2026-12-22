/* See core/fonts/small_caps.h. */
#include <math.h>

#include <harfbuzz/hb.h>
#include <harfbuzz/hb-icu.h>
#include <harfbuzz/hb-ot.h>
#include <unicode/uchar.h>

#include "check.h"
#include "core/fonts/harfbuzz_shaper.h"
#include "core/fonts/small_caps.h"

/* Whether a shape of `script` in `face` would find the substitution feature `tag`: the one its GSUB lists in the
   default language system of the script HarfBuzz selects for `script`, as the shaper itself selects it. No installed
   face is an AAT one. */
static bool sc_face_has(InstalledFont face, UScriptCode script, hb_tag_t tag)
{
    hb_face_t *f = hb_font_get_face(harfbuzz_shaper_font(face));
    hb_tag_t tags[HB_OT_MAX_TAGS_PER_SCRIPT], listed[32];
    unsigned ntags = HB_OT_MAX_TAGS_PER_SCRIPT, chosen, from = 0, n, i;

    hb_ot_tags_from_script_and_language(hb_icu_script_to_script(script), NULL, &ntags, tags, NULL, NULL);
    (void)hb_ot_layout_table_select_script(f, HB_OT_TAG_GSUB, ntags, tags, &chosen, NULL);
    do {
        n = 32;
        hb_ot_layout_language_get_feature_tags(f, HB_OT_TAG_GSUB, chosen, HB_OT_LAYOUT_DEFAULT_LANGUAGE_INDEX, from, &n,
                                               listed);
        for (i = 0; i < n; i++)
            if (listed[i] == tag) return true;
        from += n;
    } while (n == 32);
    return false;
}

bool small_caps_has_upper(uint32_t cp, bool before)
{
    if (u_getCombiningClass((UChar32)cp) != 0) return before;
    return u_hasBinaryProperty((UChar32)cp, UCHAR_CHANGES_WHEN_UPPERCASED);
}

SmallCapsRun small_caps_run(InstalledFont face, UScriptCode script, CssKeyword caps, bool synthesis, bool has_upper)
{
    SmallCapsRun run = { CSS_KEYWORD_NORMAL, SMALL_CAPS_KEEP_CASE, false };
    bool smcp = sc_face_has(face, script, HB_TAG('s', 'm', 'c', 'p'));
    bool smcp_both = smcp && sc_face_has(face, script, HB_TAG('c', '2', 's', 'c'));

    switch (caps) {
    case CSS_KEYWORD_NORMAL:
        return run;
    case CSS_KEYWORD_SMALL_CAPS:
        if (smcp) run.feature = caps;
        else if (synthesis && has_upper) run = (SmallCapsRun){ CSS_KEYWORD_NORMAL, SMALL_CAPS_TO_UPPER, true };
        return run;
    case CSS_KEYWORD_ALL_SMALL_CAPS:
        if (smcp_both) run.feature = caps;
        else if (synthesis) run = (SmallCapsRun){ CSS_KEYWORD_NORMAL, has_upper ? SMALL_CAPS_TO_UPPER
                                                                               : SMALL_CAPS_KEEP_CASE, true };
        return run;
    /* "Enables display of petite capitals", or small ones for a face with no petite ones. */
    case CSS_KEYWORD_PETITE_CAPS:
        if (sc_face_has(face, script, HB_TAG('p', 'c', 'a', 'p'))) run.feature = caps;
        else if (smcp) run.feature = CSS_KEYWORD_SMALL_CAPS;
        else if (synthesis && has_upper) run = (SmallCapsRun){ CSS_KEYWORD_NORMAL, SMALL_CAPS_TO_UPPER, true };
        return run;
    case CSS_KEYWORD_ALL_PETITE_CAPS:
        if (sc_face_has(face, script, HB_TAG('p', 'c', 'a', 'p')) &&
            sc_face_has(face, script, HB_TAG('c', '2', 'p', 'c'))) run.feature = caps;
        else if (smcp_both) run.feature = CSS_KEYWORD_ALL_SMALL_CAPS;
        else if (synthesis) run = (SmallCapsRun){ CSS_KEYWORD_NORMAL, has_upper ? SMALL_CAPS_TO_UPPER
                                                                               : SMALL_CAPS_KEEP_CASE, true };
        return run;
    /* Small capitals for the upper case beside lower case as it stands. */
    case CSS_KEYWORD_UNICASE:
        if (sc_face_has(face, script, HB_TAG('u', 'n', 'i', 'c'))) {
            run.feature = caps;
        } else if (smcp) {
            /* A face with `smcp` draws them from lower-cased capitals; without synthesis nothing is split. */
            if (!has_upper || !synthesis) run.feature = CSS_KEYWORD_SMALL_CAPS;
            if (!has_upper && synthesis) run.map = SMALL_CAPS_TO_LOWER;
        } else if (synthesis && !has_upper) {
            run.synthetic = true;
        }
        return run;
    case CSS_KEYWORD_TITLING_CAPS:
        if (sc_face_has(face, script, HB_TAG('t', 'i', 't', 'l'))) run.feature = caps;
        return run;
    default:
        CHECK_FAIL("a `font-variant-caps` keyword its grammar does not hold reached the shaper");
    }
}

double small_caps_font_size(double size)
{
    return (double)lroundf((float)size * 0.7f);
}
