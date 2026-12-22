/* HTML §6.12.1 "The popover target attributes": the PopoverTargetAttributes mixin and get the popover target element.
   The activation behavior over them is core/html/button_command.c's. */
#include "check.h"
#include "core/html/popover_target.h"

#include "core/dom/element.h"
#include "core/dom/element_reference.h"
#include "core/dom/node.h"
#include "core/html/html_form.h"
#include "core/html/popover.h"
#include "core/idl_args.h"

static const EnumeratedKeyword ACTION_KW[] = {
    { "toggle", POPOVER_TARGET_TOGGLE }, { "show", POPOVER_TARGET_SHOW }, { "hide", POPOVER_TARGET_HIDE }, { NULL, 0 }
};
const EnumeratedAttribute POPOVER_TARGET_ACTION_ATTRIBUTE = {
    ACTION_KW, POPOVER_TARGET_TOGGLE, POPOVER_TARGET_TOGGLE, POPOVER_TARGET_TOGGLE
};

int popover_target_action(const lxb_dom_node_t *button)
{
    const EnumeratedAttribute *a = &POPOVER_TARGET_ACTION_ATTRIBUTE;

    return enumerated_attribute_state(lxb_dom_interface_element((lxb_dom_node_t *)button), "popovertargetaction",
                                      a->keywords, a->missing, a->empty, a->invalid);
}

lxb_dom_node_t *popover_target_element(JSContext *ctx, lxb_dom_node_t *node)
{
    JSValue wrap, owner;
    lxb_dom_node_t *p;
    bool submits;

    if (node->type != LXB_DOM_NODE_TYPE_ELEMENT || node->ns != LXB_NS_HTML) return NULL;
    p = element_reference_get(ctx, node, ELEMENT_REF_POPOVERTARGET);   /* step 4, asked first: most nodes have none */
    if (!p || p->ns != LXB_NS_HTML) return NULL;                       /* step 5 */
    wrap = node_wrap(ctx, node);
    owner = html_form_owner_of(ctx, wrap);
    submits = !JS_IsNull(owner) && !JS_IsUndefined(owner) && html_form_is_submit_button(ctx, wrap);
    if (!html_form_is_button(ctx, wrap) || submits || html_form_control_is_disabled(ctx, wrap)) p = NULL; /* steps 1-3 */
    JS_FreeValue(ctx, owner);
    JS_FreeValue(ctx, wrap);
    return p && popover_attribute_state(lxb_dom_interface_element(p)) != POPOVER_STATE_NONE ? p : NULL;   /* step 6 */
}

static int g_id_set_element = -1;

static JSValue js_target_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *n = node_of(this_val), *t;

    (void)magic;
    if (!n) return JS_ThrowTypeError(ctx, "Illegal invocation");
    t = element_reference_get(ctx, n, ELEMENT_REF_POPOVERTARGET);
    return t ? node_wrap(ctx, t) : JS_NULL;
}

static JSValue js_target_set(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    (void)magic;
    element_reference_set(ctx, this_val, ELEMENT_REF_POPOVERTARGET, val);
    return JS_UNDEFINED;
}

void popover_target_declare(JSContext *ctx)
{
    g_id_set_element = idl_setter_id(ctx, IDL_INTERFACE_NULLABLE, false, js_target_set, 0);
    idl_iface_brand(node_class_id());
    idl_iface_narrow(element_is);
}

void popover_target_install(JSContext *ctx, JSValueConst proto)
{
    idl_install_accessor(ctx, proto, "popoverTargetElement", js_target_get, 0, g_id_set_element);
}
