#include "core/css/css_aspect_ratio.h"

#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "test_forced_selftest.h"

/* A `<number>` math function has no `<length>` leaf to absolutize, so no font metric is ever asked. */
static CssPx ar_test_no_font(void *ctx, CssFontMetric which)
{
    (void)ctx;
    (void)which;
    CHECK_FAIL("a <number> aspect-ratio term asked for a font metric");
    return css_px(0.0);
}

/* css-sizing-4 §4.1's grammar, specified value and computed value, as Chrome for Testing 155.0.8059.84 gives
   each through CSS.supports, style.aspectRatio and getComputedStyle (css30-chrome/ar-chrome155.txt,
   arblock-chrome155.txt); `spec` NULL is a value Chrome drops. Then the preferred ratio of computed values. */
static void css_aspect_ratio_selftest(JSContext *ctx)
{
    static const struct { const char *v, *spec, *computed; } ROWS[] = {
        { "auto", "auto", "auto" }, { "1", "1 / 1", "1 / 1" }, { "16/9", "16 / 9", "16 / 9" },
        { "16 / 9", "16 / 9", "16 / 9" }, { "16/ 9", "16 / 9", "16 / 9" }, { "1.5", "1.5 / 1", "1.5 / 1" },
        { "0", "0 / 1", "0 / 1" }, { "1/0", "1 / 0", "1 / 0" }, { "0/0", "0 / 0", "0 / 0" },
        { "auto 1/2", "auto 1 / 2", "auto 1 / 2" }, { "1/2 auto", "auto 1 / 2", "auto 1 / 2" },
        { "0 auto", "auto 0 / 1", "auto 0 / 1" }, { "AUTO", "auto", "auto" }, { "1e2/1", "100 / 1", "100 / 1" },
        { "2 / 0.5", "2 / 0.5", "2 / 0.5" }, { "3.14159265358979", "3.14159 / 1", "3.14159 / 1" },
        { "1.23456789/2", "1.23457 / 2", "1.23457 / 2" }, { "1e-7", "1e-07 / 1", "0 / 1" },
        { "100000000", "1e+08 / 1", "1e+08 / 1" }, { "1/3e8", "1 / 3e+08", "1 / 3e+08" },
        { "calc(1)", "calc(1) / 1", "1 / 1" }, { "calc(2)/calc(3)", "calc(2) / calc(3)", "2 / 3" },
        { "calc(1/2)", "calc(0.5) / 1", "0.5 / 1" }, { "1 / calc(2 + 1)", "1 / calc(3)", "1 / 3" },
        { "calc(-1)", "calc(-1) / 1", "0 / 1" }, { "calc(-1)/2", "calc(-1) / 2", "0 / 2" },
        /* Chrome 155's gfx::SizeF clamp (arsmall-chrome155.txt). */
        { "5e-7", "5e-07 / 1", "0 / 1" }, { "1/1e-7", "1 / 1e-07", "1 / 0" },
        { "0.0000015", "1.5e-06 / 1", "1.5e-06 / 1" }, { "123456789", "1.23457e+08 / 1", "1.23457e+08 / 1" },
        { "auto auto", NULL, NULL }, { "-1", NULL, NULL }, { "1/-1", NULL, NULL }, { "none", NULL, NULL },
        { "1px", NULL, NULL }, { "1 2", NULL, NULL }, { "1/2/3", NULL, NULL }, { "1/", NULL, NULL },
        { "/1", NULL, NULL }, { "1 auto 2", NULL, NULL }, { "1 / auto 2", NULL, NULL }, { "calc(1px)", NULL, NULL },
    };
    static const struct { const char *computed; bool preferred, with_auto; double ratio; } PREFERRED[] = {
        { "auto", false, true, 0.0 }, { "16 / 9", true, false, 16.0 / 9.0 }, { "auto 1 / 2", true, true, 0.5 },
        { "0 / 1", false, false, 0.0 }, { "1 / 0", false, false, 0.0 }, { "auto 0 / 0", false, true, 0.0 },
    };
    CssFontMetrics font = { ar_test_no_font, NULL, NULL, 1.0 };
    size_t i;

    for (i = 0; i < sizeof ROWS / sizeof ROWS[0]; i++) {
        char *spec = css_aspect_ratio_specified(ROWS[i].v), *computed;

        if (ROWS[i].spec == NULL) {
            CHECKF(spec == NULL, "`aspect-ratio: %s` parsed as `%s`, where Chrome 155 drops it", ROWS[i].v, spec);
            continue;
        }
        CHECKF(spec != NULL && strcmp(spec, ROWS[i].spec) == 0,
               "`aspect-ratio: %s` specified as `%s`, not Chrome 155's `%s`", ROWS[i].v, spec ? spec : "(dropped)",
               ROWS[i].spec);
        computed = css_aspect_ratio_computed(spec, ctx, &font);
        CHECKF(strcmp(computed, ROWS[i].computed) == 0, "`aspect-ratio: %s` computed as `%s`, not Chrome 155's `%s`",
               ROWS[i].v, computed, ROWS[i].computed);
        free(computed);
        free(spec);
    }
    for (i = 0; i < sizeof PREFERRED / sizeof PREFERRED[0]; i++) {
        bool with_auto = !PREFERRED[i].with_auto;
        double ratio = -1.0;
        bool preferred = css_aspect_ratio_preferred(PREFERRED[i].computed, &with_auto, &ratio);

        CHECKF(preferred == PREFERRED[i].preferred && with_auto == PREFERRED[i].with_auto &&
                   (!preferred || ratio == PREFERRED[i].ratio),
               "the computed aspect-ratio `%s` named preferred=%d auto=%d ratio %g", PREFERRED[i].computed,
               preferred, with_auto, ratio);
    }
}

TF_SELFTEST_CTX(css_aspect_ratio_selftest);
