/* A port of Blink's HTMLElement::HandleKeyboardActivation, KeyboardClickableInputTypeView, BaseCheckableInputType,
   RadioInputType, HTMLAnchorElementBase::DefaultEventHandler and HTMLFormElement::SubmitImplicitly. See
   keyboard_activation.h.
   Named residual. Not covered: the arrow keys that move a radio button group's choice, a menu list's and a list box's
   keys, a range's and a date's, and a link that is an SVG `a`. Next diff builds the group's move (focus the next button
   of the group, then click it). Absence shows as: an arrow key on a focused radio button leaving the group as it was. */
#include <string.h>

#include "check.h"
#include "core/dom/node.h"
#include "core/html/html_details.h"
#include "core/html/html_form.h"
#include "core/html/hyperlink.h"
#include "core/input/keyboard_activation.h"
#include "core/input/mouse_pointer.h"

/* Which keys click an element. */
typedef enum {
    KA_NONE = 0,
    KA_LINK,        /* Enter, at its keydown */
    KA_BUTTON,      /* Enter at its keypress, Space at its keyup */
    KA_CHECKABLE,   /* Space at its keyup */
} KaKind;

static KaKind ka_kind(JSContext *ctx, JSValueConst el)
{
    lxb_dom_node_t *n = node_of(el);

    if (n == NULL || n->type != LXB_DOM_NODE_TYPE_ELEMENT) return KA_NONE;
    if (html_form_is_button(ctx, el) || html_summary_is_for_parent_details(n)) return KA_BUTTON;
    switch (html_form_input_state(n)) {
    case INPUT_STATE_FILE:
    case INPUT_STATE_COLOR:    return KA_BUTTON;
    case INPUT_STATE_CHECKBOX:
    case INPUT_STATE_RADIO:    return KA_CHECKABLE;
    case INPUT_STATE_NONE:     return hyperlink_has_activation(ctx, el) ? KA_LINK : KA_NONE;
    default:                   return KA_NONE;
    }
}

static bool ka_active(JSContext *ctx, JSValueConst el)
{
    JSValue active = mouse_pointer_get(ctx, MOUSE_POINTER_ACTIVE);
    bool is = JS_IsObject(active) && JS_VALUE_GET_PTR(active) == JS_VALUE_GET_PTR(el);

    JS_FreeValue(ctx, active);
    return is;
}

bool keyboard_activation_clicks(JSContext *ctx, JSValueConst el, KeyboardActivationEvent at, const char *key)
{
    KaKind kind = ka_kind(ctx, el);
    bool enter = strcmp(key, "Enter") == 0, space = strcmp(key, " ") == 0;

    switch (at) {
    case KEYBOARD_ACTIVATION_DOWN:  return enter && kind == KA_LINK;
    case KEYBOARD_ACTIVATION_PRESS: return enter && kind == KA_BUTTON;
    case KEYBOARD_ACTIVATION_UP:
        /* Blink leaves a radio button that is checked as it is. */
        if (html_form_input_state(node_of(el)) == INPUT_STATE_RADIO && html_form_control_checked(ctx, el)) return false;
        return space && (kind == KA_BUTTON || kind == KA_CHECKABLE) && ka_active(ctx, el);
    }
    DFAIL("a key event that is no keydown, keypress or keyup was asked whether it clicks");
    return false;
}

bool keyboard_activation_takes_space(JSContext *ctx, JSValueConst el)
{
    KaKind kind = ka_kind(ctx, el);

    return kind == KA_BUTTON || kind == KA_CHECKABLE;
}

void keyboard_activation_hold(JSContext *ctx, JSValueConst el)
{
    DCHECK(keyboard_activation_takes_space(ctx, el), "Space was held at an element that does not take it");
    mouse_pointer_set(ctx, MOUSE_POINTER_ACTIVE, el);
}

void keyboard_activation_release(JSContext *ctx, JSValueConst el)
{
    if (ka_active(ctx, el)) mouse_pointer_set(ctx, MOUSE_POINTER_ACTIVE, JS_NULL);
}

bool keyboard_activation_submits(JSContext *ctx, JSValueConst el)
{
    HtmlInputState st = html_form_input_state(node_of(el));

    return st != INPUT_STATE_NONE && ka_kind(ctx, el) != KA_BUTTON;
}

/* The states HTML §4.10.22.2 Implicit submission lists for an implicit submission field. */
static bool ka_is_submission_field(JSValueConst el)
{
    switch (html_form_input_state(node_of(el))) {
    case INPUT_STATE_TEXT:
    case INPUT_STATE_SEARCH:
    case INPUT_STATE_TEL:
    case INPUT_STATE_URL:
    case INPUT_STATE_EMAIL:
    case INPUT_STATE_PASSWORD:
    case INPUT_STATE_NUMBER: return true;
    default:                 return false;
    }
}

/* The section ends at a disabled default button whatever the control. Chrome 159.0.8154.112 does for a submission field
   and goes on to the next submit button from another control, a checkbox. */
JSValue keyboard_activation_implicit_submission(JSContext *ctx, JSValueConst control, bool *submits)
{
    JSValue form = html_form_owner_of(ctx, control), controls;
    bool field = ka_is_submission_field(control), ends = false;
    uint32_t n = 0, i, fields = 0;

    *submits = false;
    if (!html_form_is_form_element(form)) {
        JS_FreeValue(ctx, form);
        return JS_NULL;
    }
    controls = html_form_submittable_controls(ctx, form);
    {
        JSValue len = JS_GetPropertyStr(ctx, controls, "length");

        JS_ToUint32(ctx, &n, len);
        JS_FreeValue(ctx, len);
    }
    for (i = 0; i < n && !ends; i++) {
        JSValue c = JS_GetPropertyUint32(ctx, controls, i);

        if (html_form_is_submit_button(ctx, c)) {
            if (!html_form_control_is_disabled(ctx, c)) {
                JS_FreeValue(ctx, controls);
                JS_FreeValue(ctx, form);
                return c;
            }
            ends = field;
        } else if (ka_is_submission_field(c)) {
            fields++;
        }
        JS_FreeValue(ctx, c);
    }
    JS_FreeValue(ctx, controls);
    if (ends || !field || fields != 1) {
        JS_FreeValue(ctx, form);
        return JS_NULL;
    }
    *submits = true;
    return form;
}
