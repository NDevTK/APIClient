/* HTML §2.6.1's reflected `T? extends Element` attribute. The explicitly set attr-element is an internal slot of the
   element, so each flow has its own; the setter writes the content attribute as the empty string, and any other write
   of it drops the slot.

   Named residual. Not covered: the slot holds the element alive, where the standard's reference is weak. Next diff
   builds: a WeakRef held there. Absence shows as: an element removed from every tree and named by no script that a
   FinalizationRegistry never reports, because a button's popoverTargetElement was set to it. */
#include <string.h>

#include "check.h"
#include "core/dom/element_reference.h"

#include "core/dom/element.h"
#include "core/dom/node.h"
#include "core/dom/shadow_root.h"
#include "solver/dom_cow.h"

static const struct { const char *attr, *slot; } REFS[ELEMENT_REF_N] = {
    { "popovertarget", "explicitly set popovertarget element" },
    { "commandfor", "explicitly set commandfor element" },
};

lxb_dom_node_t *element_first_by_id(lxb_dom_node_t *root, const char *id, size_t len)
{
    lxb_dom_node_t *n;

    for (n = root; n; n = node_next_in(n, root)) {
        size_t have = 0;
        const char *v;

        if (n->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
        v = (const char *)lxb_dom_element_get_attribute(lxb_dom_interface_element(n), (const lxb_char_t *)"id", 2,
                                                        &have);
        if (v && have == len && !memcmp(v, id, len)) return n;
    }
    return NULL;
}

/* "a descendant of any of element's shadow-including ancestors", asked from the candidate's side. */
static bool ref_reachable(const lxb_dom_node_t *el, const lxb_dom_node_t *candidate)
{
    const lxb_dom_node_t *a;

    for (a = candidate->parent; a; a = a->parent)
        if (a != el && shadow_root_is_shadow_including_inclusive_ancestor(a, el)) return true;
    return false;
}

lxb_dom_node_t *element_reference_get(JSContext *ctx, const lxb_dom_node_t *el, ElementReference ref)
{
    JSValue v = node_internal_slot(el, REFS[ref].slot);
    lxb_dom_node_t *n;
    const char *id;
    size_t len = 0;

    if (!JS_IsUninitialized(v)) {
        n = node_of(v);
        JS_FreeValue(ctx, v);
        DCHECK(n != NULL, "an explicitly set attr-element is no node");
        return ref_reachable(el, n) ? n : NULL;
    }
    id = (const char *)lxb_dom_element_get_attribute(lxb_dom_interface_element((lxb_dom_node_t *)el),
                                                     (const lxb_char_t *)REFS[ref].attr, strlen(REFS[ref].attr), &len);
    return id ? element_first_by_id(node_root((lxb_dom_node_t *)el), id, len) : NULL;
}

void element_reference_set(JSContext *ctx, JSValueConst el, ElementReference ref, JSValueConst value)
{
    if (JS_IsNull(value)) {
        dom_cow_remove_attribute(element_of_value(el), REFS[ref].attr);
        node_internal_slot_clear(ctx, node_of(el), REFS[ref].slot);
        return;
    }
    DCHECK(element_is(value), "a reflected element attribute was set to something that is neither an Element nor null");
    element_attr_set(ctx, el, REFS[ref].attr, "");
    node_internal_slot_set(ctx, node_of(el), REFS[ref].slot, value);   /* after the change steps, which drop it */
}

void element_reference_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local)
{
    int i;

    if ((ns && *ns) || !local) return;
    for (i = 0; i < ELEMENT_REF_N; i++)
        if (!strcmp(local, REFS[i].attr) && !JS_IsUndefined(node_internal_slots_peek(lxb_dom_interface_node(el))))
            node_internal_slot_clear(ctx, lxb_dom_interface_node(el), REFS[i].slot);
}
