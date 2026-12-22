/* CSP §4.2.3 "Should element's inline type behavior be blocked by Content Security Policy?" for the type "style
   attribute" (`style-src-attr`), asked where Chrome 159.0.8154.112 asks it: at a write that changes the attribute, and
   for one that markup carries. A clone and a CSSOM write are not asked. The answer is an internal slot of the element,
   so it is the writing flow's, and a policy added later does not change it.

   Named residual. Not covered: an element that a fragment parse made is judged when it is inserted, and Chrome judges it
   as it is parsed; and one whose document had no policy at its insertion is judged if it moves after one was added.
   Next diff builds: the question asked by the tree builder's attribute step, through the fragment's context document.
   Absence shows as: `d.innerHTML = "<p style=...>"` on a detached `d` firing no violation. */
#include <string.h>

#include "check.h"
#include "core/css/style_attribute.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/frame/policy_container.h"
#include "solver/dom_cow.h"
#include "solver/static_guard.h"

/* The string that declares in the attribute's place after a refusal, JS_FALSE where the attribute was judged and
   declares, and absent where nothing was asked. */
#define STYLE_ATTRIBUTE_SLOT "styleAttributeText"

/* A CSSOM write is running its attribute change steps. */
STATIC_ACTIVATION static bool g_cssom_write;

static bool style_attribute_unasked(JSContext *ctx)
{
    const PolicyContainer *p = document_policy(ctx);

    return p == NULL || policy_container_csp_list(p)->n_policies == 0;
}

/* Judges the new text, `before` being the text that declared until now. */
static void style_attribute_judge(JSContext *ctx, lxb_dom_element_t *el, const char *text, size_t len, const char *before,
                                  size_t before_len)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    /* A document no navigable presents reports nothing, and its refusal stands. */
    const CspReporter reporter =
        n->owner_document == document_associated(ctx) ? csp_reporter(ctx) : csp_reporter_none();
    JSValue slot = JS_FALSE;

    if (!policy_allows_inline(reporter, document_policy(ctx), CSP_INLINE_STYLE_ATTRIBUTE, el, "", text, len)) {
        slot = JS_NewStringLen(ctx, before, before_len);
        CHECK(!JS_IsException(slot), "a style attribute's refusal: OOM keeping the declarations it leaves");
    }
    node_internal_slot_set(ctx, n, STYLE_ATTRIBUTE_SLOT, slot);
    JS_FreeValue(ctx, slot);
}

void style_attribute_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local,
                             const char *old_val, size_t old_len, const char *val, size_t len)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);
    const char *before = old_val, *held = NULL;
    JSValue slot;

    if (g_cssom_write || (ns && *ns) || local == NULL || strcmp(local, "style") != 0) return;
    if (val == NULL || style_attribute_unasked(ctx)) {
        node_internal_slot_clear(ctx, n, STYLE_ATTRIBUTE_SLOT);
        return;
    }
    if (old_val != NULL && old_len == len && !memcmp(old_val, val, len)) return;
    slot = node_internal_slot(n, STYLE_ATTRIBUTE_SLOT);
    if (JS_IsString(slot)) {
        before = held = JS_ToCStringLen(ctx, &old_len, slot);
        CHECK(held != NULL, "a style attribute's refusal: OOM reading the declarations it left");
    }
    style_attribute_judge(ctx, el, val, len, before ? before : "", before ? old_len : 0);
    if (held) JS_FreeCString(ctx, held);
    JS_FreeValue(ctx, slot);
}

void style_attribute_inserted(JSContext *ctx, lxb_dom_element_t *el)
{
    size_t len = 0;
    const lxb_char_t *v;
    JSValue slot;

    if (!lxb_dom_element_has_attribute(el, (const lxb_char_t *)"style", 5) || style_attribute_unasked(ctx)) return;
    slot = node_internal_slot(lxb_dom_interface_node(el), STYLE_ATTRIBUTE_SLOT);
    if (!JS_IsUninitialized(slot)) {
        JS_FreeValue(ctx, slot);
        return;
    }
    v = lxb_dom_element_get_attribute(el, (const lxb_char_t *)"style", 5, &len);
    style_attribute_judge(ctx, el, v ? (const char *)v : "", v ? len : 0, "", 0);
}

void style_attribute_write(JSContext *ctx, lxb_dom_element_t *el, const char *text, size_t len)
{
    DCHECK(!g_cssom_write, "a style attribute's change steps wrote a style attribute through CSSOM");
    g_cssom_write = true;
    dom_cow_set_attribute(el, "style", text, len, JS_UNDEFINED);
    g_cssom_write = false;
    style_attribute_cloned(ctx, el);
}

void style_attribute_cloned(JSContext *ctx, lxb_dom_element_t *el)
{
    if (!style_attribute_unasked(ctx) && lxb_dom_element_has_attribute(el, (const lxb_char_t *)"style", 5))
        node_internal_slot_set(ctx, lxb_dom_interface_node(el), STYLE_ATTRIBUTE_SLOT, JS_FALSE);
}

const char *style_attribute_text(lxb_dom_element_t *el, size_t *len, const char **held)
{
    JSValue slot = node_internal_slot(lxb_dom_interface_node(el), STYLE_ATTRIBUTE_SLOT);
    JSContext *ctx;

    *held = NULL;
    if (!JS_IsString(slot)) {
        DCHECK(JS_IsUninitialized(slot) || JS_IsBool(slot), "a style attribute's slot is neither its text nor false");
        return (const char *)lxb_dom_element_get_attribute(el, (const lxb_char_t *)"style", 5, len);
    }
    ctx = document_realm_of(lxb_dom_interface_node(el));
    DCHECK(ctx != NULL, "a style attribute was refused in a document with no realm");
    *held = JS_ToCStringLen(ctx, len, slot);
    CHECK(*held != NULL, "a style attribute: OOM reading the declarations a refusal left");
    JS_FreeValue(ctx, slot);
    return *held;
}
