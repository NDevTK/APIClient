/* css_font_variant — see css_font_variant.h for the contract. */
#include <stdbool.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_font_variant.h"

/* The most terms one value holds: `font-variant-alternates` with `historical-forms` and its six functions. */
#define FV_MAX_TERMS 7

/* The terms of each value in the order Chrome 159 computes them, mutually exclusive terms beside each other. A
   functional term is named without its parenthesis. */
/* css-fonts-4 §6.4 "Ligatures: the font-variant-ligatures property" */
static const char *const FV_LIGATURES[] = {
    "common-ligatures", "no-common-ligatures", "discretionary-ligatures", "no-discretionary-ligatures",
    "historical-ligatures", "no-historical-ligatures", "contextual", "no-contextual", NULL };
/* css-fonts-4 §6.7 "Numerical formatting: the font-variant-numeric property" */
static const char *const FV_NUMERIC[] = {
    "lining-nums", "oldstyle-nums", "proportional-nums", "tabular-nums", "diagonal-fractions",
    "stacked-fractions", "ordinal", "slashed-zero", NULL };
/* css-fonts-4 §6.10 "East Asian text rendering: the font-variant-east-asian property" */
static const char *const FV_EAST_ASIAN[] = {
    "jis78", "jis83", "jis90", "jis04", "simplified", "traditional", "full-width", "proportional-width",
    "ruby", NULL };
/* css-fonts-4 §6.8 "Alternates and Swashes: the font-variant-alternates property" */
static const char *const FV_ALTERNATES[] = {
    "stylistic", "historical-forms", "swash", "ornaments", "annotation", "styleset", "character-variant", NULL };

/* One past the last byte of the term at `p`: the next space outside a function's parentheses. A CSS escape's
   backslash takes the byte after it with it. */
static const char *fv_term_end(const char *p)
{
    unsigned depth = 0;

    for (; *p != '\0'; p++) {
        if (*p == '\\' && p[1] != '\0') { p++; continue; }
        if (*p == '(') depth++;
        else if (*p == ')') { DCHECK(depth > 0, "a font-variant term closes a function it did not open"); depth--; }
        else if (*p == ' ' && depth == 0) break;
    }
    DCHECK(depth == 0, "a font-variant term ended inside a function");
    return p;
}

char *css_font_variant_computed(CssPropertyId id, char *spec)
{
    const char *const *order = NULL;
    const char *term[FV_MAX_TERMS], *p, *e;
    size_t len[FV_MAX_TERMS];
    unsigned n = 0, off = 0, i, k;
    char *out, *w;

    switch (id) {
    case CSS_PROPERTY_FONT_VARIANT_LIGATURES: order = FV_LIGATURES; break;
    case CSS_PROPERTY_FONT_VARIANT_NUMERIC: order = FV_NUMERIC; break;
    case CSS_PROPERTY_FONT_VARIANT_EAST_ASIAN: order = FV_EAST_ASIAN; break;
    case CSS_PROPERTY_FONT_VARIANT_ALTERNATES: order = FV_ALTERNATES; break;
    default: CHECK_FAIL("css_font_variant_computed was asked for a property that is no font-variant list");
    }
    if (strcmp(spec, "normal") == 0 || strcmp(spec, "none") == 0) return spec;
    for (p = spec; *p != '\0'; p = *e == ' ' ? e + 1 : e) {
        e = fv_term_end(p);
        CHECK(n < FV_MAX_TERMS, "a font-variant longhand holds more terms than its grammar has");
        term[n] = p;
        len[n++] = (size_t)(e - p);
        if (id == CSS_PROPERTY_FONT_VARIANT_LIGATURES && strncmp(p, "no-", 3) == 0) off++;
    }
    CHECK((out = malloc(strlen(spec) + sizeof "none")) != NULL, "out of memory for a font-variant value");
    w = out;
    if (off == 4) {
        strcpy(out, "none");
        free(spec);
        return out;
    }
    for (k = 0; order[k] != NULL; k++) {
        size_t name = strlen(order[k]);

        for (i = 0; i < n; i++) {
            if (len[i] < name || memcmp(term[i], order[k], name) != 0) continue;
            if (len[i] > name && term[i][name] != '(') continue;
            if (w != out) *w++ = ' ';
            memcpy(w, term[i], len[i]);
            w += len[i];
        }
    }
    *w = '\0';
    CHECKF(strlen(spec) == (size_t)(w - out), "`%s` holds a font-variant term its property's list does not name", spec);
    free(spec);
    return out;
}
