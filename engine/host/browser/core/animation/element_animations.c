/* An element's animations of no owning element. See element_animations.h. */
#include <stdlib.h>

#include "check.h"
#include "core/agent_state.h"
#include "core/animation/animation.h"
#include "core/animation/css_animations.h"
#include "core/animation/css_transitions.h"
#include "core/animation/element_animations.h"
#include "core/animation/keyframe_list.h"
#include "core/dom/document.h"
#include "core/dom/element.h"
#include "core/dom/node.h"

static JSValue g_key = JS_UNDEFINED;   /* the private Symbol an element's list lives under */

static JSValue el_list(JSContext *ctx, JSValueConst wrap)
{
    JSAtom k = JS_ValueToAtom(ctx, g_key);
    JSValue l = JS_UNDEFINED;

    CHECK(k != JS_ATOM_NULL, "the element animations key could not be reached");
    if (JS_GetOwnSlot(ctx, &l, wrap, k) <= 0) l = JS_UNDEFINED;
    JS_FreeAtom(ctx, k);
    return l;
}

static uint32_t el_length(JSContext *ctx, JSValueConst arr)
{
    JSValue len = JS_GetPropertyStr(ctx, arr, "length");
    uint32_t n = 0;

    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    return n;
}

/* `wrap`'s list again without `animation`, and with it at the end where `with`. */
static void el_write(JSContext *ctx, JSValueConst wrap, JSValueConst animation, bool with)
{
    JSValue old = el_list(ctx, wrap), l = JS_NewArrayInternal(ctx);
    uint32_t n = JS_IsArray(old) ? el_length(ctx, old) : 0, i, m = 0;
    JSAtom k = JS_ValueToAtom(ctx, g_key);

    CHECK(!JS_IsException(l) && k != JS_ATOM_NULL, "an element's animations could not be held: out of memory");
    for (i = 0; i < n; i++) {
        JSValue a = JS_GetPropertyUint32(ctx, old, i);

        if (JS_VALUE_GET_PTR(a) == JS_VALUE_GET_PTR(animation)) JS_FreeValue(ctx, a);
        else JS_DefinePropertyValueUint32(ctx, l, m++, a, JS_PROP_C_W_E);
    }
    if (with) JS_DefinePropertyValueUint32(ctx, l, m, JS_DupValue(ctx, animation), JS_PROP_C_W_E);
    JS_DefinePropertyValue(ctx, (JSValue)wrap, k, l, JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE);
    JS_FreeAtom(ctx, k);
    JS_FreeValue(ctx, old);
}

/* The element `animation` belongs on the list of, or null. OWNED. */
static JSValue el_target(JSContext *ctx, JSValueConst animation, JSValueConst slots)
{
    JSValue effect = JS_GetPropertyStr(ctx, slots, "effect"), target, pseudo;

    if (!JS_IsObject(effect)) return JS_NULL;
    target = JS_GetPropertyStr(ctx, effect, "target");
    pseudo = JS_GetPropertyStr(ctx, effect, "pseudo");
    JS_FreeValue(ctx, effect);
    /* Named residual. Not covered: an effect on a pseudo-element, which changes nothing. Next diff builds: an effect stack for a
       pseudo-element's subject. Absence shows as: `el.animate(k, { pseudoElement: "::before" })` with no visible effect. */
    if (JS_IsObject(target) && !JS_IsString(pseudo) && !css_animations_has_owning_element(ctx, animation) &&
        !css_transitions_has_owning_element(ctx, animation) && animation_relevant(ctx, animation)) {
        JS_FreeValue(ctx, pseudo);
        return target;
    }
    JS_FreeValue(ctx, pseudo);
    JS_FreeValue(ctx, target);
    return JS_NULL;
}

void element_animations_update(JSContext *ctx, JSValueConst animation)
{
    JSValue slots = animation_slots(ctx, animation), on = JS_GetPropertyStr(ctx, slots, "targetListed");
    JSValue want = el_target(ctx, animation, slots);
    const bool same = JS_IsObject(on) ? JS_IsObject(want) && JS_VALUE_GET_PTR(on) == JS_VALUE_GET_PTR(want) : !JS_IsObject(want);

    if (!same) {
        if (JS_IsObject(on)) el_write(ctx, on, animation, false);
        if (JS_IsObject(want)) el_write(ctx, want, animation, true);
        JS_SetPropertyStr(ctx, slots, "targetListed", JS_DupValue(ctx, want));
    }
    JS_FreeValue(ctx, want);
    JS_FreeValue(ctx, on);
    JS_FreeValue(ctx, slots);
}

JSValue element_animations_of(JSContext *ctx, lxb_dom_element_t *el)
{
    JSValueConst wrap = node_wrap_peek(lxb_dom_interface_node(el));
    JSValue held = JS_IsObject(wrap) ? el_list(ctx, wrap) : JS_UNDEFINED, out = JS_NewArrayInternal(ctx);
    uint32_t n = JS_IsArray(held) ? el_length(ctx, held) : 0, i, j;

    CHECK(!JS_IsException(out), "an element's animations could not be listed: out of memory");
    for (i = 0; i < n; i++) {
        JSValue a = JS_GetPropertyUint32(ctx, held, i);

        for (j = i; j > 0; j--) {
            JSValue before = JS_GetPropertyUint32(ctx, out, j - 1);

            if (animation_composite_order(ctx, before, a) <= 0) {
                JS_FreeValue(ctx, before);
                break;
            }
            JS_DefinePropertyValueUint32(ctx, out, j, before, JS_PROP_C_W_E);
        }
        JS_DefinePropertyValueUint32(ctx, out, j, a, JS_PROP_C_W_E);
    }
    JS_FreeValue(ctx, held);
    return out;
}

bool element_animations_any(lxb_dom_element_t *el)
{
    JSContext *ctx = document_realm_of(lxb_dom_interface_node(lxb_dom_interface_node(el)->owner_document));
    JSValueConst wrap = node_wrap_peek(lxb_dom_interface_node(el));
    JSValue held = JS_IsObject(wrap) ? el_list(ctx, wrap) : JS_UNDEFINED;
    const bool any = JS_IsArray(held) && el_length(ctx, held) > 0;

    JS_FreeValue(ctx, held);
    return any;
}

/* The keyframes of `animation`'s effect. */
static void el_frames(JSContext *ctx, JSValueConst animation, KeyframeList *out)
{
    JSValue slots = animation_slots(ctx, animation), effect = JS_GetPropertyStr(ctx, slots, "effect");
    JSValue frames = JS_GetPropertyStr(ctx, effect, "frames");
    const char *text = JS_ToCString(ctx, frames);

    CHECK(text != NULL, "an effect's keyframes could not be read: out of memory");
    keyframe_list_parse(text, out);
    JS_FreeCString(ctx, text);
    JS_FreeValue(ctx, frames);
    JS_FreeValue(ctx, effect);
    JS_FreeValue(ctx, slots);
}

/* Whether every property of `mine` is one of `above`, which holds `n` lists. */
static bool el_covered(const KeyframeList *mine, const KeyframeList *above, uint32_t n)
{
    size_t i, j;
    uint32_t k;

    for (i = 0; i < mine->n; i++)
        for (j = 0; j < mine->v[i].n; j += 2) {
            for (k = 0; k < n && !keyframe_list_animates(&above[k], mine->v[i].decl[j]); k++) {}
            if (k == n) return false;
        }
    return true;
}

bool element_animations_replaced(JSContext *ctx, JSValueConst animation)
{
    JSValue slots = animation_slots(ctx, animation), on = JS_GetPropertyStr(ctx, slots, "targetListed"), l;
    KeyframeList mine = { 0 }, *above;
    uint32_t n, m = 0, i;
    bool replaced;

    JS_FreeValue(ctx, slots);
    if (!JS_IsObject(on)) {
        JS_FreeValue(ctx, on);
        return false;
    }
    l = element_animations_of(ctx, element_of_value(on));
    n = el_length(ctx, l);
    above = calloc(n + 1, sizeof *above);
    CHECK(above != NULL, "an element's animations could not be compared: out of memory");
    for (i = n; i-- > 0;) {
        JSValue a = JS_GetPropertyUint32(ctx, l, i);
        const bool self = JS_VALUE_GET_PTR(a) == JS_VALUE_GET_PTR(animation);

        if (!self && animation_replaceable(ctx, a)) el_frames(ctx, a, &above[m++]);
        JS_FreeValue(ctx, a);
        if (self) break;
    }
    el_frames(ctx, animation, &mine);
    replaced = m > 0 && el_covered(&mine, above, m);
    keyframe_list_free(&mine);
    for (i = 0; i < m; i++) keyframe_list_free(&above[i]);
    free(above);
    JS_FreeValue(ctx, l);
    JS_FreeValue(ctx, on);
    return replaced;
}

void element_animations_init(JSContext *ctx)
{
    DCHECK(JS_IsUndefined(g_key), "element_animations_init ran twice — its key is made once per agent");
    g_key = JS_NewPrivateSymbol(ctx, "elementAnimations");
    CHECK(!JS_IsException(g_key), "the element animations key could not be allocated");
    agent_state_value("animation", &g_key, "the private key an element's animations of no owning element live under");
}

void element_animations_free(JSRuntime *rt)
{
    JS_FreeValueRT(rt, g_key);
    agent_state_reached("animation");   /* animation_free undoes the row's slots, these included */
}
