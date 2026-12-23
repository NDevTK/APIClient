/* See activation_address.h. HTML §4.6.5 Following hyperlinks and §4.10.22.3 Form submission algorithm navigate to an
   attribute's value, and a `javascript:` URL runs there, so the attribute is a sink only a click reaches. An address
   whose page bytes have decided the scheme is none: no click there runs the attacker's script. */
#include <string.h>

#include <lexbor/html/html.h>

#include "check.h"
#include "core/dom/element.h"
#include "core/dom/node.h"
#include "core/html/activation_address.h"
#include "core/html/html_form.h"
#include "core/html/hyperlink.h"
#include "core/url/url.h"
#include "solver/concolic.h"
#include "solver/dom_cow.h"
#include "solver/solve.h"

/* Whether URL §4.4's machine is still in its scheme states after the `n` page bytes at `b`. */
static bool scheme_open(const char *b, size_t n)
{
    UrlPrefixState s = url_prefix_state(b, n, NULL);

    return s == URL_PREFIX_SCHEME_START || s == URL_PREFIX_SCHEME;
}

static bool address_is_attackers(lxb_dom_element_t *el, const char *name)
{
    JSValueConst unknown = dom_cow_attr_taint(el, name);
    const char *payload = solve_candidate_payload(), *v, *at;
    size_t n = 0;

    if (concolic_is(unknown)) {
        const char *root = concolic_root_c(unknown);
        char *page;
        bool open;

        if (!root || concolic_root_declared_sources(root) == 0) return false;
        page = concolic_page_prefix(unknown, &n);
        open = scheme_open(page, n);
        free(page);
        return open;
    }
    if (!payload) return false;
    v = (const char *)lxb_dom_element_get_attribute(el, (const lxb_char_t *)name, strlen(name), &n);
    at = v ? memmem(v, n, payload, strlen(payload)) : NULL;
    return at != NULL && scheme_open(v, (size_t)(at - v));
}

/* The nearest `form` over `n` whose action is the attacker's, NULL for none.
   Named residual. Not covered: a button a `form` attribute associates with a form it does not stand in. Next diff
   builds: the walk of the form's own elements (html_form_elements) from each form whose action is the attacker's.
   Absence shows as: a form's action no search is opened for, whose button stands outside it. */
static lxb_dom_element_t *form_over(const lxb_dom_node_t *n)
{
    for (n = n->parent; n; n = n->parent)
        if (lxb_html_tree_node_is((lxb_dom_node_t *)n, LXB_TAG_FORM))
            return address_is_attackers(lxb_dom_interface_element((lxb_dom_node_t *)n), "action")
                       ? lxb_dom_interface_element((lxb_dom_node_t *)n) : NULL;
    return NULL;
}

bool activation_address_is_attackers(JSContext *ctx, lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    lxb_dom_element_t *form = NULL;
    JSValue wrap, owner;
    bool is;

    /* An attribute only script writes is unknown, and script writes it through the element's wrapper. */
    if (n->local_name == LXB_TAG_A ? n->ns == LXB_NS_HTML || n->ns == LXB_NS_SVG : lxb_html_tree_node_is(n, LXB_TAG_AREA)) {
        JSValueConst w = node_wrap_peek(n);

        return JS_IsObject(w) && hyperlink_has_activation(ctx, w) && address_is_attackers(el, hyperlink_href_name(n));
    }
    if (!lxb_html_tree_node_is(n, LXB_TAG_BUTTON) && !lxb_html_tree_node_is(n, LXB_TAG_INPUT)) return false;
    if (lxb_dom_element_has_attribute(el, (const lxb_char_t *)"formaction", 10)) {
        if (!address_is_attackers(el, "formaction")) return false;
    } else if (!(form = form_over(n))) {
        return false;
    }
    wrap = node_wrap(ctx, n);
    CHECK(!JS_IsException(wrap), "activation address: OOM wrapping a button");
    owner = html_form_owner_of(ctx, wrap);
    is = html_form_is_submit_button(ctx, wrap) && JS_IsObject(owner) &&
         (!form || node_of(owner) == lxb_dom_interface_node(form));
    JS_FreeValue(ctx, owner);
    JS_FreeValue(ctx, wrap);
    return is;
}
