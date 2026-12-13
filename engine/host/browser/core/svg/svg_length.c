/* SVG 2's attribute values in user units. See svg_length.h. */
#include <ctype.h>
#include <math.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include <lexbor/dom/interfaces/attr.h>

#include "check.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_length.h"
#include "core/css/css_math.h"
#include "core/dom/document.h"
#include "core/svg/svg_length.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

char *svg_attr(lxb_dom_element_t *el, const char *name)
{
    lxb_dom_attr_t *a = lxb_dom_element_attr_by_name(el, (const lxb_char_t *)name, strlen(name));
    const lxb_char_t *v;
    size_t len = 0;
    char *s;

    if (a == NULL) return NULL;
    v = lxb_dom_attr_value(a, &len);
    s = lexbor_malloc(len + 1);
    CHECK(s != NULL, "svg: OOM copying an SVG attribute");
    if (len) memcpy(s, v, len);
    s[len] = '\0';
    return s;
}

bool svg_wsp(char c)
{
    return c == ' ' || c == '\t' || c == '\n' || c == '\f' || c == '\r';
}

bool svg_number(const char **p, double *out)
{
    const char *s = *p, *q = s;
    char *end;

    if (*q == '+' || *q == '-') q++;
    if (!isdigit((unsigned char)*q) && !(*q == '.' && isdigit((unsigned char)q[1]))) return false;
    while (isdigit((unsigned char)*q)) q++;
    if (*q == '.' && isdigit((unsigned char)q[1])) {
        q++;
        while (isdigit((unsigned char)*q)) q++;
    }
    if ((*q == 'e' || *q == 'E') &&
        (isdigit((unsigned char)q[1]) || ((q[1] == '+' || q[1] == '-') && isdigit((unsigned char)q[2])))) {
        q += 2;
        while (isdigit((unsigned char)*q)) q++;
    }
    *out = strtod(s, &end);
    if (end != q || !isfinite(*out)) return false;
    *p = q;
    return true;
}

/* A math function's length leaf: an absolute unit, or `em` against `el`'s font size — the units svg_length
   reads itself. */
static CssPx svg_math_leaf(void *ctx, double n, const char *unit, size_t unit_len)
{
    lxb_dom_element_t *el = ctx;
    double px;

    if (unit_len == 2 && strncasecmp(unit, "em", 2) == 0) return css_px(n * css_font_size_px(el).px);
    if (css_length_absolute_px(unit, unit_len, n, &px)) return css_px(px);
    DFAILF("an SVG length's math function has a `%.*s` leaf, which svg_length does not resolve; resolve it "
           "through core/css/css_length.h's computed-value road, as the residual below names", (int)unit_len, unit);
    return css_px(0.0);
}

/* css-values-4 §10's math function as an SVG length in user units: one of §10.9's type <number> is user units,
   and one of type <length-percentage> resolves its percentage against `basis` (§10.11: a percentage left in the
   computed value is resolved at used-value time). False for a math function of neither type. */
static bool svg_length_math(lxb_dom_element_t *el, const char *text, size_t n, double basis, double *out)
{
    CssMathResolver res = { svg_math_leaf, el, document_realm_of(lxb_dom_interface_node(el->node.owner_document)) };
    CssMathValue v;

    if (css_math_matches(text, n, LXB_CSS_MATH_PRODUCTION_NUMBER)) {
        if (!css_math_eval(text, n, &res, LXB_CSS_MATH_PRODUCTION_NUMBER, &v)) return false;
        *out = v.num.px;
    } else if (!css_math_eval(text, n, &res, LXB_CSS_MATH_PRODUCTION_LENGTH_PERCENTAGE, &v)) {
        return false;
    } else if (v.tree != NULL) {
        *out = css_math_tree_resolve(v.tree, css_px(basis)).px;
    } else {
        *out = v.num.px + (v.pct_term ? v.pct / 100.0 * basis : 0.0);
    }
    return isfinite(*out);
}

/* Named residual: of the font-relative and viewport units only `em` is resolved; the next diff resolves the rest
   through core/css/css_length.h's computed-value road; its absence shows as an SVG geometry attribute in `ex`,
   `rem` or a viewport unit being treated as in error, so its shape is not rendered. */
bool svg_length(lxb_dom_element_t *el, const char *text, SvgAxis axis, double vw, double vh, double *out)
{
    const char *p = text, *unit;
    size_t ulen = 0;
    double n, px;

    while (svg_wsp(*p)) p++;
    if (isalpha((unsigned char)*p)) {
        size_t len = strlen(p);
        double basis = axis == SVG_AXIS_X ? vw : axis == SVG_AXIS_Y ? vh : sqrt(vw * vw + vh * vh) / sqrt(2.0);

        while (len > 0 && svg_wsp(p[len - 1])) len--;
        return css_math_is_lone_function(p, len) && svg_length_math(el, p, len, basis, out);
    }
    if (!svg_number(&p, &n)) return false;
    unit = p;
    while (isalpha((unsigned char)p[ulen]) || p[ulen] == '%') ulen++;
    p += ulen;
    while (svg_wsp(*p)) p++;
    if (*p != '\0') return false;
    if (ulen == 0 || (ulen == 2 && strncasecmp(unit, "px", 2) == 0)) {
        *out = n;
    } else if (ulen == 1 && unit[0] == '%') {
        double basis = axis == SVG_AXIS_X ? vw : axis == SVG_AXIS_Y ? vh : sqrt(vw * vw + vh * vh) / sqrt(2.0);
        *out = n / 100.0 * basis;
    } else if (ulen == 2 && strncasecmp(unit, "em", 2) == 0) {
        *out = n * css_font_size_px(el).px;
    } else if (css_length_absolute_px(unit, ulen, n, &px)) {
        *out = px;
    } else {
        return false;
    }
    return isfinite(*out);
}
