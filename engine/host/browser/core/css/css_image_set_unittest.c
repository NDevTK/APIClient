#include "core/css/css_image_set.h"

#include <math.h>
#include <string.h>

#include "check.h"
#include "test_forced_selftest.h"

/* The options read, and the one selected at a device pixel ratio, each as Chrome for Testing 159.0.8154.112 on Linux asks for
   it at that ratio; -1 is a value it drops. */
static void css_image_set_selftest(void)
{
    static const struct { const char *text; int options; double dppx; int selected; } T[] = {
        { "image-set(url(a) 1x, url(b) 2x, url(c) 3x)", 3, 1, 0 },
        { "image-set(url(a) 1x, url(b) 2x, url(c) 3x)", 3, 1.25, 1 },
        { "image-set(url(a) 1x, url(b) 2x, url(c) 3x)", 3, 2, 1 },
        { "image-set(url(a) 1x, url(b) 2x, url(c) 3x)", 3, 2.5, 2 },
        { "image-set(url(a) 1x, url(b) 2x, url(c) 3x)", 3, 4, 2 },
        { "-webkit-image-set(url(a) 3x, url(b) 1x)", 2, 1.5, 0 },
        { "image-set(\"a\" 1x, \"b\" 192dpi)", 2, 2, 1 },
        { "image-set(url(a) type(\"image/avif\") 1x, url(b) 1x)", 2, 1, 0 },
        { "image-set(url(a) 1x type(\"image/svg+xml\"), url(b))", 2, 1, 1 },
        { "image-set(url(a) type(\"x/y\"))", 1, 1, -1 },
        { "image-set(url(a) 1x, url(b) 1x)", 2, 4, 0 },
        { "image-set(url(a) calc(1x + 1x), url(b) 1.5x)", 2, 1.75, 0 },
        { "image-set(linear-gradient(red, blue) 1x, url(b) 2x)", 2, 1, 0 },
        { "image-set(url(a) 0x)", 1, 1, 0 },
        { "image-set(url(a) -1x)", -1, 1, -1 }, { "image-set()", -1, 1, -1 }, { "image-set(none 1x)", -1, 1, -1 },
        { "image-set(image-set(url(a) 1x) 1x)", -1, 1, -1 }, { "image-set(url(a) 1x 2x)", -1, 1, -1 },
        { "image-set(url(a) 1x,)", -1, 1, -1 },
    };

    for (size_t i = 0; i < sizeof T / sizeof T[0]; i++) {
        const CssImageSetOption *o;
        CssImageSet s;
        bool ok = css_image_set_parse(T[i].text, strlen(T[i].text), &s);

        CHECKF(ok == (T[i].options >= 0) && (!ok || s.n == (size_t)T[i].options), "`%s` reads %s with %zu options, where Chrome "
               "159 reads %d", T[i].text, ok ? "valid" : "invalid", s.n, T[i].options);
        if (!ok) continue;
        o = css_image_set_select(&s, T[i].dppx);
        CHECKF(T[i].selected < 0 ? o == NULL : o == &s.v[T[i].selected], "`%s` at %gx selects option %td, where Chrome 159 "
               "selects %d", T[i].text, T[i].dppx, o != NULL ? o - s.v : (ptrdiff_t)-1, T[i].selected);
        css_image_set_free(&s);
    }
}

TF_SELFTEST(css_image_set_selftest);
