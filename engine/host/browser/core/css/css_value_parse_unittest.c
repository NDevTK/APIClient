#include "core/css/css_legacy_name_alias.h"
#include "core/css/css_value_parse.h"

#include <math.h>

#include "check.h"
#include "core/css/css_color_scheme.h"
#include "core/css/css_color.h"
#include "test_forced_selftest.h"

static lxb_status_t css_serialize_test_cb(const lxb_char_t *data, size_t n, void *ctx)
{
    char *buf = ctx;
    size_t at = strlen(buf);

    CHECK(at + n < 128, "a serialized test value outgrew its buffer");
    memcpy(buf + at, data, n);
    buf[at + n] = '\0';
    return LXB_STATUS_OK;
}

/* CSSOM §2.1's serialize a URL from lexbor's `<paint>` value, and a custom property's <url-token> written so it
   reads back as itself (CSS Syntax 3 §4.3.6), as Chrome 155.0.8059.84 gives each through style.getPropertyValue. */
static void css_serialize_url_selftest(void)
{
    static const struct { const char *v; const char *ser; } PAINT[] = {
        { "url(\"a\\\"b\\\\c\")", "url(\"a\\\"b\\\\c\")" },
        { "url(a\\\"b)", "url(\"a\\\"b\")" },
        { "url(\"a\\1 b\")", "url(\"a\\1 b\")" },
        { "url(\"a'b\") red", "url(\"a'b\") red" },
    };
    static const struct { const char *decl; const char *ser; } CUSTOM[] = {
        { "--x: url(a\\)b)", "url(a\\)b)" },
        { "--x: url(a\\ b)", "url(a\\ b)" },
        /* A custom property's value is its declared text (css6-chrome/custom-chrome155.txt). */
        { "--x: url( a ) ", "url( a )" },
        { "--x:  a  b ", "a  b" },
        { "--x: a /* c */ b", "a /* c */ b" },
        { "--x: a/*c*/", "a" },
        { "--x: \\66 oo", "\\66 oo" },
        { "--x:/*x*/ q", "q" },
        { "--x: a !important", "a" },
    };
    size_t i;

    for (i = 0; i < COUNTOF(PAINT); i++) {
        CssValueParse vp;
        const lxb_css_rule_declaration_t *d;
        char *ser;

        css_value_parse_begin(&vp);
        d = css_value_parse(&vp, LXB_CSS_PROPERTY_FILL, PAINT[i].v, strlen(PAINT[i].v));
        CHECKF(d != NULL, "lexbor refused `fill: %s`", PAINT[i].v);
        ser = css_value_parse_serialize(&vp, d->u.user, LXB_CSS_PROPERTY_FILL, LXB_CSS_NUMBER_FORM_CSSOM);
        CHECKF(strcmp(ser, PAINT[i].ser) == 0, "CSSOM §2.1: `fill: %s` serialized as `%s`, not Chrome 155's `%s`",
               PAINT[i].v, ser, PAINT[i].ser);
        free(ser);
        css_value_parse_end(&vp);
    }
    for (i = 0; i < COUNTOF(CUSTOM); i++) {
        lxb_css_parser_t *parser = lxb_css_parser_create();
        lxb_css_memory_t *mem = lxb_css_memory_create();
        lxb_css_rule_declaration_list_t *list;
        const lxb_css_rule_declaration_t *d;
        char buf[128] = "";

        CHECK(parser != NULL && lxb_css_parser_init(parser, NULL) == LXB_STATUS_OK &&
              mem != NULL && lxb_css_memory_init(mem, 64) == LXB_STATUS_OK, "a test CSS parser was not created");
        lxb_css_parser_memory_set(parser, mem);
        list = lxb_css_declaration_list_parse(parser, (const lxb_char_t *)CUSTOM[i].decl, strlen(CUSTOM[i].decl));
        CHECKF(list != NULL && list->first != NULL, "lexbor parsed no declaration from `%s`", CUSTOM[i].decl);
        d = (const lxb_css_rule_declaration_t *)list->first;
        CHECKF(d->type == LXB_CSS_PROPERTY__CUSTOM, "`%s` is not a custom property declaration", CUSTOM[i].decl);
        CHECK(lxb_css_property_serialize(d->u.user, d->type, css_serialize_test_cb, buf) == LXB_STATUS_OK,
              "lexbor could not serialize a custom property");
        CHECKF(strcmp(buf, CUSTOM[i].ser) == 0,
               "CSS Syntax 3 §4.3.6: `%s` serialized as `%s`, which does not read back as the same <url-token>",
               CUSTOM[i].decl, buf);
        lxb_css_parser_memory_set(parser, NULL);
        lxb_css_memory_destroy(mem, true);
        lxb_css_parser_destroy(parser, true);
    }
}

TF_SELFTEST(css_serialize_url_selftest);

/* css-gaps-1 §2.1 and §2.2's `row-gap`, `column-gap` and `gap` as lexbor registry rows, and §2.4's legacy names
   as css-cascade-5 §3.1 legacy name aliases, as Chrome 155.0.8059.84 gives each (css7-chrome/gap-chrome155.txt,
   gapkw-chrome155.txt, gapkw2-chrome155.txt): a `gap` value through its longhands and back, a longhand pair
   composed, and an alias parsed as its property. `ser` NULL is a value or pair Chrome does not write as `gap`. */
static void css_gap_selftest(void)
{
    static const struct { const char *v; const char *row, *column, *ser; } GAP[] = {
        { "5px", "5px", "5px", "5px" }, { "5px 6px", "5px", "6px", "5px 6px" },
        { "normal 1px", "normal", "1px", "normal 1px" }, { "1px normal", "1px", "normal", "1px normal" },
        { "10%", "10%", "10%", "10%" }, { "0", "0px", "0px", "0px" }, { "1px 0%", "1px", "0%", "1px 0%" },
        { "1q", "1q", "1q", "1q" }, { "inherit", "inherit", "inherit", "inherit" },
        { "-1px", NULL, NULL, NULL }, { "thin", NULL, NULL, NULL }, { "1px 2px 3px", NULL, NULL, NULL },
        { "inherit 1px", NULL, NULL, NULL }, { "auto", NULL, NULL, NULL },
    };
    static const struct { const char *row, *column, *ser; } PAIR[] = {
        { "1px", "1px", "1px" }, { "1px", "1.0px", "1px" }, { "1PX", "NORMAL", "1px normal" },
        { "calc(1px)", "calc(1px)", "calc(1px)" }, { "normal", "normal", "normal" },
        { "initial", "1px", "initial 1px" }, { "1px", "initial", "1px initial" },
        { "initial", "normal", "initial normal" }, { "initial", "initial", "initial" },
        { "revert", "revert", "revert" }, { "inherit", "1px", NULL }, { "1px", "unset", NULL },
        { "initial", "inherit", NULL }, { "inherit", "initial", NULL },
    };
    static const struct { const char *decl; uintptr_t id; const char *ser; } ALIAS[] = {
        { "grid-row-gap: 3px", LXB_CSS_PROPERTY_ROW_GAP, "3px" },
        { "grid-column-gap: 4px", LXB_CSS_PROPERTY_COLUMN_GAP, "4px" },
        { "GRID-GAP: 5px 6px", LXB_CSS_PROPERTY_GAP, "5px 6px" },
        /* css-ui-4 §6.1's legacy name alias, here so the count below covers every alias lexbor enumerates. */
        { "-WebKit-Appearance: textfield", LXB_CSS_PROPERTY_APPEARANCE, "textfield" },
    };
    const lxb_css_entry_data_t *e = lxb_css_property_by_id(LXB_CSS_PROPERTY_GAP);
    size_t i, k;

    CHECK(e->longhands_length == 2 && e->longhands[0] == LXB_CSS_PROPERTY_ROW_GAP &&
              e->longhands[1] == LXB_CSS_PROPERTY_COLUMN_GAP,
          "gap is no registry row over row-gap and column-gap");
    for (i = 0; i < COUNTOF(GAP); i++) {
        const lxb_css_rule_declaration_t *d;
        const void *parsed[2];
        char *side[2], *ser;
        void *whole = NULL;
        CssValueParse vp;

        css_value_parse_begin(&vp);
        d = css_value_parse(&vp, LXB_CSS_PROPERTY_GAP, GAP[i].v, strlen(GAP[i].v));
        if (GAP[i].ser == NULL) {
            CHECKF(d == NULL, "lexbor typed `gap: %s`, which Chrome 155 drops", GAP[i].v);
            css_value_parse_end(&vp);
            continue;
        }
        CHECKF(d != NULL, "lexbor refused `gap: %s`", GAP[i].v);
        for (k = 0; k < 2; k++) {
            const lxb_css_rule_declaration_t *ld;

            side[k] = css_value_parse_serialize(&vp, e->longhand(vp.mem, d->u.user, k), e->longhands[k],
                                                LXB_CSS_NUMBER_FORM_CSSOM);
            CHECKF(strcmp(side[k], k == 0 ? GAP[i].row : GAP[i].column) == 0,
                   "`gap: %s` set longhand %zu to `%s`", GAP[i].v, k, side[k]);
            ld = css_value_parse(&vp, e->longhands[k], side[k], strlen(side[k]));
            CHECKF(ld != NULL, "the longhand value `%s` of `gap: %s` does not parse back", side[k], GAP[i].v);
            parsed[k] = ld->u.user;
        }
        CHECK(e->compose(vp.mem, parsed, &whole) == LXB_STATUS_OK && whole != NULL,
              "the longhands of one gap value did not compose");
        ser = css_value_parse_serialize(&vp, whole, LXB_CSS_PROPERTY_GAP, LXB_CSS_NUMBER_FORM_CSSOM);
        CHECKF(strcmp(ser, GAP[i].ser) == 0, "`gap: %s` composed back as `%s`, not Chrome 155's `%s`", GAP[i].v,
               ser, GAP[i].ser);
        free(ser);
        free(side[0]);
        free(side[1]);
        css_value_parse_end(&vp);
    }
    for (i = 0; i < COUNTOF(PAIR); i++) {
        const lxb_css_rule_declaration_t *r, *c;
        const void *parsed[2];
        void *whole = NULL;
        CssValueParse vp;

        css_value_parse_begin(&vp);
        r = css_value_parse(&vp, LXB_CSS_PROPERTY_ROW_GAP, PAIR[i].row, strlen(PAIR[i].row));
        c = css_value_parse(&vp, LXB_CSS_PROPERTY_COLUMN_GAP, PAIR[i].column, strlen(PAIR[i].column));
        CHECKF(r != NULL && c != NULL, "lexbor refused `row-gap: %s` or `column-gap: %s`", PAIR[i].row,
               PAIR[i].column);
        parsed[0] = r->u.user;
        parsed[1] = c->u.user;
        CHECK(e->compose(vp.mem, parsed, &whole) == LXB_STATUS_OK, "gap's composer ran out of memory");
        if (PAIR[i].ser == NULL) {
            CHECKF(whole == NULL, "`row-gap: %s; column-gap: %s` composed into a gap, which Chrome 155 does not "
                   "write", PAIR[i].row, PAIR[i].column);
        } else {
            char *ser;

            CHECKF(whole != NULL, "`row-gap: %s; column-gap: %s` did not compose", PAIR[i].row, PAIR[i].column);
            ser = css_value_parse_serialize(&vp, whole, LXB_CSS_PROPERTY_GAP, LXB_CSS_NUMBER_FORM_CSSOM);
            CHECKF(strcmp(ser, PAIR[i].ser) == 0, "`row-gap: %s; column-gap: %s` composed as `%s`, not `%s`",
                   PAIR[i].row, PAIR[i].column, ser, PAIR[i].ser);
            free(ser);
        }
        css_value_parse_end(&vp);
    }
    for (i = 0; i < COUNTOF(ALIAS); i++) {
        lxb_css_parser_t *parser = lxb_css_parser_create();
        lxb_css_memory_t *mem = lxb_css_memory_create();
        lxb_css_rule_declaration_list_t *list;
        const lxb_css_rule_declaration_t *d;
        char buf[64] = "";

        CHECK(parser != NULL && lxb_css_parser_init(parser, NULL) == LXB_STATUS_OK &&
              mem != NULL && lxb_css_memory_init(mem, 64) == LXB_STATUS_OK, "a test CSS parser was not created");
        lxb_css_parser_memory_set(parser, mem);
        list = lxb_css_declaration_list_parse(parser, (const lxb_char_t *)ALIAS[i].decl, strlen(ALIAS[i].decl));
        CHECKF(list != NULL && list->first != NULL, "lexbor parsed no declaration from `%s`", ALIAS[i].decl);
        d = (const lxb_css_rule_declaration_t *)list->first;
        CHECKF(d->type == ALIAS[i].id, "`%s` was not parsed as the property its name aliases", ALIAS[i].decl);
        CHECK(lxb_css_property_serialize(d->u.user, d->type, css_serialize_test_cb, buf) == LXB_STATUS_OK,
              "lexbor could not serialize an aliased declaration");
        CHECKF(strcmp(buf, ALIAS[i].ser) == 0, "`%s` serialized as `%s`", ALIAS[i].decl, buf);
        lxb_css_parser_memory_set(parser, NULL);
        lxb_css_memory_destroy(mem, true);
        lxb_css_parser_destroy(parser, true);
    }
    /* lexbor's registry answers an alias of each property it types, as the engine's table states it. */
    {
        const char *alias, *target;

        for (k = 0; (alias = css_legacy_name_alias_at(k, &target)) != NULL; k++) {
            const lxb_css_entry_data_t *typed = lxb_css_property_by_name((const lxb_char_t *)target, strlen(target));

            CHECKF(typed == lxb_css_property_by_name((const lxb_char_t *)alias, strlen(alias)),
                   "lexbor's registry does not answer `%s` as `%s`; run engine/lexbor/utils/lexbor/css/names.py", alias, target);
        }
    }
}

TF_SELFTEST(css_gap_selftest);

/* css-cascade-5 §7.3 "Explicit Defaulting" over every shorthand row of lexbor's registry: a CSS-wide keyword is
   the whole declaration, so it serializes as that keyword alone, parses back as the same declaration, and sets
   every longhand to it. A declaration that does not read back as itself is dropped by every read of the block
   that holds it and refused by `CSS.supports`. */
static void css_shorthand_wide_selftest(void)
{
    static const char *const WIDE[] = { "initial", "inherit", "unset", "revert" };
    uintptr_t id;
    size_t i, k;

    for (id = LXB_CSS_PROPERTY__CUSTOM + 1; id < LXB_CSS_PROPERTY__LAST_ENTRY; id++) {
        const lxb_css_entry_data_t *e = lxb_css_property_by_id(id);

        if (e->longhands == NULL) continue;
        for (i = 0; i < COUNTOF(WIDE); i++) {
            const lxb_css_rule_declaration_t *d;
            CssValueParse vp;
            char *ser;

            css_value_parse_begin(&vp);
            d = css_value_parse(&vp, id, WIDE[i], strlen(WIDE[i]));
            CHECKF(d != NULL, "lexbor refused `%s: %s`", (const char *)e->name, WIDE[i]);
            ser = css_value_parse_serialize(&vp, d->u.user, id, LXB_CSS_NUMBER_FORM_CSSOM);
            CHECKF(strcmp(ser, WIDE[i]) == 0, "`%s: %s` serialized as `%s`, which is not the keyword alone",
                   (const char *)e->name, WIDE[i], ser);
            CHECKF(css_value_parse(&vp, id, ser, strlen(ser)) != NULL, "`%s: %s` does not parse back",
                   (const char *)e->name, ser);
            free(ser);
            for (k = 0; k < e->longhands_length; k++) {
                char *side = css_value_parse_serialize(&vp, e->longhand(vp.mem, d->u.user, k), e->longhands[k],
                                                       LXB_CSS_NUMBER_FORM_CSSOM);

                CHECKF(strcmp(side, WIDE[i]) == 0, "`%s: %s` set longhand %zu to `%s`", (const char *)e->name,
                       WIDE[i], k, side);
                free(side);
            }
            css_value_parse_end(&vp);
        }
    }
}

TF_SELFTEST(css_shorthand_wide_selftest);

/* css-box-4 §3.2 and §4.2's `margin` and `padding` as lexbor registry rows: each longhand by CSS 2.1 §8.3's
   rotation, and the longhands composed back into CSSOM §6.7.2's shortest value, as Chrome 155.0.8059.84's
   style.getPropertyValue gives each; `ser` NULL is a value Chrome drops. */
static void css_four_side_selftest(void)
{
    static const struct { uintptr_t id; const char *v; const char *ser; } ROW[] = {
        { LXB_CSS_PROPERTY_MARGIN, "1px 2px 1px 2px", "1px 2px" },
        { LXB_CSS_PROPERTY_MARGIN, "1px 2px 3px 2px", "1px 2px 3px" },
        { LXB_CSS_PROPERTY_MARGIN, "1px 1px 1px 1px", "1px" },
        { LXB_CSS_PROPERTY_MARGIN, "auto 1px auto", "auto 1px" },
        { LXB_CSS_PROPERTY_MARGIN, "inherit", "inherit" },
        { LXB_CSS_PROPERTY_PADDING, "calc(-1px)", "calc(-1px)" },
        { LXB_CSS_PROPERTY_MARGIN, "calc(1px) 2px calc(1px) 2px", "calc(1px) 2px" },
        { LXB_CSS_PROPERTY_MARGIN, "calc(1px) calc(1px)", "calc(1px)" },
        /* A unitless zero is the `<length>` 0px (css6-chrome/zero-chrome155.txt). */
        { LXB_CSS_PROPERTY_MARGIN, "0", "0px" },
        { LXB_CSS_PROPERTY_MARGIN, "0 0px", "0px" },
        { LXB_CSS_PROPERTY_PADDING, "0 1px", "0px 1px" },
        { LXB_CSS_PROPERTY_MARGIN, "inherit 1px", NULL },
        { LXB_CSS_PROPERTY_MARGIN, "1px inherit", NULL },
        { LXB_CSS_PROPERTY_MARGIN, "1px 2px 3px 4px 5px", NULL },
        { LXB_CSS_PROPERTY_PADDING, "-1px", NULL },
        { LXB_CSS_PROPERTY_PADDING, "1px -2px", NULL },
        { LXB_CSS_PROPERTY_PADDING, "auto", NULL },
    };
    size_t i, k;

    for (i = 0; i < COUNTOF(ROW); i++) {
        const lxb_css_entry_data_t *e = lxb_css_property_by_id(ROW[i].id);
        const void *parsed[4];
        void *whole = NULL;
        char *side[4], *ser;
        CssValueParse vp;
        const lxb_css_rule_declaration_t *d;

        CHECK(e != NULL && e->longhands_length == 4 && e->longhand != NULL && e->compose != NULL,
              "margin or padding is no four-longhand registry row");
        css_value_parse_begin(&vp);
        d = css_value_parse(&vp, ROW[i].id, ROW[i].v, strlen(ROW[i].v));
        if (ROW[i].ser == NULL) {
            CHECKF(d == NULL, "lexbor typed `%s: %s`, which Chrome 155 drops", (const char *)e->name, ROW[i].v);
            css_value_parse_end(&vp);
            continue;
        }
        CHECKF(d != NULL, "lexbor refused `%s: %s`", (const char *)e->name, ROW[i].v);
        for (k = 0; k < 4; k++) {
            void *lv = e->longhand(vp.mem, d->u.user, k);

            CHECK(lv != NULL, "a four-side longhand was not created");
            side[k] = css_value_parse_serialize(&vp, lv, e->longhands[k], LXB_CSS_NUMBER_FORM_CSSOM);
        }
        for (k = 0; k < 4; k++) {
            const lxb_css_rule_declaration_t *ld = css_value_parse(&vp, e->longhands[k], side[k], strlen(side[k]));

            CHECKF(ld != NULL, "the longhand value `%s` of `%s: %s` does not parse back", side[k],
                   (const char *)e->name,
                   ROW[i].v);
            parsed[k] = ld->u.user;
        }
        CHECK(e->compose(vp.mem, parsed, &whole) == LXB_STATUS_OK && whole != NULL,
              "four longhands of one shorthand value did not compose");
        ser = css_value_parse_serialize(&vp, whole, ROW[i].id, LXB_CSS_NUMBER_FORM_CSSOM);
        CHECKF(strcmp(ser, ROW[i].ser) == 0, "`%s: %s` composed back as `%s`, not Chrome 155's `%s`",
               (const char *)e->name,
               ROW[i].v, ser, ROW[i].ser);
        free(ser);
        for (k = 0; k < 4; k++) free(side[k]);
        css_value_parse_end(&vp);
    }
}

TF_SELFTEST(css_four_side_selftest);

/* css-fonts-4 §2.8's synthesis longhands and §2.8.5's `font-synthesis` shorthand as lexbor registry rows, as Chrome
   155.0.8059.84 gives each (css7-chrome/fs-chrome155.txt, fso-chrome155.txt): a shorthand value through its three
   longhands and back, a longhand triple composed, and each longhand's own grammar. `ser` NULL is a value or
   triple Chrome does not write as `font-synthesis`. */
static void css_font_synthesis_selftest(void)
{
    static const struct { const char *v, *w, *s, *sc, *ser; } FS[] = {
        { "none", "none", "none", "none", "none" }, { "weight", "auto", "none", "none", "weight" },
        { "style", "none", "auto", "none", "style" }, { "small-caps", "none", "none", "auto", "small-caps" },
        { "style weight", "auto", "auto", "none", "weight style" }, { "WEIGHT", "auto", "none", "none", "weight" },
        { "small-caps style weight", "auto", "auto", "auto", "weight style small-caps" },
        { "inherit", "inherit", "inherit", "inherit", "inherit" },
        { "position", NULL, NULL, NULL, NULL }, { "weight style small-caps position", NULL, NULL, NULL, NULL },
        { "weight weight", NULL, NULL, NULL, NULL }, { "none weight", NULL, NULL, NULL, NULL },
        { "auto", NULL, NULL, NULL, NULL }, { "weight, style", NULL, NULL, NULL, NULL },
        { "weight inherit", NULL, NULL, NULL, NULL }, { "oblique-only", NULL, NULL, NULL, NULL },
    };
    static const struct { const char *w, *s, *sc, *ser; } TRIPLE[] = {
        { "none", "auto", "auto", "style small-caps" }, { "none", "none", "none", "none" },
        { "auto", "auto", "auto", "weight style small-caps" }, { "auto", "none", "auto", "weight small-caps" },
        { "NONE", "Auto", "auto", "style small-caps" }, { "inherit", "inherit", "inherit", "inherit" },
        { "initial", "auto", "auto", NULL }, { "inherit", "none", "none", NULL },
    };
    static const struct { uintptr_t id; const char *v; bool ok; } LONGHAND[] = {
        { LXB_CSS_PROPERTY_FONT_SYNTHESIS_WEIGHT, "auto", true },
        { LXB_CSS_PROPERTY_FONT_SYNTHESIS_WEIGHT, "NONE", true },
        { LXB_CSS_PROPERTY_FONT_SYNTHESIS_WEIGHT, "auto none", false },
        { LXB_CSS_PROPERTY_FONT_SYNTHESIS_WEIGHT, "bold", false },
        { LXB_CSS_PROPERTY_FONT_SYNTHESIS_STYLE, "oblique-only", false },
        { LXB_CSS_PROPERTY_FONT_SYNTHESIS_SMALL_CAPS, "normal", false },
    };
    const lxb_css_entry_data_t *e = lxb_css_property_by_id(LXB_CSS_PROPERTY_FONT_SYNTHESIS);
    size_t i, k;

    CHECK(e->longhands_length == 3 && e->longhands[0] == LXB_CSS_PROPERTY_FONT_SYNTHESIS_WEIGHT &&
              e->longhands[1] == LXB_CSS_PROPERTY_FONT_SYNTHESIS_STYLE &&
              e->longhands[2] == LXB_CSS_PROPERTY_FONT_SYNTHESIS_SMALL_CAPS,
          "font-synthesis is no registry row over its three longhands");
    for (i = 0; i < COUNTOF(FS); i++) {
        const lxb_css_rule_declaration_t *d;
        const void *parsed[3];
        char *lh[3], *ser;
        void *whole = NULL;
        CssValueParse vp;

        css_value_parse_begin(&vp);
        d = css_value_parse(&vp, LXB_CSS_PROPERTY_FONT_SYNTHESIS, FS[i].v, strlen(FS[i].v));
        if (FS[i].ser == NULL) {
            CHECKF(d == NULL, "lexbor typed `font-synthesis: %s`, which Chrome 155 drops", FS[i].v);
            css_value_parse_end(&vp);
            continue;
        }
        CHECKF(d != NULL, "lexbor refused `font-synthesis: %s`", FS[i].v);
        for (k = 0; k < 3; k++) {
            const char *want = k == 0 ? FS[i].w : k == 1 ? FS[i].s : FS[i].sc;
            const lxb_css_rule_declaration_t *ld;

            lh[k] = css_value_parse_serialize(&vp, e->longhand(vp.mem, d->u.user, k), e->longhands[k],
                                              LXB_CSS_NUMBER_FORM_CSSOM);
            CHECKF(strcmp(lh[k], want) == 0, "`font-synthesis: %s` set longhand %zu to `%s`, not `%s`", FS[i].v, k,
                   lh[k], want);
            ld = css_value_parse(&vp, e->longhands[k], lh[k], strlen(lh[k]));
            CHECKF(ld != NULL, "the longhand value `%s` of `font-synthesis: %s` does not parse back", lh[k], FS[i].v);
            parsed[k] = ld->u.user;
        }
        CHECK(e->compose(vp.mem, parsed, &whole) == LXB_STATUS_OK && whole != NULL,
              "the longhands of one font-synthesis value did not compose");
        ser = css_value_parse_serialize(&vp, whole, LXB_CSS_PROPERTY_FONT_SYNTHESIS, LXB_CSS_NUMBER_FORM_CSSOM);
        CHECKF(strcmp(ser, FS[i].ser) == 0, "`font-synthesis: %s` composed back as `%s`, not Chrome 155's `%s`",
               FS[i].v, ser, FS[i].ser);
        free(ser);
        for (k = 0; k < 3; k++) free(lh[k]);
        css_value_parse_end(&vp);
    }
    for (i = 0; i < COUNTOF(TRIPLE); i++) {
        const char *v[3] = { TRIPLE[i].w, TRIPLE[i].s, TRIPLE[i].sc };
        const void *parsed[3];
        void *whole = NULL;
        CssValueParse vp;

        css_value_parse_begin(&vp);
        for (k = 0; k < 3; k++) {
            const lxb_css_rule_declaration_t *ld = css_value_parse(&vp, e->longhands[k], v[k], strlen(v[k]));

            CHECKF(ld != NULL, "lexbor refused the font-synthesis longhand value `%s`", v[k]);
            parsed[k] = ld->u.user;
        }
        CHECK(e->compose(vp.mem, parsed, &whole) == LXB_STATUS_OK, "font-synthesis's composer ran out of memory");
        if (TRIPLE[i].ser == NULL) {
            CHECKF(whole == NULL, "`%s %s %s` composed into a font-synthesis Chrome 155 does not write", v[0], v[1],
                   v[2]);
        } else {
            char *ser;

            CHECKF(whole != NULL, "`%s %s %s` did not compose", v[0], v[1], v[2]);
            ser = css_value_parse_serialize(&vp, whole, LXB_CSS_PROPERTY_FONT_SYNTHESIS, LXB_CSS_NUMBER_FORM_CSSOM);
            CHECKF(strcmp(ser, TRIPLE[i].ser) == 0, "`%s %s %s` composed as `%s`, not `%s`", v[0], v[1], v[2], ser,
                   TRIPLE[i].ser);
            free(ser);
        }
        css_value_parse_end(&vp);
    }
    for (i = 0; i < COUNTOF(LONGHAND); i++) {
        CssValueParse vp;
        bool typed;

        css_value_parse_begin(&vp);
        typed = css_value_parse(&vp, LONGHAND[i].id, LONGHAND[i].v, strlen(LONGHAND[i].v)) != NULL;
        CHECKF(typed == LONGHAND[i].ok, "`%s: %s` was %s, where Chrome 155 %s it",
               (const char *)lxb_css_property_by_id(LONGHAND[i].id)->name, LONGHAND[i].v,
               typed ? "typed" : "refused", LONGHAND[i].ok ? "takes" : "drops");
        css_value_parse_end(&vp);
    }
}

TF_SELFTEST(css_font_synthesis_selftest);

/* css-color-5 §7's light-dark() and CSS Color 4 §10.1's color() in lexbor's `<color>`: parsed and serialized as
   Chrome 155.0.8059.84's style.color gives each (css5-chrome/m1-light.txt, css6-chrome/fn-light-pref.txt; `ser`
   NULL is a value Chrome drops), and resolved by the used colour scheme, at any depth, with `currentcolor` the
   context's current colour. */
static void css_light_dark_selftest(void)
{
    static const struct { const char *v; const char *ser; } ROW[] = {
        { "light-dark(red, blue)", "light-dark(red, blue)" },
        { "light-dark(red,blue)", "light-dark(red, blue)" },
        { "LIGHT-DARK(red, blue)", "light-dark(red, blue)" },
        { "light-dark(currentcolor, transparent)", "light-dark(currentcolor, transparent)" },
        { "light-dark(light-dark(red, blue), green)", "light-dark(light-dark(red, blue), green)" },
        { "light-dark(Canvas, CanvasText)", "light-dark(canvas, canvastext)" },
        { "light-dark(#eee,#222)", "light-dark(rgb(238, 238, 238), rgb(34, 34, 34))" },
        /* CSS Color 4 §15.1's hex declared value (css6-chrome/hex-chrome155.txt). */
        { "#EEE", "rgb(238, 238, 238)" },
        { "#ff000080", "rgba(255, 0, 0, 0.5)" },
        { "#f008", "rgba(255, 0, 0, 0.533)" },
        { "#12345678", "rgba(18, 52, 86, 0.47)" },
        { "#000000ff", "rgb(0, 0, 0)" },
        { "#00000001", "rgba(0, 0, 0, 0.004)" },
        { "light-dark(red)", NULL },
        { "light-dark(red, blue, green)", NULL },
        /* CSS Color 4 §10.1's color(), Chrome 155's specified values (css6-chrome/fn-light-pref.txt). */
        { "color(display-p3 1 0 0)", "color(display-p3 1 0 0)" },
        { "color(srgb 50% 0 0)", "color(srgb 0.5 0 0)" },
        { "color(srgb 0.5 none 0 / 50%)", "color(srgb 0.5 none 0 / 0.5)" },
        { "COLOR(XYZ 0.1 0.2 0.3)", "color(xyz-d65 0.1 0.2 0.3)" },
        { "color(xyz-d65 1 1 1 / 2)", "color(xyz-d65 1 1 1)" },
        { "color(srgb 1 0 0 / none)", "color(srgb 1 0 0 / none)" },
        { "color(rec2020 -1 2 0.5)", "color(rec2020 -1 2 0.5)" },
        { "color(srgb 1.50 0.250 0)", "color(srgb 1.5 0.25 0)" },
        { "color(srgb 1e1 0 0)", "color(srgb 10 0 0)" },
        { "color(srgb-linear 0 0 0 / -1)", "color(srgb-linear 0 0 0 / 0)" },
        { "light-dark(color(srgb 1 0 0), red)", "light-dark(color(srgb 1 0 0), red)" },
        { "color(srgb 1,0,0)", NULL },
        { "color(srgb 1 0)", NULL },
        { "color(foo 1 0 0)", NULL },
        /* css-color-5 §3's color-mix(), Chrome 155's specified values (css6-chrome/fn-light-pref.txt). */
        { "color-mix(in srgb, red, blue)", "color-mix(in srgb, red, blue)" },
        { "color-mix(red, blue)", "color-mix(red, blue)" },
        { "color-mix(in oklab, red 30%, blue)", "color-mix(red 30%, blue 70%)" },
        { "color-mix(in hsl longer hue, red, blue)", "color-mix(in hsl longer hue, red, blue)" },
        { "color-mix(in hsl shorter hue, red, blue)", "color-mix(in hsl, red, blue)" },
        { "color-mix(in srgb, currentcolor 50%, red)", "color-mix(in srgb, currentcolor, red)" },
        { "COLOR-MIX(IN SRGB, RED, BLUE)", "color-mix(in srgb, red, blue)" },
        { "color-mix(in srgb, red 50%, blue 50%)", "color-mix(in srgb, red, blue)" },
        { "color-mix(in srgb, 30% red, blue)", "color-mix(in srgb, red 30%, blue 70%)" },
        { "color-mix(in srgb, red, blue 0%)", "color-mix(in srgb, red 100%, blue 0%)" },
        { "color-mix(in oklch, red, blue)", "color-mix(in oklch, red, blue)" },
        { "color-mix(in srgb, light-dark(red, blue), white)", "color-mix(in srgb, light-dark(red, blue), white)" },
        { "color-mix(in lab, red, blue)", "color-mix(in lab, red, blue)" },
        { "color-mix(in xyz, red, blue)", "color-mix(in xyz-d65, red, blue)" },
        { "color-mix(in srgb,red,blue)", "color-mix(in srgb, red, blue)" },
        { "color-mix(in srgb, red 0%, blue 0%)", "color-mix(in srgb, red 0%, blue 0%)" },
        { "color-mix(in srgb, red)", NULL },
        { "color-mix(in srgb, red, blue, green)", NULL },
        { "color-mix(in srgb, red 120%, blue)", NULL },
        { "color-mix(in srgb, red -1%, blue)", NULL },
    };
    static const struct { const char *v; CssColorScheme scheme; unsigned rgb; } USED[] = {
        { "light-dark(rgb(1, 2, 3), rgb(4, 5, 6))", CSS_COLOR_SCHEME_LIGHT, 0x010203 },
        { "light-dark(rgb(1, 2, 3), rgb(4, 5, 6))", CSS_COLOR_SCHEME_DARK, 0x040506 },
        { "light-dark(light-dark(red, blue), green)", CSS_COLOR_SCHEME_LIGHT, 0xff0000 },
        { "light-dark(green, light-dark(red, blue))", CSS_COLOR_SCHEME_DARK, 0x0000ff },
        { "light-dark(Canvas, CanvasText)", CSS_COLOR_SCHEME_DARK, 0xffffff },
        { "Canvas", CSS_COLOR_SCHEME_DARK, 0x121212 },
        { "light-dark(currentcolor, red)", CSS_COLOR_SCHEME_LIGHT, 0x0a0b0c },
        { "light-dark(red, color(srgb 0 0.5 1))", CSS_COLOR_SCHEME_DARK, 0x0080ff },
        /* Chrome 155: color(srgb 0.5 0 0.5), color(srgb 1 0.5 0.5) and color(srgb 0.3 0 0.7). */
        { "color-mix(in srgb, red, blue)", CSS_COLOR_SCHEME_LIGHT, 0x800080 },
        { "color-mix(in srgb, light-dark(red, blue), white)", CSS_COLOR_SCHEME_LIGHT, 0xff8080 },
        { "color-mix(in srgb, red calc(10% + 20%), blue)", CSS_COLOR_SCHEME_LIGHT, 0x4d00b3 },
        { "color-mix(in srgb, color-mix(in srgb, red, blue), light-dark(white, black))", CSS_COLOR_SCHEME_DARK,
          0x400040 },
    };
    const CssColor current =
        css_color_make(CSS_COLOR_SPACE_SRGB, 10 / 255.0, 11 / 255.0, 12 / 255.0, 1.0, 0u, false);
    size_t i;

    for (i = 0; i < COUNTOF(ROW); i++) {
        CssValueParse vp;
        const lxb_css_rule_declaration_t *d;
        char *ser;

        css_value_parse_begin(&vp);
        d = css_value_parse(&vp, LXB_CSS_PROPERTY_COLOR, ROW[i].v, strlen(ROW[i].v));
        if (ROW[i].ser == NULL) {
            CHECKF(d == NULL, "lexbor typed `color: %s`, which Chrome 155 drops", ROW[i].v);
            css_value_parse_end(&vp);
            continue;
        }
        CHECKF(d != NULL, "lexbor refused `color: %s`", ROW[i].v);
        ser = css_value_parse_serialize(&vp, d->u.user, LXB_CSS_PROPERTY_COLOR, LXB_CSS_NUMBER_FORM_CSSOM);
        CHECKF(strcmp(ser, ROW[i].ser) == 0, "`color: %s` serialized as `%s`, not Chrome 155's `%s`",
               ROW[i].v, ser, ROW[i].ser);
        free(ser);
        css_value_parse_end(&vp);
    }
    /* SVG 2 §13.2's `<paint>` takes the same `<color>`: Chrome 155 accepts color() and color-mix() in `fill`. */
    {
        CssValueParse vp;

        css_value_parse_begin(&vp);
        CHECK(css_value_parse(&vp, LXB_CSS_PROPERTY_FILL, "color-mix(in srgb, red, blue)", 29) != NULL,
              "lexbor's <paint> refused `fill: color-mix(in srgb, red, blue)`, which Chrome 155 accepts");
        css_value_parse_end(&vp);
    }
    {
        CssValueParse vp;
        const lxb_css_rule_declaration_t *d;
        char *ser;

        css_value_parse_begin(&vp);
        d = css_value_parse(&vp, LXB_CSS_PROPERTY_FILL, "color(display-p3 1 0 0)", 23);
        CHECK(d != NULL, "lexbor's <paint> refused `fill: color(display-p3 1 0 0)`, which Chrome 155 accepts");
        ser = css_value_parse_serialize(&vp, d->u.user, LXB_CSS_PROPERTY_FILL, LXB_CSS_NUMBER_FORM_CSSOM);
        CHECKF(strcmp(ser, "color(display-p3 1 0 0)") == 0, "`fill: color(display-p3 1 0 0)` serialized as `%s`",
               ser);
        free(ser);
        css_value_parse_end(&vp);
    }
    for (i = 0; i < COUNTOF(USED); i++) {
        CssColor c;
        unsigned got;

        CHECKF(css_color_parse_in(USED[i].v, strlen(USED[i].v), &current, USED[i].scheme, &c),
               "`%s` is not a <color>", USED[i].v);
        css_color_convert(&c, CSS_COLOR_SPACE_SRGB);
        got = (unsigned)lround(c.c[0] * 255) << 16 | (unsigned)lround(c.c[1] * 255) << 8 |
              (unsigned)lround(c.c[2] * 255);
        CHECKF(got == USED[i].rgb, "`%s` in the %s scheme resolved to #%06x, not #%06x", USED[i].v,
               USED[i].scheme == CSS_COLOR_SCHEME_DARK ? "dark" : "light", got, USED[i].rgb);
    }
}

TF_SELFTEST(css_light_dark_selftest);

/* css-lists-3 §3.4's `list-style-type` as a lexbor registry row over css-counter-styles-3 §5's `<counter-style>`,
   parsed and serialized as Chrome 155.0.8059.84's style.listStyleType gives each (css8-chrome/ls-chrome155.txt,
   ls2-chrome155.txt); `ser` NULL is a value Chrome drops. */
static void css_list_style_type_selftest(void)
{
    static const struct { const char *v; const char *ser; } ROW[] = {
        { "disc", "disc" }, { "DISC", "disc" }, { "upper-ROMAN", "upper-roman" },
        { "ethiopic-numeric", "ethiopic-numeric" }, { "HANGUL", "hangul" }, { "NKO-ORDINAL", "NKO-ORDINAL" },
        { "MyStyle", "MyStyle" }, { "Upper-Alpha-Legal", "Upper-Alpha-Legal" }, { "--foo", "--foo" },
        { "inside", "inside" }, { "AUTO", "AUTO" }, { "NONE", "none" }, { "inherit", "inherit" },
        { "\\61 bc", "abc" }, { "DIS\\43", "disc" }, { "\\31 a", "\\31 a" }, { "a\\ b", "a\\ b" },
        { "symbols(cyclic \"*\")", "symbols(cyclic \"*\")" }, { "SYMBOLS(CYCLIC '*')", "symbols(cyclic \"*\")" },
        { "symbols(\"a\" \"b\")", "symbols(\"a\" \"b\")" }, { "symbols(symbolic \"a\")", "symbols(\"a\")" },
        { "symbols(numeric \"0\" \"1\" )", "symbols(numeric \"0\" \"1\")" },
        { "symbols(fixed \"a\")", "symbols(fixed \"a\")" },
        { "symbols(alphabetic \"a\" \"b\")", "symbols(alphabetic \"a\" \"b\")" },
        { "symbols(\"\\41\")", "symbols(\"A\")" }, { "symbols(/**/cyclic/**/\"*\")", "symbols(cyclic \"*\")" },
        { "symbols(\"a\"", "symbols(\"a\")" }, { "'x'", "\"x\"" }, { "\"\"", "\"\"" },
        { "\"a\\\"b\"", "\"a\\\"b\"" }, { "\"unterminated", "\"unterminated\"" }, { "default", NULL },
        { "DEFAULT", NULL }, { "symbols(numeric \"0\")", NULL }, { "symbols(alphabetic \"a\")", NULL },
        { "symbols(url(a.png))", NULL }, { "symbols()", NULL }, { "symbols(cyclic)", NULL },
        { "symbols(\"a\" cyclic)", NULL }, { "symbols(cyclic cyclic \"a\")", NULL }, { "symbols(foo \"a\")", NULL },
        { "symbols(\"a\",\"b\")", NULL }, { "\"a\" \"b\"", NULL }, { "disc decimal", NULL }, { "1", NULL },
        { "-", NULL }, { "\"x\" none", NULL },
    };
    size_t i;

    for (i = 0; i < COUNTOF(ROW); i++) {
        CssValueParse vp;
        const lxb_css_rule_declaration_t *d;
        char *ser;

        css_value_parse_begin(&vp);
        d = css_value_parse(&vp, LXB_CSS_PROPERTY_LIST_STYLE_TYPE, ROW[i].v, strlen(ROW[i].v));
        if (ROW[i].ser == NULL) {
            CHECKF(d == NULL, "lexbor typed `list-style-type: %s`, which Chrome 155 drops", ROW[i].v);
            css_value_parse_end(&vp);
            continue;
        }
        CHECKF(d != NULL, "lexbor refused `list-style-type: %s`", ROW[i].v);
        ser = css_value_parse_serialize(&vp, d->u.user, LXB_CSS_PROPERTY_LIST_STYLE_TYPE, LXB_CSS_NUMBER_FORM_CSSOM);
        CHECKF(strcmp(ser, ROW[i].ser) == 0, "`list-style-type: %s` serialized as `%s`, not Chrome 155's `%s`",
               ROW[i].v, ser, ROW[i].ser);
        free(ser);
        css_value_parse_end(&vp);
    }
}

TF_SELFTEST(css_list_style_type_selftest);

/* css-lists-3 §3.5's `list-style-position` as a lexbor keyword row, as Chrome 155.0.8059.84 reads each
   (css8-chrome/ls-chrome155.txt); `ser` NULL is a value Chrome drops. */
static void css_list_style_position_selftest(void)
{
    static const struct { const char *v; const char *ser; } ROW[] = {
        { "inside", "inside" }, { "INSIDE", "inside" }, { "outside", "outside" }, { "inherit", "inherit" },
        { "none", NULL }, { "inside outside", NULL }, { "disc", NULL },
    };
    size_t i;

    for (i = 0; i < COUNTOF(ROW); i++) {
        CssValueParse vp;
        const lxb_css_rule_declaration_t *d;
        char *ser;

        css_value_parse_begin(&vp);
        d = css_value_parse(&vp, LXB_CSS_PROPERTY_LIST_STYLE_POSITION, ROW[i].v, strlen(ROW[i].v));
        if (ROW[i].ser == NULL) {
            CHECKF(d == NULL, "lexbor typed `list-style-position: %s`, which Chrome 155 drops", ROW[i].v);
            css_value_parse_end(&vp);
            continue;
        }
        CHECKF(d != NULL, "lexbor refused `list-style-position: %s`", ROW[i].v);
        ser = css_value_parse_serialize(&vp, d->u.user, LXB_CSS_PROPERTY_LIST_STYLE_POSITION,
                                        LXB_CSS_NUMBER_FORM_CSSOM);
        CHECKF(strcmp(ser, ROW[i].ser) == 0, "`list-style-position: %s` serialized as `%s`, not `%s`", ROW[i].v,
               ser, ROW[i].ser);
        free(ser);
        css_value_parse_end(&vp);
    }
}

TF_SELFTEST(css_list_style_position_selftest);

/* css-values-4 §8.3's `<position>` (css-transforms-2 §9's `perspective-origin`) and css-backgrounds-3 §2.6's
   `<bg-position>#` (`background-position`) as lexbor rows, as Chrome 155.0.8059.84 reads each
   (css9-chrome/pos-chrome155.txt); `ser` NULL is a value Chrome drops. */
typedef struct { const char *v; const char *ser; } TfPositionRow;

static void css_position_rows(uintptr_t id, const char *name, const TfPositionRow *row, size_t n)
{
    size_t i;

    for (i = 0; i < n; i++) {
        CssValueParse vp;
        const lxb_css_rule_declaration_t *d;
        char *ser;

        css_value_parse_begin(&vp);
        d = css_value_parse(&vp, id, row[i].v, strlen(row[i].v));
        if (row[i].ser == NULL) {
            CHECKF(d == NULL, "lexbor typed `%s: %s`, which Chrome 155 drops", name, row[i].v);
            css_value_parse_end(&vp);
            continue;
        }
        CHECKF(d != NULL, "lexbor refused `%s: %s`", name, row[i].v);
        ser = css_value_parse_serialize(&vp, d->u.user, id, LXB_CSS_NUMBER_FORM_CSSOM);
        CHECKF(strcmp(ser, row[i].ser) == 0, "`%s: %s` serialized as `%s`, not Chrome 155's `%s`", name, row[i].v,
               ser, row[i].ser);
        free(ser);
        css_value_parse_end(&vp);
    }
}

static void css_position_selftest(void)
{
    static const TfPositionRow PERSPECTIVE_ORIGIN[] = {
        { "left", "left center" }, { "right", "right center" }, { "top", "center top" },
        { "bottom", "center bottom" }, { "center", "center center" }, { "10px", "10px center" },
        { "50%", "50% center" }, { "LEFT", "left center" }, { "left top", "left top" }, { "top left", "left top" },
        { "center top", "center top" }, { "top center", "center top" }, { "left center", "left center" },
        { "center center", "center center" }, { "10px 20px", "10px 20px" }, { "10px top", "10px top" },
        { "left 10px", "left 10px" }, { "top 10px", NULL }, { "center 10px", "center 10px" },
        { "10px center", "10px center" }, { "left 10px top 20px", "left 10px top 20px" },
        { "top 20px left 10px", "left 10px top 20px" }, { "right 10px bottom 20%", "right 10px bottom 20%" },
        { "left 10px top", NULL }, { "top left 10px", NULL }, { "left top 10px", NULL },
        { "center left 10px", NULL }, { "left 10px center", NULL }, { "right 5px top", NULL },
        { "10px 20px 30px", NULL }, { "left left", NULL }, { "top bottom", NULL },
        { "calc(10px + 5%) top", "calc(5% + 10px) top" }, { "left calc(1em)", "left calc(1em)" },
        { "0 0", "0px 0px" }, { "0px 0%", "0px 0%" }, { "10.0px 1e1%", "10px 10%" }, { "+5px -3px", "5px -3px" },
        { "left inherit", NULL }, { "bottom right 5px", NULL }, { "right top 5px", NULL },
        { "inherit", "inherit" }, { "", NULL },
    };
    static const TfPositionRow BACKGROUND_POSITION[] = {
        { "left", "left center" }, { "right", "right center" }, { "top", "center top" },
        { "bottom", "center bottom" }, { "center", "center center" }, { "10px", "10px center" },
        { "50%", "50% center" }, { "LEFT", "left center" }, { "left top", "left top" }, { "top left", "left top" },
        { "center top", "center top" }, { "top center", "center top" }, { "left center", "left center" },
        { "center center", "center center" }, { "10px 20px", "10px 20px" }, { "10px top", "10px top" },
        { "left 10px", "left 10px" }, { "top 10px", NULL }, { "center 10px", "center 10px" },
        { "10px center", "10px center" }, { "left 10px top 20px", "left 10px top 20px" },
        { "top 20px left 10px", "left 10px top 20px" }, { "right 10px bottom 20%", "right 10px bottom 20%" },
        { "left 10px top", "left 10px top" }, { "top left 10px", "left 10px top" },
        { "left top 10px", "left top 10px" }, { "center left 10px", "left 10px center" },
        { "left 10px center", "left 10px center" }, { "right 5px top", "right 5px top" }, { "10px 20px 30px", NULL },
        { "left left", NULL }, { "top bottom", NULL }, { "calc(10px + 5%) top", "calc(5% + 10px) top" },
        { "left calc(1em)", "left calc(1em)" }, { "0 0", "0px 0px" }, { "0px 0%", "0px 0%" },
        { "10.0px 1e1%", "10px 10%" }, { "+5px -3px", "5px -3px" }, { "left inherit", NULL },
        { "bottom right 5px", "right 5px bottom" }, { "right top 5px", "right top 5px" },
        { "left 10px top, right", "left 10px top, right center" }, { "center,top 5px", NULL },
        { "left 10px top 20px , 50%", "left 10px top 20px, 50% center" }, { ", left", NULL }, { "left,", NULL },
        { "initial", "initial" }, { "left, inherit", NULL },
    };

    css_position_rows(LXB_CSS_PROPERTY_PERSPECTIVE_ORIGIN, "perspective-origin", PERSPECTIVE_ORIGIN,
                      COUNTOF(PERSPECTIVE_ORIGIN));
    css_position_rows(LXB_CSS_PROPERTY_BACKGROUND_POSITION, "background-position", BACKGROUND_POSITION,
                      COUNTOF(BACKGROUND_POSITION));
}

TF_SELFTEST(css_position_selftest);

/* lexbor's `<length-percentage>` state reads a math function (css-values-4 §10) into a typed value, refuses
   one whose §10.9 type does not match, and serializes the tree it kept by §10.13. */
static void css_math_property_selftest(void)
{
    static const struct { uintptr_t id; const char *v; const char *ser; const char *why; } ROW[] = {
        { LXB_CSS_PROPERTY_WIDTH, "calc(50% * 2 - 10px)", "calc((2 * 50%) - 10px)",
          "§10.13 sorts a Product's number before its percentage and writes a Negate child of a Sum as ` - `" },
        { LXB_CSS_PROPERTY_WIDTH, "min(320px, 100% - 568px)", "min(320px, 100% - 568px)",
          "§10.13 writes a function root by name and strips each argument's parentheses" },
        { LXB_CSS_PROPERTY_WIDTH, "calc(1px + 2em)", "calc(2em + 1px)",
          "§10.13 sorts a Sum's dimensions by unit, ASCII case-insensitively" },
        { LXB_CSS_PROPERTY_FONT_SIZE, "calc(-5px)", "calc(-5px)",
          "§10.12 checks a math function's range on its result, so a negative one is no parse error" },
        { LXB_CSS_PROPERTY_WIDTH, "calc(1px + 1s)", NULL, "§10.9: a sum of a length and a time is failure" },
        { LXB_CSS_PROPERTY_WIDTH, "calc(2)", NULL, "§10.9: a <number> matches no <length-percentage>" },
        { LXB_CSS_PROPERTY_WIDTH, "calc(1px) 2px", NULL, "a math function is one component value" },
        { LXB_CSS_PROPERTY_FLEX_GROW, "calc(2)", "calc(2)",
          "css-flexbox-1 §7.2.1 \"The flex-grow property\"'s <number [0,∞]> reads a math function" },
        { LXB_CSS_PROPERTY_FLEX_SHRINK, "calc(-1)", "calc(-1)",
          "§10.12 checks a <number [0,∞]> math function's range on its result" },
        { LXB_CSS_PROPERTY_STROKE_MITERLIMIT, "calc(4)", "calc(4)",
          "SVG 2 §13.5.5's <number> reads a math function" },
        { LXB_CSS_PROPERTY_FLEX_GROW, "calc(1px)", NULL, "§10.9: a <length> matches no <number>" },
        { LXB_CSS_PROPERTY_FLEX_SHRINK, "calc(50%)", NULL, "§10.9: a <percentage> matches no <number>" },
        { LXB_CSS_PROPERTY_STROKE_MITERLIMIT, "calc(1 + 1s)", NULL, "§10.9: a sum of a number and a time is failure" },
        { LXB_CSS_PROPERTY_ORDER, "calc(2)", "calc(2)", "an <integer> row reads a math function" },
        { LXB_CSS_PROPERTY_Z_INDEX, "calc(-3)", "calc(-3)", "z-index's <integer> reads a math function" },
        { LXB_CSS_PROPERTY_Z_INDEX, "calc(1px)", NULL, "§10.9: a <length> matches no <integer>" },
        { LXB_CSS_PROPERTY_LETTER_SPACING, "calc(-2px)", "calc(-2px)",
          "letter-spacing's <length> reads a math function" },
        { LXB_CSS_PROPERTY_WORD_SPACING, "calc(50%)", "calc(50%)",
          "word-spacing's <length-percentage> reads a math function" },
    };
    size_t i;

    for (i = 0; i < COUNTOF(ROW); i++) {
        CssValueParse vp;
        const lxb_css_rule_declaration_t *d;
        char *ser;

        css_value_parse_begin(&vp);
        d = css_value_parse(&vp, ROW[i].id, ROW[i].v, strlen(ROW[i].v));
        if (ROW[i].ser == NULL) {
            CHECKF(d == NULL, "lexbor typed `%s`, which it must refuse: %s", ROW[i].v, ROW[i].why);
            css_value_parse_end(&vp);
            continue;
        }
        CHECKF(d != NULL, "lexbor refused `%s`, a math function its state must read: %s", ROW[i].v, ROW[i].why);
        ser = css_value_parse_serialize(&vp, d->u.user, ROW[i].id, LXB_CSS_NUMBER_FORM_CSSOM);
        CHECKF(strcmp(ser, ROW[i].ser) == 0, "lexbor serialized `%s` as `%s`, not `%s`: %s", ROW[i].v, ser,
               ROW[i].ser, ROW[i].why);
        free(ser);
        css_value_parse_end(&vp);
    }
}

TF_SELFTEST(css_math_property_selftest);
