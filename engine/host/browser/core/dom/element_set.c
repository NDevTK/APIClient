/* See element_set.h. */
#include "core/dom/element_set.h"

#include "check.h"
#include "core/dom/node.h"

JSValue element_set_new(JSContext *realm)
{
    JSValue set = JS_NewArray(realm);

    CHECK(!JS_IsException(set), "OOM building a Document's set of elements");
    return set;
}

uint32_t element_set_len(JSContext *realm, JSValueConst set)
{
    JSValue len;
    uint32_t n = 0;

    DCHECK(JS_IsArray(set), "a Document's set of elements is not the Array its realm was given");
    len = JS_GetPropertyStr(realm, set, "length");
    JS_ToUint32(realm, &n, len);
    JS_FreeValue(realm, len);
    return n;
}

lxb_dom_node_t *element_set_at(JSContext *realm, JSValueConst set, uint32_t i)
{
    JSValue v = JS_GetPropertyUint32(realm, set, i);
    lxb_dom_node_t *n = node_of(v);

    JS_FreeValue(realm, v);
    DCHECK(n != NULL, "a Document's set of elements holds a member that is no node");
    return n;
}

static int64_t element_set_index(JSContext *realm, JSValueConst set, const lxb_dom_node_t *n)
{
    uint32_t len = element_set_len(realm, set), i;

    for (i = 0; i < len; i++)
        if (element_set_at(realm, set, i) == n) return i;
    return -1;
}

bool element_set_contains(JSContext *realm, JSValueConst set, const lxb_dom_node_t *n)
{
    return element_set_index(realm, set, n) >= 0;
}

bool element_set_append(JSContext *realm, JSValueConst set, lxb_dom_node_t *n)
{
    JSValue wrap;

    if (element_set_index(realm, set, n) >= 0) return false;
    wrap = node_wrap(realm, n);
    CHECK(!JS_IsException(wrap), "OOM wrapping an element a Document's set holds");
    JS_DefinePropertyValueUint32(realm, set, element_set_len(realm, set), wrap, JS_PROP_C_W_E);
    return true;
}

bool element_set_remove(JSContext *realm, JSValueConst set, const lxb_dom_node_t *n)
{
    int64_t at = element_set_index(realm, set, n);
    uint32_t len, i;

    if (at < 0) return false;
    len = element_set_len(realm, set);
    for (i = (uint32_t)at; i + 1 < len; i++)
        JS_DefinePropertyValueUint32(realm, set, i, JS_GetPropertyUint32(realm, set, i + 1), JS_PROP_C_W_E);
    JS_SetPropertyStr(realm, set, "length", JS_NewUint32(realm, len - 1));
    return true;
}
