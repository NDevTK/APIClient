/* HTML §4.10.4 The label element: "The label element's exact default presentation and behavior, however, should
   match platform label behavior." The behavior is Chrome 159.0.8154.112's: the labeled control is focused, then
   clicked by an event that copies the label's click. */
#include "check.h"
#include "core/html/html_label.h"

#include "core/dom/attr_list.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/dom/shadow_root.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/events/pointer_event.h"
#include "core/html/focus.h"
#include "core/html/html_form.h"

/* The caller's phase: 0 at the first entry, then the request in flight. */
enum { LABEL_ENTER = 0, LABEL_FOCUS, LABEL_CLICK };

static bool has_attr(const lxb_dom_node_t *n, const char *name)
{
    return dom_attr_get_ns(lxb_dom_interface_element((lxb_dom_node_t *)n), NULL, name) != NULL;
}

/* HTML §3.2.5.2.7 "Interactive content". */
static bool is_interactive_content(const lxb_dom_node_t *n)
{
    if (n->type != LXB_DOM_NODE_TYPE_ELEMENT || n->ns != LXB_NS_HTML) return false;
    switch (n->local_name) {
    case LXB_TAG_A: return has_attr(n, "href");
    case LXB_TAG_AUDIO: case LXB_TAG_VIDEO: return has_attr(n, "controls");
    case LXB_TAG_IMG: return has_attr(n, "usemap");
    case LXB_TAG_INPUT: return html_form_input_state(n) != INPUT_STATE_HIDDEN;
    case LXB_TAG_BUTTON: case LXB_TAG_DETAILS: case LXB_TAG_EMBED: case LXB_TAG_IFRAME: case LXB_TAG_LABEL:
    case LXB_TAG_SELECT: case LXB_TAG_TEXTAREA:
        return true;
    default:
        return false;
    }
}

/* "The activation behavior of a label element for events targeted at interactive content descendants of a label
   element, and any descendants of those interactive content descendants, must be to do nothing", and an event at the
   labeled control is already the control's. */
static bool click_is_a_descendants(const lxb_dom_node_t *label, const lxb_dom_node_t *control,
                                   const lxb_dom_node_t *target)
{
    const lxb_dom_node_t *n;

    for (n = target; n && n != label;
         n = n->parent ? n->parent
                       : shadow_root_is(n) ? lxb_dom_interface_node(shadow_root_host((lxb_dom_node_t *)n)) : NULL)
        if (n == control || is_interactive_content(n)) return true;
    return false;
}

bool html_label_activation_has(JSContext *ctx, JSValueConst el)
{
    return html_form_label_control(ctx, node_of(el)) != NULL;
}

int html_label_activation_run(JSContext *ctx, JSValueConst el, JSValueConst ev, uint8_t *phase, uint8_t *call_phase,
                              JSValue *cb, int cb_cap, JSValue in, JSValue **out_cb, int *out_argc)
{
    lxb_dom_node_t *label = node_of(el), *control = NULL;
    JSValue wrap = JS_UNDEFINED;
    JSContext *realm = NULL;
    int r;

    /* The control is asked again after the focus, whose listeners are the page's. */
    if (*call_phase == 0) {
        control = html_form_label_control(ctx, label);
        if (control) wrap = node_wrap(ctx, control);
        if (control) realm = document_active_realm_of(lxb_dom_interface_node(control->owner_document));
    }
    if (*phase == LABEL_ENTER) {
        JSValue t = event_target(ctx, ev);
        lxb_dom_node_t *target = node_of(t);

        DCHECK(*call_phase == 0, "a label's activation behavior was entered with a request already in flight");
        JS_FreeValue(ctx, t);
        if (!control || !realm || !document_fully_active(realm) || click_is_a_descendants(label, control, target)) {
            JS_FreeValue(ctx, wrap);
            JS_FreeValue(ctx, in);
            return 0;
        }
        *phase = LABEL_FOCUS;
    }
    if (*phase == LABEL_FOCUS) {
        /* HTML §6.6.4's focusing steps, which do nothing for a control that is no focusable area. */
        r = focus_element_run(realm ? realm : ctx, wrap, call_phase, cb, cb_cap, in, out_cb, out_argc);
        in = JS_UNDEFINED;
        if (r) {
            JS_FreeValue(ctx, wrap);
            return r;
        }
        *phase = LABEL_CLICK;
        control = html_form_label_control(ctx, label);
        if (!control) return 0;
        wrap = node_wrap(ctx, control);
    }
    DCHECK(*phase == LABEL_CLICK, "a label's activation behavior resumed at a phase it does not have");
    if (*call_phase == 0) {
        JSContext *view = document_active_realm_of(lxb_dom_interface_node(control->owner_document));
        JSValue w = view ? JS_GetGlobalObject(view) : JS_NULL, click;

        click = pointer_event_new_simulated_click(ctx, w, ev);
        JS_FreeValue(ctx, w);
        CHECK(!JS_IsException(click), "a label's click on its labeled control could not be allocated");
        r = event_target_simulated_click_run(ctx, call_phase, cb, cb_cap, wrap, click, in, out_cb, out_argc);
        JS_FreeValue(ctx, click);
    } else {
        r = event_target_simulated_click_run(ctx, call_phase, cb, cb_cap, JS_UNDEFINED, JS_UNDEFINED, in, out_cb,
                                             out_argc);
    }
    JS_FreeValue(ctx, wrap);
    return r;
}
