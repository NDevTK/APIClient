/* CSS Animations Level 2 §3's keyframes of a `@keyframes` rule. See css_keyframe_effect.h. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/animation/css_keyframe_effect.h"
#include "core/animation/keyframe_list.h"
#include "core/css/css_animation_shorthand.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_defaulting.h"
#include "core/css/css_easing_function.h"
#include "core/css/css_logical.h"
#include "core/css/css_shorthand.h"
#include "core/css/css_style_declaration.h"
#include "core/css/css_var.h"
#include "core/css/font_size_functions.h"
#include "core/dom/document.h"
#include "core/dom/node.h"

/* The properties an animation cannot change, whose declarations a keyframe drops: Chrome 159's css_properties.json5
   `is_animation_affecting`, of those this engine computes. */
static bool ke_affects_animation(const char *name)
{
    static const char *const NAMES[] = {
        "contain", "container-name", "container-type", "direction", "text-combine-upright", "text-orientation", "unicode-bidi",
        "will-change", "writing-mode",
    };
    size_t i;

    if (strncmp(name, "animation", 9) == 0 || strncmp(name, "transition", 10) == 0) return true;
    for (i = 0; i < sizeof NAMES / sizeof NAMES[0]; i++)
        if (strcmp(NAMES[i], name) == 0) return true;
    return false;
}

/* A shorthand's expansion also names longhands outside the supported set, which no cascade reads. */
bool css_keyframe_property_applies(const char *name)
{
    return (name[0] == '-' && name[1] == '-') || (cssom_supported_css_property_named(name) != NULL && !ke_affects_animation(name));
}

/* The first item of the block's declaration `value` of the list-valued `longhand` as `el` computes it: a CSS-wide keyword is the
   property's initial value, and a reference to a custom property leaves `fallback`. OWNED. */
static char *ke_first_item(lxb_dom_element_t *el, const char *longhand, const char *value, const char *fallback)
{
    CssComputedFont slot;
    CssFontMetrics font = css_computed_font_metrics(&slot, el, longhand);
    CssLengthMathLeaves leaves = { document_realm_of(lxb_dom_interface_node(lxb_dom_interface_node(el)->owner_document)), &font };
    CssMathResolver res = { css_length_math_leaf, &leaves, leaves.realm };
    char *specified, *computed, *item, **items;
    int n;

    if (css_var_references(value)) value = fallback;
    if (css_wide_keyword(value)) value = css_animation_shorthand_initial(longhand);
    specified = strdup(value);
    CHECK(specified != NULL, "a keyframe's easing could not be read: out of memory");
    computed = css_animation_shorthand_computed(&res, longhand, specified);
    n = css_comma_list_items(computed, &items);
    DCHECK(n > 0, "a keyframe's list-valued declaration held no item");
    item = strdup(items[0]);
    CHECK(item != NULL, "a keyframe's easing could not be read: out of memory");
    css_comma_list_free(items, n);
    free(computed);
    return item;
}

static const char *ke_physical(lxb_dom_element_t *el, const char *name)
{
    bool physical;

    if (css_logical_group_of(name, &physical) == CSS_LOGICAL_GROUP_NONE || physical) return name;
    return css_logical_partner_of(el, name);
}

/* The longhand `name` in `el`'s keyframe `k`, the value replacing the one a declaration before it gave. */
static void ke_declare(Keyframe *k, const char *name, const char *value)
{
    size_t i;

    for (i = 0; i < k->n; i += 2) {
        if (strcmp(k->decl[i], name) != 0) continue;
        free(k->decl[i + 1]);
        k->decl[i + 1] = strdup(value);
        CHECK(k->decl[i + 1] != NULL, "a keyframe's declaration could not be held: out of memory");
        return;
    }
    keyframe_declare(k, name, value);
}

/* Drops from the keyframes before the last those of its properties they declare at its offset: "if multiple keyframe blocks
   specify the same keyframe offset", the last declaration of a property is the one that counts. */
static void ke_override(KeyframeList *l)
{
    const Keyframe *last = &l->v[l->n - 1];
    size_t i, j;

    for (i = 0; i + 1 < l->n; i++) {
        Keyframe *k = &l->v[i];

        if (k->offset != last->offset) continue;
        for (j = 0; j < k->n;) {
            if (keyframe_value(last, k->decl[j]) == NULL) {
                j += 2;
                continue;
            }
            free(k->decl[j]);
            free(k->decl[j + 1]);
            k->n -= 2;
            memmove(k->decl + j, k->decl + j + 2, (k->n - j) * sizeof *k->decl);
        }
    }
}

/* Adds the keyframe `block` gives at `offset`. */
static void ke_block(lxb_dom_element_t *el, KeyframeList *l, double offset, const CssomExactDeclarations *d, const char *easing)
{
    char *own = NULL, *op = NULL;
    Keyframe *k;
    uint32_t i;

    for (i = 0; i < d->n; i++) {
        char **to = strcmp(d->name[i], "animation-timing-function") == 0 ? &own
                  : strcmp(d->name[i], "animation-composition") == 0     ? &op : NULL;

        if (to == NULL || d->value[i] == NULL) continue;
        free(*to);
        *to = ke_first_item(el, d->name[i], d->value[i], to == &own ? easing : "replace");
    }
    k = keyframe_list_add(l, offset, own != NULL ? own : easing, op != NULL ? keyframe_composite_of(op) : KEYFRAME_COMPOSITE_AUTO);
    free(own);
    free(op);
    for (i = 0; i < d->n; i++)
        if (d->value[i] != NULL && css_keyframe_property_applies(d->name[i])) ke_declare(k, ke_physical(el, d->name[i]), d->value[i]);
    ke_override(l);
}

char *css_keyframe_effect_frames(lxb_dom_element_t *el, const CssRuleKeyframes *rule, const char *easing)
{
    KeyframeList l = { 0 };
    char *text;
    uint32_t i;

    l.easing = strdup(easing);
    CHECK(l.easing != NULL, "an animation's keyframes could not be read: out of memory");
    for (i = 0; i < rule->n; i++) {
        CssomExactDeclarations d;
        const char *p = rule->v[i].selectors;

        cssom_text_exact_declarations(rule->v[i].block, strlen(rule->v[i].block), CSSOM_BLOCK_KEYFRAME, &d);
        /* The selector list as CSS Animations 1 §3's keyText serializes it: percentages, comma-separated. */
        while (*p != '\0') {
            char *end;
            const double pct = strtod(p, &end);

            DCHECKF(end > p && *end == '%', "a @keyframes rule holds a keyframe selector `%s`", p);
            ke_block(el, &l, pct / 100, &d, easing);
            p = end + 1;
            p += strspn(p, ", ");
        }
        cssom_exact_declarations_free(&d);
    }
    keyframe_list_sort(&l);
    text = keyframe_list_text(&l);
    keyframe_list_free(&l);
    return text;
}

/* css-values-4 §6.1.1's font of no element: the initial one. */
static CssPx ke_initial_metric(void *ctx, CssFontMetric which)
{
    (void)which;
    return css_default_font_size(ctx);
}

static bool ke_no_container(void *ctx, CssContainerAxis which, bool *vertical, CssPx *out)
{
    (void)ctx;
    (void)which;
    (void)vertical;
    (void)out;
    return false;
}

char *keyframe_easing_of(JSContext *ctx, const char *text)
{
    static const char WS[] = " \t\n\f\r";
    CssFontMetrics font = { ke_initial_metric, ctx, ke_no_container, 1.0 };
    CssLengthMathLeaves leaves = { ctx, &font };
    CssMathResolver res = { css_length_math_leaf, &leaves, ctx };
    const char *s = text + strspn(text, WS);
    size_t n = strlen(s);
    char *specified, *computed;

    while (n > 0 && strchr(WS, s[n - 1]) != NULL) n--;
    specified = n > 0 ? css_easing_function_specified(s, n) : NULL;
    if (specified == NULL) return NULL;
    computed = css_easing_function_computed(&res, specified);
    free(specified);
    return computed;
}

/* The longhands `name` stands for: 1 for a longhand. */
static unsigned ke_width(const char *name)
{
    unsigned n = 1;

    return css_shorthand_longhands(name, &n) != NULL ? n : 1;
}

void css_keyframes_expand(const KeyframeList *given, KeyframeList *out)
{
    size_t i, j, m;

    memset(out, 0, sizeof *out);
    for (i = 0; i < given->n; i++) {
        const Keyframe *from = &given->v[i];
        size_t *order = calloc(from->n / 2 + 1, sizeof *order);
        Keyframe *k = keyframe_list_add(out, from->offset, from->easing, from->composite);

        CHECK(order != NULL, "a keyframe's shorthands could not be expanded: out of memory");
        k->automatic = from->automatic;
        /* The widest shorthand first: what comes later replaces it. */
        for (j = 0; j < from->n / 2; j++) {
            for (m = j; m > 0 && ke_width(from->decl[2 * order[m - 1]]) < ke_width(from->decl[2 * j]); m--) order[m] = order[m - 1];
            order[m] = j;
        }
        for (j = 0; j < from->n / 2; j++) {
            const char *name = from->decl[2 * order[j]], *value = from->decl[2 * order[j] + 1];
            CssomExactDeclarations d;
            char *text;
            size_t n = strlen(name) + strlen(value) + 2;

            if (css_shorthand_longhands(name, &(unsigned){ 0 }) == NULL) {
                ke_declare(k, name, value);
                continue;
            }
            text = malloc(n);
            CHECK(text != NULL, "a keyframe's shorthands could not be expanded: out of memory");
            snprintf(text, n, "%s:%s", name, value);
            cssom_text_exact_declarations(text, strlen(text), CSSOM_BLOCK_KEYFRAME, &d);
            for (uint32_t q = 0; q < d.n; q++)
                if (d.value[q] != NULL && css_keyframe_property_applies(d.name[q])) ke_declare(k, d.name[q], d.value[q]);
            cssom_exact_declarations_free(&d);
            free(text);
        }
        free(order);
    }
}
