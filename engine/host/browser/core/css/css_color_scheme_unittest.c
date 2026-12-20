#include "core/css/css_color_scheme.h"

#include "check.h"
#include "core/css/css_value_parse.h"
#include "test_forced_selftest.h"

/* css-color-adjust-1 §2.2's `color-scheme` as a lexbor registry row, parsed and serialized as Chrome
   155.0.8059.84's style.colorScheme gives each (css5-chrome/m1-light.txt); `ser` NULL is a value Chrome drops. */
static void css_color_scheme_selftest(void)
{
    static const struct { const char *v; const char *ser; } ROW[] = {
        { "normal", "normal" }, { "light", "light" }, { "dark light", "dark light" },
        { "only light", "light only" }, { "light only", "light only" }, { "only light dark", "light dark only" },
        { "foo", "foo" }, { "foo bar", "foo bar" }, { "only foo", "foo only" }, { "light light", "light light" },
        { "LIGHT", "light" }, { "dark   light", "dark light" }, { "inherit", "inherit" },
        { "only", NULL }, { "only only", NULL }, { "normal light", NULL }, { "only normal", NULL },
        { "light, dark", NULL }, { "light inherit", NULL }, { "light default", NULL }, { "light revert-layer", NULL },
    };
    size_t i;

    for (i = 0; i < COUNTOF(ROW); i++) {
        CssValueParse vp;
        const lxb_css_rule_declaration_t *d;
        char *ser;

        css_value_parse_begin(&vp);
        d = css_value_parse(&vp, LXB_CSS_PROPERTY_COLOR_SCHEME, ROW[i].v, strlen(ROW[i].v));
        if (ROW[i].ser == NULL) {
            CHECKF(d == NULL, "lexbor typed `color-scheme: %s`, which Chrome 155 drops", ROW[i].v);
            css_value_parse_end(&vp);
            continue;
        }
        CHECKF(d != NULL, "lexbor refused `color-scheme: %s`", ROW[i].v);
        ser = css_value_parse_serialize(&vp, d->u.user, LXB_CSS_PROPERTY_COLOR_SCHEME, LXB_CSS_NUMBER_FORM_CSSOM);
        CHECKF(strcmp(ser, ROW[i].ser) == 0, "`color-scheme: %s` serialized as `%s`, not Chrome 155's `%s`",
               ROW[i].v, ser, ROW[i].ser);
        free(ser);
        css_value_parse_end(&vp);
    }
}

TF_SELFTEST(css_color_scheme_selftest);
