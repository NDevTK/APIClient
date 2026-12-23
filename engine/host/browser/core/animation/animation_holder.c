/* The objects animations are held on. See animation_holder.h. */
#include <string.h>

#include "check.h"
#include "core/agent_state.h"
#include "core/animation/animation.h"
#include "core/animation/animation_holder.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/dom/pseudo_element.h"

static JSValue g_key = JS_UNDEFINED;   /* the private Symbol a wrapper's pseudo-elements' holders live under */

/* The name of the pseudo-element `el` is, or NULL for an element. */
static const char *ah_name(const lxb_dom_element_t *el)
{
    const PseudoElement *pe = pseudo_element_from(el);

    if (pe == NULL) return NULL;
    if (pe->id == LXB_CSS_SELECTOR_PSEUDO_ELEMENT_BEFORE) return "::before";
    if (pe->id == LXB_CSS_SELECTOR_PSEUDO_ELEMENT_AFTER) return "::after";
    return "";
}

static JSValue ah_holder(JSContext *ctx, JSValueConst wrap, const char *name, bool make)
{
    JSAtom k = JS_ValueToAtom(ctx, g_key);
    JSValue all = JS_UNDEFINED, h;

    CHECK(k != JS_ATOM_NULL, "the key of pseudo-elements' animation holders could not be reached");
    if (JS_GetOwnSlot(ctx, &all, wrap, k) <= 0) all = JS_UNDEFINED;
    if (!JS_IsObject(all) && make) {
        all = JS_NewObjectProto(ctx, JS_NULL);
        CHECK(!JS_IsException(all), "a pseudo-element's animation holder could not be allocated");
        JS_DefinePropertyValue(ctx, (JSValue)wrap, k, JS_DupValue(ctx, all), JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE);
    }
    JS_FreeAtom(ctx, k);
    if (!JS_IsObject(all)) return JS_UNDEFINED;
    h = JS_GetPropertyStr(ctx, all, name);
    if (!JS_IsObject(h) && make) {
        h = JS_NewObjectProto(ctx, JS_NULL);
        CHECK(!JS_IsException(h), "a pseudo-element's animation holder could not be allocated");
        JS_SetPropertyStr(ctx, all, name, JS_DupValue(ctx, h));
    }
    JS_FreeValue(ctx, all);
    return h;
}

JSValue animation_holder_peek(JSContext *ctx, lxb_dom_element_t *el)
{
    const char *name = ah_name(el);
    JSValueConst wrap;

    if (name != NULL && name[0] == '\0') return JS_UNDEFINED;
    wrap = node_wrap_peek(lxb_dom_interface_node(name != NULL ? pseudo_element_from(el)->originating : el));
    if (!JS_IsObject(wrap)) return JS_UNDEFINED;
    return name != NULL ? ah_holder(ctx, wrap, name, false) : JS_DupValue(ctx, wrap);
}

JSValue animation_holder(JSContext *ctx, lxb_dom_element_t *el)
{
    const char *name = ah_name(el);
    JSValue wrap = animation_holder_element(ctx, el), h;

    if (name == NULL) return wrap;
    DCHECK(name[0] != '\0', "animations were held for a pseudo-element the style change event does not update");
    h = ah_holder(ctx, wrap, name, true);
    JS_FreeValue(ctx, wrap);
    return h;
}

JSValue animation_holder_for(JSContext *ctx, JSValueConst wrap, JSValueConst pseudo, bool make)
{
    const char *name;
    JSValue h;

    if (!JS_IsString(pseudo)) return JS_DupValue(ctx, wrap);
    name = JS_ToCString(ctx, pseudo);
    CHECK(name != NULL, "a pseudo-element's name could not be read: out of memory");
    h = ah_holder(ctx, wrap, name, make);
    JS_FreeCString(ctx, name);
    return h;
}

JSValue animation_holder_element(JSContext *ctx, lxb_dom_element_t *el)
{
    const PseudoElement *pe = pseudo_element_from(el);
    JSValue wrap = node_wrap(ctx, lxb_dom_interface_node(pe != NULL ? pe->originating : pseudo_element_restyled_of(el)));

    DCHECK(JS_IsObject(wrap), "an element has no wrapper to hold its animations");
    return wrap;
}

JSValue animation_holder_pseudo(JSContext *ctx, const lxb_dom_element_t *el)
{
    const char *name = ah_name(el);

    return name != NULL ? JS_NewString(ctx, name) : JS_NULL;
}

bool animation_holder_any_pseudo(lxb_dom_element_t *el)
{
    JSContext *ctx = document_realm_of(lxb_dom_interface_node(lxb_dom_interface_node(el)->owner_document));
    JSValueConst wrap = node_wrap_peek(lxb_dom_interface_node(el));
    JSAtom k = JS_ValueToAtom(ctx, g_key);
    JSValue all = JS_UNDEFINED;
    const bool any = JS_IsObject(wrap) && JS_GetOwnSlot(ctx, &all, wrap, k) > 0 && JS_IsObject(all);

    JS_FreeAtom(ctx, k);
    JS_FreeValue(ctx, all);
    return any;
}

JSValue animation_holder_owner_pseudo(JSContext *ctx, JSValueConst animation)
{
    JSValue slots = animation_slots(ctx, animation), name = JS_GetPropertyStr(ctx, slots, "ownerPseudo");

    JS_FreeValue(ctx, slots);
    return JS_IsString(name) ? name : JS_NewString(ctx, "");
}

void animation_holder_own(JSContext *ctx, JSValueConst animation, lxb_dom_element_t *el)
{
    JSValue slots = animation_slots(ctx, animation), effect = JS_GetPropertyStr(ctx, slots, "effect");

    JS_SetPropertyStr(ctx, slots, "owner", animation_holder_element(ctx, el));
    JS_SetPropertyStr(ctx, slots, "ownerPseudo", animation_holder_pseudo(ctx, el));
    JS_SetPropertyStr(ctx, effect, "target", animation_holder_element(ctx, el));
    JS_SetPropertyStr(ctx, effect, "pseudo", animation_holder_pseudo(ctx, el));
    JS_FreeValue(ctx, effect);
    JS_FreeValue(ctx, slots);
}

/* The place of `v` in §2.2's list, and its name. */
static int ah_rank(JSContext *ctx, JSValueConst v, const char **name)
{
    *name = NULL;
    if (!JS_IsString(v)) return 0;
    *name = JS_ToCString(ctx, v);
    CHECK(*name != NULL, "a pseudo-element's name could not be read: out of memory");
    return strcmp(*name, "::marker") == 0 ? 1 : strcmp(*name, "::before") == 0 ? 2 : strcmp(*name, "::after") == 0 ? 4 : 3;
}

int animation_holder_pseudo_order(JSContext *ctx, JSValueConst a, JSValueConst b)
{
    const char *na, *nb;
    const int ra = ah_rank(ctx, a, &na), rb = ah_rank(ctx, b, &nb);
    const int r = ra != rb ? ra - rb : na != NULL && nb != NULL ? strcmp(na, nb) : 0;

    JS_FreeCString(ctx, na);
    JS_FreeCString(ctx, nb);
    return r;
}

void animation_holder_init(JSContext *ctx)
{
    DCHECK(JS_IsUndefined(g_key), "animation_holder_init ran twice — its key is made once per agent");
    g_key = JS_NewPrivateSymbol(ctx, "pseudoElementAnimations");
    CHECK(!JS_IsException(g_key), "the key of pseudo-elements' animation holders could not be allocated");
    agent_state_value("animation", &g_key, "the private key a wrapper's pseudo-elements' animation holders live under");
}

void animation_holder_free(JSRuntime *rt)
{
    JS_FreeValueRT(rt, g_key);
    agent_state_reached("animation");   /* animation_free undoes the row's slots, these included */
}
