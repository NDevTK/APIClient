#include <string.h>

#include "core/css/css_component_value.h"

#include "check.h"
#include "test_forced_selftest.h"

/* css-syntax-3 §5.5.8's components of a text, written with a `|` between two. */
static void css_component_value_selftest(void)
{
    static const struct { const char *s, *parts; } ROW[] = {
        { "", "" },
        { "  a  b ", "a|b" },
        { "minmax(0,3fr)minmax(0,2fr)", "minmax(0,3fr)|minmax(0,2fr)" },
        { "[a b]1fr[c]", "[a b]|1fr|[c]" },
        { "calc(1px + (2px*3))solid#ccc", "calc(1px + (2px*3))|solid|#ccc" },
        { "50%50%-2px", "50%|50%|-2px" },
        { "1e3px1e2.5px-3", "1e3px1e2|.5px-3" },
        { "0 0/cover,red", "0|0|/|cover|,|red" },
        { "\"a )\"url(b\"c)'d'", "\"a )\"|url(b\"c)|'d'" },
        { "url( \"x)\" )f(')')g", "url( \"x)\" )|f(')')|g" },
        { "a/* b */c/**/", "a|c" },
        { "f(/* ) */1)2", "f(/* ) */1)|2" },
        { "\\66 oo\\29 x(1)y", "\\66 oo\\29 x(1)|y" },
        { "--a-b -c +1 + d", "--a-b|-c|+1|+|d" },
        { "f(1", "f(1" },
        { ")a", ")|a" },
    };
    size_t i;

    for (i = 0; i < sizeof ROW / sizeof ROW[0]; i++) {
        const char *w[8];
        size_t wl[8], at = 0;
        char got[80] = "";
        int n = css_component_values(ROW[i].s, strlen(ROW[i].s), w, wl, 8), k;

        for (k = 0; k < n; k++) {
            CHECK(at + wl[k] + 2 < sizeof got, "a row's components do not fit the test's buffer");
            if (k > 0) got[at++] = '|';
            memcpy(got + at, w[k], wl[k]);
            at += wl[k];
            got[at] = '\0';
        }
        CHECK(strcmp(got, ROW[i].parts) == 0, ROW[i].s);
    }
    {
        const char *w[2];
        size_t wl[2];

        CHECK(css_component_values("a b c", 5, w, wl, 2) == -1, "a value past the grammar's multiplier was cut short");
    }
}

TF_SELFTEST(css_component_value_selftest);
