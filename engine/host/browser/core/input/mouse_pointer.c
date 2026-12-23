/* The mouse pointer's state in one document. It is an object of the document's realm, so each flow writes its own copy:
   a world that captures the pointer retargets the events of its own press alone.

   A removal is followed as Blink's MouseEventManager, PointerEventManager and Document do (159.0.8154.112): the pressed
   element's ends the click, the pending capture's clears it, and the events and the designation go on at the nearest
   element that stays. */
#include "check.h"
#include "core/input/mouse_pointer.h"

#include "core/agent_state.h"
#include "core/css/pseudo_state_change.h"
#include "core/dom/document.h"
#include "core/dom/element.h"
#include "core/dom/flat_tree.h"
#include "core/dom/node.h"
#include "core/dom/shadow_root.h"
#include "core/html/html_form.h"
#include "core/realm.h"

/* The record's elements after the MousePointerSlots: the facts, then whether each OVER slot holds a stand-in. */
#define MP_FACT(f) ((uint32_t)MOUSE_POINTER_SLOTS + (uint32_t)(f))
#define MP_STANDS_IN(slot) (MP_FACT(MOUSE_POINTER_FACTS) + (uint32_t)((slot) == MOUSE_POINTER_MOUSE_OVER))
#define MP_RECORD_N (MP_FACT(MOUSE_POINTER_FACTS) + 2)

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

static int32_t record_int(JSContext *ctx, uint32_t i)
{
    JSValue v = record_get(ctx, i);

    DCHECK(JS_VALUE_GET_TAG(v) == JS_TAG_INT, "the mouse pointer's record holds a fact that is no integer");
    return JS_VALUE_GET_INT(v);
}

static bool slot_is_over(MousePointerSlot slot)
{
    return slot == MOUSE_POINTER_OVER || slot == MOUSE_POINTER_MOUSE_OVER;
}

JSValue mouse_pointer_get(JSContext *ctx, MousePointerSlot slot)
{
    JSValue v = record_get(ctx, slot);

    DCHECK(JS_IsNull(v) || node_of(v) != NULL, "the mouse pointer's record holds something that is no element");
    return v;
}

void mouse_pointer_set(JSContext *ctx, MousePointerSlot slot, JSValueConst el)
{
    lxb_dom_node_t *now = JS_IsNull(el) ? NULL : node_of(el), *was = NULL;

    DCHECK(slot < MOUSE_POINTER_SLOTS && (JS_IsNull(el) || (now && now->type == LXB_DOM_NODE_TYPE_ELEMENT)),
           "the mouse pointer's record was given something that is no element");
    if (slot == MOUSE_POINTER_HOVER || slot == MOUSE_POINTER_ACTIVE) {
        JSValue old = mouse_pointer_get(ctx, slot);

        was = JS_IsNull(old) ? NULL : node_of(old);
        JS_FreeValue(ctx, old);
        if (was == now) return;
        pseudo_state_designation_changing(ctx, slot == MOUSE_POINTER_HOVER ? RULE_FEATURE_HOVER : RULE_FEATURE_ACTIVE, was,
                                          now);
    }
    record_set(ctx, slot, JS_DupValue(ctx, el));
    if (slot_is_over(slot)) record_set(ctx, MP_STANDS_IN(slot), JS_NewInt32(ctx, 0));
}

bool mouse_pointer_stands_in(JSContext *ctx, MousePointerSlot slot)
{
    DCHECK(slot_is_over(slot), "a stand-in was asked of a slot that has none");
    return record_int(ctx, MP_STANDS_IN(slot)) != 0;
}

int32_t mouse_pointer_fact(JSContext *ctx, MousePointerFact fact) { return record_int(ctx, MP_FACT(fact)); }

void mouse_pointer_set_fact(JSContext *ctx, MousePointerFact fact, int32_t v)
{
    DCHECK(fact < MOUSE_POINTER_FACTS, "the mouse pointer's record was given a fact it does not hold");
    record_set(ctx, MP_FACT(fact), JS_NewInt32(ctx, v));
}

bool mouse_pointer_pressed(JSContext *ctx) { return mouse_pointer_fact(ctx, MOUSE_POINTER_BUTTONS) != 0; }

/* HTML §4.16.3: an element is designated by the pointer itself, by a flat tree descendant's designation, or as the
   labeled control of a label that is designated; `:active` follows the same three (Blink's HTMLLabelElement). */
bool mouse_pointer_designates(MousePointerSlot slot, const lxb_dom_node_t *node)
{
    JSContext *realm = node->owner_document != NULL
                           ? document_active_realm_of(lxb_dom_interface_node(node->owner_document)) : NULL;
    lxb_dom_node_t *n;
    JSValue el;
    bool yes = false;

    DCHECK(slot == MOUSE_POINTER_HOVER || slot == MOUSE_POINTER_ACTIVE, "a pseudo-class read a slot that is no designation");
    if (realm == NULL) return false;
    el = mouse_pointer_get(realm, slot);
    for (n = JS_IsNull(el) ? NULL : node_of(el); n != NULL && !yes; n = flat_tree_parent(n))
        yes = n == node || html_form_label_control(realm, n) == node;
    JS_FreeValue(realm, el);
    return yes;
}

void mouse_pointer_removed(JSContext *ctx, lxb_dom_node_t *root, lxb_dom_node_t *parent)
{
    static const uint8_t HELD[] = { MOUSE_POINTER_PENDING, MOUSE_POINTER_DOWN, MOUSE_POINTER_OVER,
                                    MOUSE_POINTER_MOUSE_OVER, MOUSE_POINTER_HOVER, MOUSE_POINTER_ACTIVE,
                                    MOUSE_POINTER_SELECTING, MOUSE_POINTER_RESIZING, MOUSE_POINTER_SCROLLBAR,
                                    MOUSE_POINTER_SCROLLBAR_OVER };

    DCHECK(root->parent != parent, "the mouse pointer was told of a removal that has not happened");
    for (size_t i = 0; i < sizeof HELD; i++) {
        JSValue el = record_get(ctx, HELD[i]);

        if (!JS_IsNull(el) && shadow_root_is_shadow_including_inclusive_ancestor(root, node_of(el))) {
            JSValue stays = JS_NULL;

            if (HELD[i] != MOUSE_POINTER_PENDING && HELD[i] != MOUSE_POINTER_DOWN && HELD[i] != MOUSE_POINTER_SELECTING &&
                HELD[i] != MOUSE_POINTER_RESIZING && HELD[i] != MOUSE_POINTER_SCROLLBAR &&
                HELD[i] != MOUSE_POINTER_SCROLLBAR_OVER) {
                lxb_dom_node_t *p = shadow_root_is(parent) ? lxb_dom_interface_node(shadow_root_host(parent)) : parent;

                if (p && p->type == LXB_DOM_NODE_TYPE_ELEMENT) stays = node_wrap(ctx, p);
            }
            /* The elements that stay keep their designation, so the cascade has nothing to be told. */
            record_set(ctx, HELD[i], stays);
            if (slot_is_over(HELD[i])) record_set(ctx, MP_STANDS_IN(HELD[i]), JS_NewInt32(ctx, 1));
        }
        JS_FreeValue(ctx, el);
    }
}

static void mouse_pointer_install(JSContext *ctx)
{
    JSValue rec = JS_NewArray(ctx);
    uint32_t i;

    CHECK(!JS_IsException(rec), "a realm's mouse pointer record could not be allocated");
    realm_value_set(ctx, g_slot, rec);
    for (i = 0; i < MP_RECORD_N; i++)
        record_set(ctx, i, i < MOUSE_POINTER_SLOTS ? JS_NULL : JS_NewInt32(ctx, 0));
}

void mouse_pointer_init(JSContext *ctx)
{
    g_slot = realm_value_declare(ctx, "the mouse pointer over a document (Pointer Events 4 §8)");
    agent_state_realm_slot("element", &g_slot, "the mouse pointer over a document (core/input/mouse_pointer.c)");
    realm_declare_intrinsic(mouse_pointer_install);
}

void mouse_pointer_free(void) { agent_state_reached("element"); }
