/* The mouse pointer's state in one document. It is an object of the document's realm, so each flow writes its own copy:
   a world that captures the pointer retargets the events of its own press alone.

   A removal is followed as Blink's MouseEventManager and PointerEventManager do (159.0.8154.112): the pressed element's
   ends the click, the pending capture's clears it, and the events go on at the nearest element that stays. */
#include "check.h"
#include "core/input/mouse_pointer.h"

#include "core/agent_state.h"
#include "core/dom/element.h"
#include "core/dom/node.h"
#include "core/dom/shadow_root.h"
#include "core/realm.h"

/* The record's elements after the MousePointerSlots. */
#define MOUSE_POINTER_BUTTON MOUSE_POINTER_SLOTS

static JSClassID g_slot = JS_INVALID_CLASS_ID;

static JSValue record_get(JSContext *ctx, uint32_t i)
{
    JSValue rec = realm_value_get(ctx, g_slot), v = JS_GetPropertyUint32(ctx, rec, i);

    JS_FreeValue(ctx, rec);
    return v;
}

static void record_set(JSContext *ctx, uint32_t i, JSValue v)
{
    JSValue rec = realm_value_get(ctx, g_slot);

    JS_DefinePropertyValueUint32(ctx, rec, i, v, JS_PROP_C_W_E);
    JS_FreeValue(ctx, rec);
}

JSValue mouse_pointer_get(JSContext *ctx, MousePointerSlot slot)
{
    JSValue v = record_get(ctx, slot);

    DCHECK(JS_IsNull(v) || node_of(v) != NULL, "the mouse pointer's record holds something that is no element");
    return v;
}

void mouse_pointer_set(JSContext *ctx, MousePointerSlot slot, JSValueConst el)
{
    DCHECK(slot < MOUSE_POINTER_SLOTS && (JS_IsNull(el) || (node_of(el) && node_of(el)->type == LXB_DOM_NODE_TYPE_ELEMENT)),
           "the mouse pointer's record was given something that is no element");
    record_set(ctx, slot, JS_DupValue(ctx, el));
}

void mouse_pointer_press(JSContext *ctx, JSValueConst el)
{
    mouse_pointer_end(ctx);   /* a press whose document stopped being active ended without its last event */
    mouse_pointer_set(ctx, MOUSE_POINTER_DOWN, el);
    mouse_pointer_set(ctx, MOUSE_POINTER_OVER, el);
    record_set(ctx, MOUSE_POINTER_BUTTON, JS_TRUE);
}

void mouse_pointer_release(JSContext *ctx) { record_set(ctx, MOUSE_POINTER_BUTTON, JS_FALSE); }

void mouse_pointer_end(JSContext *ctx)
{
    for (int i = 0; i < MOUSE_POINTER_SLOTS; i++) record_set(ctx, i, JS_NULL);
    mouse_pointer_release(ctx);
}

bool mouse_pointer_pressed(JSContext *ctx)
{
    JSValue v = record_get(ctx, MOUSE_POINTER_BUTTON);

    DCHECK(JS_IsBool(v), "the mouse pointer's record does not say whether a button is down");
    return JS_VALUE_GET_BOOL(v);
}

void mouse_pointer_removed(JSContext *ctx, lxb_dom_node_t *root, lxb_dom_node_t *parent)
{
    static const uint8_t HELD[] = { MOUSE_POINTER_PENDING, MOUSE_POINTER_DOWN, MOUSE_POINTER_OVER };

    DCHECK(root->parent != parent, "the mouse pointer was told of a removal that has not happened");
    for (size_t i = 0; i < sizeof HELD; i++) {
        JSValue el = record_get(ctx, HELD[i]);

        if (!JS_IsNull(el) && shadow_root_is_shadow_including_inclusive_ancestor(root, node_of(el))) {
            JSValue stays = JS_NULL;

            if (HELD[i] == MOUSE_POINTER_OVER) {
                lxb_dom_node_t *p = shadow_root_is(parent) ? lxb_dom_interface_node(shadow_root_host(parent)) : parent;

                if (p && p->type == LXB_DOM_NODE_TYPE_ELEMENT) stays = node_wrap(ctx, p);
            }
            record_set(ctx, HELD[i], stays);
        }
        JS_FreeValue(ctx, el);
    }
}

static void mouse_pointer_install(JSContext *ctx)
{
    JSValue rec = JS_NewArray(ctx);

    CHECK(!JS_IsException(rec), "a realm's mouse pointer record could not be allocated");
    realm_value_set(ctx, g_slot, rec);
    mouse_pointer_end(ctx);
}

void mouse_pointer_init(JSContext *ctx)
{
    g_slot = realm_value_declare(ctx, "the mouse pointer over a document (Pointer Events 4 §8)");
    agent_state_realm_slot("element", &g_slot, "the mouse pointer over a document (core/input/mouse_pointer.c)");
    realm_declare_intrinsic(mouse_pointer_install);
}

void mouse_pointer_free(void) { agent_state_reached("element"); }
