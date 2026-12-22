/* A port of Blink's TextControlElement::SetValueBeforeFirstUserEditIfNotSet and DispatchFormControlChangeEvent. See
   text_control_change.h. */
#include "check.h"
#include "core/dom/node.h"
#include "core/html/html_form.h"
#include "core/html/text_control_change.h"
#include "solver/concolic.h"

/* The value before the person's first uncommitted edit; absent where they have none. */
#define TCC_BEFORE "valueBeforeUserEdit"

static bool tcc_edited(JSContext *ctx, const lxb_dom_node_t *n)
{
    JSValue before = node_internal_slot(n, TCC_BEFORE);
    bool edited = !JS_IsUninitialized(before);

    JS_FreeValue(ctx, before);
    return edited;
}

void text_control_change_begins(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_node_t *n = node_of(wrap);
    JSValue v;

    if (tcc_edited(ctx, n)) return;
    v = html_form_control_value(ctx, wrap);
    node_internal_slot_set(ctx, n, TCC_BEFORE, v);
    JS_FreeValue(ctx, v);
}

/* Whether two values are one string, an unknown standing for its example, which is what the person sees. */
static bool tcc_same(JSContext *ctx, JSValueConst a, JSValueConst b)
{
    JSValue x = concolic_is(a) ? concolic_example(ctx, a) : JS_DupValue(ctx, a);
    JSValue y = concolic_is(b) ? concolic_example(ctx, b) : JS_DupValue(ctx, b);
    bool same = JS_IsStrictEqual(ctx, x, y);

    JS_FreeValue(ctx, x);
    JS_FreeValue(ctx, y);
    return same;
}

void text_control_change_made(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_node_t *n = node_of(wrap);
    JSValue before = node_internal_slot(n, TCC_BEFORE);
    JSValue now = html_form_control_value(ctx, wrap);

    DCHECK(!JS_IsUninitialized(before), "a person's edit was made without text_control_change_begins before it");
    if (tcc_same(ctx, before, now)) node_internal_slot_clear(ctx, n, TCC_BEFORE);
    JS_FreeValue(ctx, before);
    JS_FreeValue(ctx, now);
}

bool text_control_change_commit(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_node_t *n = node_of(wrap);
    JSValue before, now;
    bool changed;

    if (n == NULL || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return false;
    before = node_internal_slot(n, TCC_BEFORE);
    if (JS_IsUninitialized(before)) return false;
    now = html_form_control_value(ctx, wrap);
    changed = !tcc_same(ctx, before, now);
    JS_FreeValue(ctx, before);
    JS_FreeValue(ctx, now);
    node_internal_slot_clear(ctx, n, TCC_BEFORE);
    if (changed) html_form_set_user_validity(ctx, wrap);
    return changed;
}

void text_control_change_drop(JSContext *ctx, lxb_dom_element_t *el)
{
    lxb_dom_node_t *n = lxb_dom_interface_node(el);

    if (tcc_edited(ctx, n)) node_internal_slot_clear(ctx, n, TCC_BEFORE);
}
