/* css-color-adjust-1 §2 "Preferred Color Schemes". See css_color_scheme.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/css/css_cascade_pass.h"
#include "core/css/css_color_scheme.h"
#include "core/css/css_computed_style.h"
#include "core/css/css_computed_value.h"
#include "core/css/css_value_parse.h"
#include "core/css/media_query.h"
#include "core/dom/document.h"
#include "core/html/html_meta_color_scheme.h"

/* A color scheme support (§2.3) as §2.3's algorithm reads it in a UA that supports light and dark: none of
   them (a null support, or one naming only schemes this UA does not support), one, or both with the first
   written. The `only` flag changes no answer for a preference that is not an overriding one, and this UA's
   preference never is. */
typedef enum {
    CS_SUPPORT_NONE = 0,
    CS_SUPPORT_LIGHT,
    CS_SUPPORT_DARK,
    CS_SUPPORT_LIGHT_DARK,
    CS_SUPPORT_DARK_LIGHT
} CsSupport;

/* The support a `color-scheme` value states; `*normal` says the value is `normal`. False for text that is not
   one value of the property. */
static bool cs_support_of(const char *text, size_t len, CsSupport *out, bool *normal)
{
    const lxb_css_property_color_scheme_t *cs;
    const lxb_css_rule_declaration_t *d;
    lxb_css_value_type_t first = LXB_CSS_VALUE__UNDEF;
    bool light = false, dark = false;
    CssValueParse vp;
    size_t i;

    css_value_parse_begin(&vp);
    d = css_value_parse(&vp, LXB_CSS_PROPERTY_COLOR_SCHEME, text, len);
    if (d == NULL) {
        css_value_parse_end(&vp);
        return false;
    }
    cs = d->u.color_scheme;
    *normal = cs->type != LXB_CSS_VALUE__LIST;
    for (i = 0; !*normal && i < cs->length; i++) {
        if (cs->items[i].type != LXB_CSS_VALUE_LIGHT && cs->items[i].type != LXB_CSS_VALUE_DARK) continue;
        if (first == LXB_CSS_VALUE__UNDEF) first = cs->items[i].type;
        light = light || cs->items[i].type == LXB_CSS_VALUE_LIGHT;
        dark = dark || cs->items[i].type == LXB_CSS_VALUE_DARK;
    }
    css_value_parse_end(&vp);
    *out = light && dark ? (first == LXB_CSS_VALUE_LIGHT ? CS_SUPPORT_LIGHT_DARK : CS_SUPPORT_DARK_LIGHT)
         : light ? CS_SUPPORT_LIGHT : dark ? CS_SUPPORT_DARK : CS_SUPPORT_NONE;
    return true;
}

/* §2.1's preferred color scheme for `doc`: the prefers-color-scheme media feature's value (Media Queries 5
   §12.5), read through the one query this engine evaluates for it, held for the job. A document presented by
   no navigable has no environment and takes the UA default.
   Named residual: §2.1 makes an embedded document's preference its embedding element's element color scheme;
   every document here takes the user's. The next diff reads the container element's scheme through the
   document's navigable. Its absence shows as an iframe under `color-scheme: dark` resolving its own `normal`
   page to light where Chrome resolves it to dark. */
static CssColorScheme cs_preference(const lxb_dom_node_t *doc)
{
    JSContext *ctx;
    MediaQuerySet *set;
    unsigned held;
    CssColorScheme pref = CSS_COLOR_SCHEME_LIGHT;

    if (css_cascade_pass_color_scheme_ask(doc, 1, &held)) return (CssColorScheme)held;
    ctx = document_active_realm_of(doc);
    if (ctx != NULL) {
        set = media_query_parse("(prefers-color-scheme: dark)");
        CHECK(set != NULL, "media queries: OOM parsing the colour-scheme preference query");
        pref = media_query_matches_now(ctx, set) ? CSS_COLOR_SCHEME_DARK : CSS_COLOR_SCHEME_LIGHT;
        media_query_free(set);
    }
    css_cascade_pass_color_scheme_hold(doc, 1, (unsigned)pref);
    return pref;
}

/* §2.3 "To determine the used color scheme" for a support and this UA's preference: a support naming no
   scheme this UA supports gives the UA default colour scheme (step 1); one naming the preference gives it
   (step 3); otherwise the first supported scheme (steps 4 and 6). The preference is read only where it can
   change the answer. */
static CssColorScheme cs_used(CsSupport s, const lxb_dom_node_t *doc)
{
    switch (s) {
    case CS_SUPPORT_NONE:  return CSS_COLOR_SCHEME_LIGHT;
    case CS_SUPPORT_LIGHT: return CSS_COLOR_SCHEME_LIGHT;
    case CS_SUPPORT_DARK:  return CSS_COLOR_SCHEME_DARK;
    case CS_SUPPORT_LIGHT_DARK:
    case CS_SUPPORT_DARK_LIGHT:
        return cs_preference(doc);
    }
    DFAIL("a color scheme support outside the five this component enumerates");
    return CSS_COLOR_SCHEME_LIGHT;
}

/* §2.1's page color scheme of `doc`: the used color scheme of the page's supported color-schemes (HTML
   §4.2.5.1's `<meta name=color-scheme>`), held for the job. */
static CssColorScheme cs_page(const lxb_dom_node_t *doc)
{
    const char *content;
    CsSupport s = CS_SUPPORT_NONE;
    CssColorScheme page;
    unsigned held;
    size_t len = 0;
    bool normal = false, ok;

    if (css_cascade_pass_color_scheme_ask(doc, 0, &held)) return (CssColorScheme)held;
    content = html_meta_color_scheme(doc, &len);
    if (content != NULL) {
        ok = cs_support_of(content, len, &s, &normal);
        DCHECK(ok, "HTML §4.2.5.1 returned a meta content that is not a valid color-scheme value; it returns "
                   "only one the same parse accepted");
    }
    page = cs_used(s, doc);
    css_cascade_pass_color_scheme_hold(doc, 0, (unsigned)page);
    return page;
}

CssColorScheme css_element_color_scheme(lxb_dom_element_t *el)
{
    const lxb_dom_node_t *n = lxb_dom_interface_node(el);
    char *computed;
    CsSupport s = CS_SUPPORT_NONE;
    bool normal = false, ok;

    DCHECK(n->owner_document != NULL, "an element color scheme was asked of an element with no document");
    css_computed_style_require_record();
    computed = css_computed_value(el, "color-scheme");
    DCHECK(computed != NULL, "`color-scheme` computed to no value; its initial value is `normal`");
    ok = computed != NULL && cs_support_of(computed, strlen(computed), &s, &normal);
    DCHECK(ok, "`color-scheme`'s computed value is its specified serialization, which lexbor's own row wrote "
               "and must parse back");
    free(computed);
    /* §2.2's `normal`: "The element color scheme is the same as the page color scheme." */
    if (normal) return cs_page(lxb_dom_interface_node(n->owner_document));
    return cs_used(s, lxb_dom_interface_node(n->owner_document));
}
