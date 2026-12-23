/* Custom properties' computed values. See css_custom_property.h. */
#include <math.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

#include "check.h"
#include "core/css/css_cascade_pass.h"
#include "core/css/css_color.h"
#include "core/css/css_color_scheme.h"
#include "core/css/css_computed_style.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_custom_property.h"
#include "core/css/css_defaulting.h"
#include "core/css/css_dimension.h"
#include "core/css/css_image.h"
#include "core/css/css_length.h"
#include "core/css/css_math.h"
#include "core/css/css_property_registration.h"
#include "core/css/css_property_syntax.h"
#include "core/css/css_style_declaration.h"
#include "core/css/css_syntax_match.h"
#include "core/css/css_transform_function.h"
#include "core/css/css_var.h"
#include "core/dom/document.h"
#include "core/dom/pseudo_element.h"
#include "solver/static_guard.h"   /* STATIC_ACTIVATION */

static char *cp_copy(const char *s, size_t n)
{
    char *out = lexbor_malloc(n + 1);

    CHECK(out != NULL, "css-variables-1 §2: OOM copying a custom property's value");
    memcpy(out, s, n);
    out[n] = '\0';
    return out;
}

static char *cp_strdup(const char *s) { return cp_copy(s, strlen(s)); }

/* ---- the registration ------------------------------------------------------------------------------------------- */

typedef struct {
    CssPropertyRegistration reg;   /* an unregistered property's is no strings and inherits */
    CssSyntaxDefinition     def;
    bool                    registered, typed;   /* `typed`: registered with a syntax other than `*` */
} CpRegistration;

static void cp_registration(lxb_dom_element_t *el, const char *name, CpRegistration *r)
{
    bool parsed;

    memset(r, 0, sizeof *r);
    r->reg.inherits = true;
    r->registered = css_property_registration_of(el, name, &r->reg);
    if (!r->registered) return;
    parsed = css_property_syntax_definition(r->reg.syntax, strlen(r->reg.syntax), &r->def);
    DCHECK(parsed, "a registration holds a syntax string §5.4.2 refuses; the @property constructor keeps only a string that "
                   "parses, and `*` otherwise");
    r->typed = parsed && !r->def.universal;
}

static void cp_registration_free(CpRegistration *r)
{
    if (!r->registered) return;
    css_syntax_definition_free(&r->def);
    css_property_registration_free(&r->reg);
}

/* ---- §2.4 "Computed Value Definition" ---------------------------------------------------------------------------- */

/* A registered property whose value is being computed: its font-relative lengths read the element's `font-size` and
   `line-height`, which may name it in turn. A read of either in that state is a cycle, and so is this property's while they
   are being derived. */
typedef struct CpDeriving {
    struct CpDeriving *up;
    lxb_dom_element_t *el;
    const char        *name;
    bool               cyclic;
    CssComputedFont    slot;
    CssFontMetrics     font;   /* the element's own */
} CpDeriving;
STATIC_ACTIVATION static CpDeriving *g_deriving;

static CssPx cp_metric(void *ctx, CssFontMetric which)
{
    CpDeriving *d = ctx;
    lxb_dom_element_t *el = d->el;
    lxb_dom_element_t *root = NULL;
    bool lh = which == CSS_FONT_METRIC_LH || which == CSS_FONT_METRIC_RLH;

    if (which == CSS_FONT_METRIC_REM || which == CSS_FONT_METRIC_REX || which == CSS_FONT_METRIC_RCH ||
        which == CSS_FONT_METRIC_RIC || which == CSS_FONT_METRIC_RCAP || which == CSS_FONT_METRIC_RLH)
        root = lxb_dom_document_element(lxb_dom_interface_node(el)->owner_document);
    if (root != NULL && root != pseudo_element_restyled_of(el)) el = root;
    if (css_computed_style_deriving(el, CSS_PROPERTY_FONT_SIZE) ||
        css_computed_style_deriving(d->el, CSS_PROPERTY_ZOOM) ||
        (lh && css_computed_style_deriving(el, CSS_PROPERTY_LINE_HEIGHT))) {
        d->cyclic = true;
        return css_px(0.0);
    }
    /* A registered length is unscaled: the property that substitutes it scales it. */
    return css_unscaled_px(d->el, d->font.resolve(d->font.ctx, which));
}

static bool cp_container(void *ctx, CssContainerAxis which, bool *vertical, CssPx *out)
{
    CpDeriving *d = ctx;

    if (!d->font.container(d->font.ctx, which, vertical, out)) return false;
    *out = css_unscaled_px(d->el, *out);
    return true;
}

/* The dimension or number `text` in its type's canonical unit, which its production `want` names. */
static double cp_number(JSContext *realm, const CssFontMetrics *font, const char *text, lxb_css_math_production_t want)
{
    CssLengthMathLeaves leaves = { realm, font };
    CssMathResolver res = { css_length_math_leaf, &leaves, realm };
    size_t n = strlen(text) + sizeof "calc()";
    char *calc = lexbor_malloc(n);
    CssMathValue v = { 0 };
    bool ok;

    CHECK(calc != NULL, "css-properties-values-api-1: OOM computing a registered number");
    snprintf(calc, n, "calc(%s)", text);
    ok = css_math_eval(calc, n - 1, &res, want, &v);
    DCHECKF(ok, "the registered value `%s` matched its syntax and does not evaluate", text);
    free(calc);
    return !ok ? 0.0 : want == LXB_CSS_MATH_PRODUCTION_PERCENTAGE ? v.pct : v.num.px;
}

/* One component value `span`, which matched `type`, computed: `type` is one of §5.1's names or an ident. */
static char *cp_part(void *ud, const char *type, const char *span, size_t len)
{
    CpDeriving *d = ud;
    JSContext *realm = document_realm_of(lxb_dom_interface_node(lxb_dom_interface_node(d->el)->owner_document));
    CssFontMetrics font = { cp_metric, d, cp_container, 1.0 };
    char *text = cp_copy(span, len), *out = NULL;
    CssLength length;

    if (strcmp(type, "<length>") == 0 || strcmp(type, "<length-percentage>") == 0) {
        if (css_length_parse(realm, &font, text, CSS_KEYWORDS_NONE, &length)) out = css_length_serialize(&length);
    } else if (strcmp(type, "<number>") == 0) {
        out = css_length_serialize_number(cp_number(realm, &font, text, LXB_CSS_MATH_PRODUCTION_NUMBER), "");
    } else if (strcmp(type, "<integer>") == 0) {
        /* css-values-4 §10.1's rounding of a calculation to the nearest integer, a half up. */
        out = css_length_serialize_number(floor(cp_number(realm, &font, text, LXB_CSS_MATH_PRODUCTION_NUMBER) + 0.5), "");
    } else if (strcmp(type, "<percentage>") == 0) {
        out = css_length_serialize_pct(cp_number(realm, &font, text, LXB_CSS_MATH_PRODUCTION_PERCENTAGE));
    } else if (strcmp(type, "<angle>") == 0) {
        out = css_length_serialize_number(cp_number(realm, &font, text, LXB_CSS_MATH_PRODUCTION_ANGLE), "deg");
    } else if (strcmp(type, "<time>") == 0) {
        out = css_length_serialize_number(cp_number(realm, &font, text, LXB_CSS_MATH_PRODUCTION_TIME), "s");
    } else if (strcmp(type, "<resolution>") == 0) {
        out = css_length_serialize_number(cp_number(realm, &font, text, LXB_CSS_MATH_PRODUCTION_RESOLUTION), "dppx");
    } else if (strcmp(type, "<color>") == 0) {
        char color[CSS_COLOR_FUNCTION_MAX];
        CssColor c;

        /* `currentcolor` computes to itself (CSS Color 4 §15), so a descendant's use takes its own colour. */
        if (css_color_is_currentcolor(text, len)) out = cp_strdup("currentcolor");
        else if (css_color_parse_in(text, len, NULL, css_element_color_scheme(d->el), &c)) {
            css_color_serialize_computed(&c, color);
            out = cp_strdup(color);
        }
    } else if (strcmp(type, "<url>") == 0 || (strcmp(type, "<image>") == 0 && css_image_kind(text, len) == CSS_IMAGE_URL)) {
        out = css_computed_image_url(d->el, d->name, text, len);
    } else if (strcmp(type, "<transform-function>") == 0) {
        CssTransformList list = { 0 };

        if (css_transform_list_parse(realm, &font, text, &list)) {
            for (size_t i = 0; i < list.n; i++)
                for (unsigned k = 0; k < CSS_TF_ANGLE_MAX; k++) {
                    CssTransformFunction *f = &list.fn[i];

                    if (css_angle_deg(f->angle_unit[k], strlen(f->angle_unit[k]), f->angle[k], &f->angle[k]))
                        snprintf(f->angle_unit[k], sizeof f->angle_unit[k], "deg");
                }
            out = css_transform_list_serialize(&list);
        }
        css_transform_list_free(&list);
    }
    /* An ident or a string stands as it is, and so does a gradient, whose lengths Chrome 159.0.8154.112 answers as specified.
       Named residual. Not covered: a gradient's specified serialization. Next diff builds: css_image.h's, asked here. Absence
       shows as: a registered `linear-gradient(red,blue)` read back without the space Chrome writes after its comma. */
    if (out == NULL) return text;
    free(text);
    return out;
}

/* The computed value of `text`, the declared value of the registered property `name` on `el`, or NULL where it does not match
   the syntax. `*cyclic` where it is computed from itself. OWNED. */
static char *cp_compute(lxb_dom_element_t *el, const char *name, const CpRegistration *r, const char *text, bool *cyclic)
{
    CpDeriving d = { .up = g_deriving, .el = el, .name = name };
    char *out = NULL;

    d.font = css_computed_font_metrics(&d.slot, el, name);
    g_deriving = &d;
    if (!css_property_syntax_compute(&r->def, text, strlen(text), cp_part, &d, &out)) out = NULL;
    g_deriving = d.up;
    *cyclic = d.cyclic;
    if (d.cyclic) {
        free(out);
        out = NULL;
    }
    return out;
}

/* ---- css-variables-1's source for the walk (core/css/css_var.h) ---------------------------------------------------- */

static CssVarValue cp_held(lxb_dom_element_t *el, const char *text)
{
    return (CssVarValue){ .scope = el, .text = text != NULL ? cp_strdup(text) : NULL, .computed = true };
}

static CssVarValue cp_settle(lxb_dom_element_t *asked, lxb_dom_element_t *el, const char *name, const CpRegistration *r, char *text);

/* The initial value of `name`, held for `asked` and its ancestors up to `e`. */
static CssVarValue cp_initial(lxb_dom_element_t *asked, lxb_dom_element_t *e, const char *name, const CpRegistration *r)
{
    char *text = NULL;
    bool cyclic = false;
    CssVarValue v;

    /* §3.3 has a typed one computationally independent: it is in no cycle and the same on every element. */
    if (r->reg.initial_value != NULL)
        text = r->typed ? cp_compute(e, name, r, r->reg.initial_value, &cyclic) : cp_strdup(r->reg.initial_value);
    DCHECK((text != NULL) == (r->reg.initial_value != NULL), "a registered initial value does not match its own syntax or "
                                                             "depends on the element");
    css_computed_style_custom_answer(asked, e, name, text);
    v = cp_held(asked, text);
    free(text);
    return v;
}

/* The value of `name` for `asked`, looked for from `e`, `asked` or its ancestor, upwards. An element is `e` rather than its
   parent only where its own cascaded value still counts. */
static CssVarValue cp_from(lxb_dom_element_t *asked, lxb_dom_element_t *e, const char *name, const CpRegistration *r)
{
    const char *held;
    CpDeriving *d;

    for (;; e = css_parent_element(e)) {
        char *cascaded;
        CssDefaulting how;

        if (css_computed_style_custom(e, name, &held)) {
            css_computed_style_custom_answer(asked, e, name, held);
            return cp_held(asked, held);
        }
        for (d = g_deriving; d != NULL; d = d->up)
            if (d->el == e && strcmp(d->name, name) == 0) {
                d->cyclic = true;
                return cp_held(asked, NULL);
            }
        cascaded = cssom_cascaded_value(e, name);
        how = css_defaulting_with(r->reg.inherits, cascaded);
        if (how == CSS_DEFAULTING_DECLARED) {
            /* The walk substitutes; most values hold nothing to. */
            if (css_var_references(cascaded)) return (CssVarValue){ .scope = e, .text = cascaded, .computed = false };
            return cp_settle(asked, e, name, r, cascaded);
        }
        free(cascaded);
        if (how == CSS_DEFAULTING_INITIAL || css_parent_element(e) == NULL) break;
    }
    return cp_initial(asked, e, name, r);
}

/* `text`, taken, the substituted value `el` declares for `name`, or NULL for one invalid at computed-value time, made what
   `asked` computes. */
static CssVarValue cp_settle(lxb_dom_element_t *asked, lxb_dom_element_t *el, const char *name, const CpRegistration *r, char *text)
{
    CssDefaulting how = text != NULL ? css_defaulting_with(r->reg.inherits, text) : CSS_DEFAULTING_DECLARED;
    lxb_dom_element_t *parent;
    bool cyclic = false;
    CssVarValue v;

    if (how == CSS_DEFAULTING_DECLARED && r->typed) {
        char *computed = text != NULL ? cp_compute(el, name, r, text, &cyclic) : NULL;

        free(text);
        text = computed;
        /* css-properties-values-api-1 §2.2: a value outside the syntax is invalid at computed-value time, which is `unset`. */
        if (text == NULL) how = css_defaulting_with(r->reg.inherits, "unset");
    }
    if (how == CSS_DEFAULTING_DECLARED) {
        css_computed_style_custom_answer(asked, el, name, text);
        v = cp_held(asked, text);
        free(text);
        return v;
    }
    free(text);
    parent = how == CSS_DEFAULTING_INHERITED ? css_parent_element(el) : NULL;
    v = parent != NULL ? cp_from(asked, parent, name, r) : cp_initial(asked, el, name, r);
    /* Whatever read this property while it was computed from that read has read it as invalid. */
    if (cyclic && v.computed) {
        free(v.text);
        v.text = NULL;
    }
    return v;
}

static CssVarValue cp_value(void *scope, const char *name)
{
    CpRegistration r;
    const char *held;
    CssVarValue v;

    if (css_computed_style_custom(scope, name, &held)) return cp_held(scope, held);
    cp_registration(scope, name, &r);
    v = cp_from(scope, scope, name, &r);
    cp_registration_free(&r);
    return v;
}

static CssVarValue cp_computed(void *asked, void *scope, const char *name, char *text)
{
    CpRegistration r;
    CssVarValue v;

    cp_registration(scope, name, &r);
    v = cp_settle(asked, scope, name, &r, text);
    cp_registration_free(&r);
    return v;
}

static const CssVarSource CP_SOURCE = { cp_value, cp_computed };

char *css_custom_property_substitute(lxb_dom_element_t *el, const char *text)
{
    css_computed_style_require_record();
    return css_var_substitute(text, &CP_SOURCE, el);
}

char *css_custom_property_computed(lxb_dom_element_t *el, const char *name)
{
    const char *held = NULL;

    DCHECK(el != NULL && name[0] == '-' && name[1] == '-', "a custom property was asked of no element or by another's name");
    css_computed_style_require_record();
    free(css_var_custom_computed(name, &CP_SOURCE, el));
    /* The record's, since the walk's answer for a property in a cycle is what a read inside the cycle gets. */
    if (!css_computed_style_custom(el, name, &held)) DFAIL("a custom property's walk ended with no value held for its element");
    return held != NULL ? cp_strdup(held) : NULL;
}
