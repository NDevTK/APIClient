/* See core/fonts/font_features.h. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_font_settings.h"
#include "core/fonts/font_features.h"

typedef struct { hb_feature_t *v; unsigned n, cap; } FontFeatureList;

static void ff_add_tag(FontFeatureList *l, hb_tag_t tag, uint32_t value)
{
    if (l->n == l->cap) {
        hb_feature_t *grown = lexbor_realloc(l->v, (l->cap = l->cap ? 2 * l->cap : 8) * sizeof *grown);

        CHECK(grown != NULL, "out of memory listing the OpenType features of a style");
        l->v = grown;
    }
    l->v[l->n++] = (hb_feature_t){ tag, value, HB_FEATURE_GLOBAL_START, HB_FEATURE_GLOBAL_END };
}

static void ff_add(FontFeatureList *l, const char tag[4], uint32_t value)
{
    ff_add_tag(l, HB_TAG(tag[0], tag[1], tag[2], tag[3]), value);
}

/* Whether a computed list value holds the keyword `word`. */
static bool ff_has(const char *list, const char *word)
{
    size_t n = strlen(word);
    const char *p;

    for (p = strstr(list, word); p != NULL; p = strstr(p + 1, word))
        if ((p == list || p[-1] == ' ') && (p[n] == '\0' || p[n] == ' ')) return true;
    return false;
}

/* css-fonts-4 §6.4 "Ligatures: the font-variant-ligatures property". Under `normal`, SVG 2 §13.10.2's
   `text-rendering: optimizeSpeed` turns the default ligatures off; css-text-4 §8.2 asks for no optional ligature under
   a letter spacing, whatever this property says. */
static void ff_ligatures(FontFeatureList *l, lxb_dom_element_t *style)
{
    char *v = css_computed_value(style, "font-variant-ligatures");
    bool spaced = css_letter_spacing_px(style).px != 0.0, none = strcmp(v, "none") == 0;
    bool speed = css_computed_keyword_is(style, "text-rendering", CSS_KEYWORD_OPTIMIZESPEED);

    if (spaced || none || ff_has(v, "no-common-ligatures") || (speed && !ff_has(v, "common-ligatures"))) {
        ff_add(l, "liga", 0);
        ff_add(l, "clig", 0);
    }
    if (!spaced && ff_has(v, "discretionary-ligatures")) ff_add(l, "dlig", 1);
    if (!spaced && ff_has(v, "historical-ligatures")) ff_add(l, "hlig", 1);
    if (spaced || none || ff_has(v, "no-contextual") || (speed && !ff_has(v, "contextual"))) ff_add(l, "calt", 0);
    free(v);
}

hb_feature_t *font_features_of(lxb_dom_element_t *style, CssKeyword caps, unsigned *n)
{
    /* css-fonts-4 §6.10 "East Asian text rendering: the font-variant-east-asian property" and §6.7 "Numerical
       formatting: the font-variant-numeric property", one feature a term. */
    static const struct { const char *property, *term, *tag; } TERM[] = {
        { "font-variant-east-asian", "jis78", "jp78" }, { "font-variant-east-asian", "jis83", "jp83" },
        { "font-variant-east-asian", "jis90", "jp90" }, { "font-variant-east-asian", "jis04", "jp04" },
        { "font-variant-east-asian", "simplified", "smpl" }, { "font-variant-east-asian", "traditional", "trad" },
        { "font-variant-east-asian", "full-width", "fwid" },
        { "font-variant-east-asian", "proportional-width", "pwid" }, { "font-variant-east-asian", "ruby", "ruby" },
        { "font-variant-numeric", "lining-nums", "lnum" }, { "font-variant-numeric", "oldstyle-nums", "onum" },
        { "font-variant-numeric", "proportional-nums", "pnum" }, { "font-variant-numeric", "tabular-nums", "tnum" },
        { "font-variant-numeric", "stacked-fractions", "afrc" },
        { "font-variant-numeric", "diagonal-fractions", "frac" }, { "font-variant-numeric", "ordinal", "ordn" },
        { "font-variant-numeric", "slashed-zero", "zero" },
    };
    FontFeatureList l = { NULL, 0, 0 };
    char *v = NULL;
    size_t i, at = 0;
    uint32_t tag;
    double value;

    /* css-fonts-4 §6.6 "Capitalization: the font-variant-caps property". */
    if (caps == CSS_KEYWORD_SMALL_CAPS || caps == CSS_KEYWORD_ALL_SMALL_CAPS) ff_add(&l, "smcp", 1);
    if (caps == CSS_KEYWORD_ALL_SMALL_CAPS) ff_add(&l, "c2sc", 1);
    if (caps == CSS_KEYWORD_PETITE_CAPS || caps == CSS_KEYWORD_ALL_PETITE_CAPS) ff_add(&l, "pcap", 1);
    if (caps == CSS_KEYWORD_ALL_PETITE_CAPS) ff_add(&l, "c2pc", 1);
    if (caps == CSS_KEYWORD_UNICASE) ff_add(&l, "unic", 1);
    if (caps == CSS_KEYWORD_TITLING_CAPS) ff_add(&l, "titl", 1);
    if (css_computed_keyword_is(style, "font-kerning", CSS_KEYWORD_NONE)) ff_add(&l, "kern", 0);
    ff_ligatures(&l, style);
    for (i = 0; i < sizeof TERM / sizeof TERM[0]; i++) {
        if (i == 0 || strcmp(TERM[i].property, TERM[i - 1].property) != 0) {
            free(v);
            v = css_computed_value(style, TERM[i].property);
        }
        if (strcmp(v, "normal") != 0 && ff_has(v, TERM[i].term)) ff_add(&l, TERM[i].tag, 1);
    }
    free(v);
    /* css-fonts-4 §6.5 "Subscript and superscript forms: the font-variant-position property", which Chrome 159
       synthesizes for no font. */
    if (css_computed_keyword_is(style, "font-variant-position", CSS_KEYWORD_SUB)) ff_add(&l, "subs", 1);
    if (css_computed_keyword_is(style, "font-variant-position", CSS_KEYWORD_SUPER)) ff_add(&l, "sups", 1);
    v = css_computed_value(style, "font-feature-settings");
    while (css_font_settings_next(v, &at, &tag, &value)) ff_add_tag(&l, tag, (uint32_t)(int64_t)value);
    free(v);
    *n = l.n;
    return l.v;
}
