/* The unknowns a canvas's values were made from. Contract in canvas_inputs.h. */
#include <stdio.h>
#include <string.h>

#include "check.h"
#include "core/canvas/canvas_inputs.h"
#include "solver/concolic.h"

static const char SLOT[] = "inputs";

static uint32_t ci_count(JSContext *ctx, JSValueConst list)
{
    int64_t n = 0;

    if (JS_IsUndefined(list)) return 0;
    CHECK(JS_GetLength(ctx, list, &n) == 0 && n >= 0 && n <= UINT32_MAX, "a canvas's list of unknowns has no length");
    return (uint32_t)n;
}

/* Whether the two are one value: the same cell, or one identity. A value with no identity is only its own cell. */
static bool ci_same(JSValueConst a, JSValueConst b)
{
    const char *x = concolic_ident_c(a), *y = concolic_ident_c(b);

    return JS_VALUE_GET_PTR(a) == JS_VALUE_GET_PTR(b) || (x != NULL && y != NULL && strcmp(x, y) == 0);
}

JSValue canvas_inputs_add(JSContext *ctx, JSValue list, JSValueConst v)
{
    uint32_t n, i;
    JSValue next, e;
    bool same;

    if (!concolic_is(v)) return list;
    n = ci_count(ctx, list);
    for (i = 0; i < n; i++) {
        e = JS_GetPropertyUint32(ctx, list, i);
        same = ci_same(e, v);
        JS_FreeValue(ctx, e);
        if (same) return list;
    }
    next = JS_NewArray(ctx);
    CHECK(!JS_IsException(next), "a canvas's list of unknowns could not be allocated");
    for (i = 0; i < n; i++)
        JS_DefinePropertyValueUint32(ctx, next, i, JS_GetPropertyUint32(ctx, list, i), JS_PROP_C_W_E);
    JS_DefinePropertyValueUint32(ctx, next, n, JS_DupValue(ctx, v), JS_PROP_C_W_E);
    JS_FreeValue(ctx, list);
    return next;
}

JSValue canvas_inputs_join(JSContext *ctx, JSValue list, JSValueConst more)
{
    uint32_t n = ci_count(ctx, more), i;
    JSValue e;

    if (JS_IsUndefined(list)) return JS_DupValue(ctx, more);
    for (i = 0; i < n; i++) {
        e = JS_GetPropertyUint32(ctx, more, i);
        list = canvas_inputs_add(ctx, list, e);
        JS_FreeValue(ctx, e);
    }
    return list;
}

JSValue canvas_inputs_of(JSContext *ctx, JSValueConst holder)
{
    JSAtom slot = JS_NewAtom(ctx, SLOT);
    JSValue list = JS_UNDEFINED;

    CHECK(slot != JS_ATOM_NULL, "a canvas's slot name could not be allocated");
    if (JS_GetOwnSlot(ctx, &list, holder, slot) <= 0) list = JS_UNDEFINED;
    JS_FreeAtom(ctx, slot);
    return list;
}

void canvas_inputs_note(JSContext *ctx, JSValueConst holder, JSValue list)
{
    JSValue held;

    if (JS_IsUndefined(list)) return;
    held = canvas_inputs_join(ctx, canvas_inputs_of(ctx, holder), list);
    JS_FreeValue(ctx, list);
    JS_DefinePropertyValueStr(ctx, holder, SLOT, held, JS_PROP_C_W_E);
}

void canvas_inputs_forget(JSContext *ctx, JSValueConst holder)
{
    JSValue held = canvas_inputs_of(ctx, holder);
    bool any = !JS_IsUndefined(held);

    JS_FreeValue(ctx, held);
    if (any) JS_DefinePropertyValueStr(ctx, holder, SLOT, JS_UNDEFINED, JS_PROP_C_W_E);
}

const char *canvas_example_text(JSContext *ctx, JSValueConst v, size_t *len)
{
    JSValue s;
    const char *text;

    if (!concolic_is(v)) return JS_ToCStringLen(ctx, len, v);
    if (!concolic_example_present(v)) return NULL;
    s = concolic_example_string(ctx, v);
    text = JS_ToCStringLen(ctx, len, s);
    JS_FreeValue(ctx, s);
    return text;
}

JSValue canvas_inputs_derive(JSContext *ctx, JSValueConst list, const char *op, const void *known, size_t len,
                             JSValue example)
{
    const uint8_t *p = known;
    uint64_t h = 0xcbf29ce484222325u;
    uint32_t n, i;
    char digest[64];
    JSValue all, v;

    if (JS_IsUndefined(list) || JS_IsException(example)) return example;
    all = JS_NewArray(ctx);
    CHECK(!JS_IsException(all), "a canvas answer's operands could not be allocated");
    n = ci_count(ctx, list);
    for (i = 0; i < n; i++)
        JS_DefinePropertyValueUint32(ctx, all, i, JS_GetPropertyUint32(ctx, list, i), JS_PROP_C_W_E);
    if (known != NULL) {
        for (size_t k = 0; k < len; k++) h = (h ^ p[k]) * 0x100000001b3u;
        snprintf(digest, sizeof digest, "bytes(%zu):%016llx", len, (unsigned long long)h);
        JS_DefinePropertyValueUint32(ctx, all, n, JS_NewString(ctx, digest), JS_PROP_C_W_E);
    }
    v = concolic_new_derived_list(ctx, op, all, example);
    JS_FreeValue(ctx, all);
    CHECK(!JS_IsUninitialized(v), "a canvas's list of unknowns holds none");
    return v;
}
