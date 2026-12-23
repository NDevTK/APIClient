/* HTML §4.16.3's pseudo-classes over control state: see core/html/control_pseudo_class.h. */
#include "check.h"
#include "quickjs.h"
#include "core/dom/attr_list.h"
#include "core/dom/node.h"
#include "core/html/constraint_validation.h"
#include "core/html/control_pseudo_class.h"
#include "core/html/global_attributes.h"
#include "core/html/html_form.h"
#include "core/html/input_checkedness.h"
#include "core/html/media_element.h"
#include "solver/concolic.h"

static bool cp_tag(const lxb_dom_node_t *n, lxb_tag_id_t tag) { return n->ns == LXB_NS_HTML && n->local_name == tag; }

static bool cp_has(lxb_dom_node_t *n, const char *attr)
{
    return dom_attr_get_ns(lxb_dom_interface_element(n), NULL, attr) != NULL;
}

/* Whether a control of `form`, or a listed one inside the fieldset `under`, is invalid. */
static bool cp_any_invalid(JSContext *ctx, JSValueConst form, const lxb_dom_node_t *under)
{
    JSValue list = html_form_submittable_controls(ctx, form), len = JS_GetPropertyStr(ctx, list, "length");
    uint32_t n = 0;
    bool any = false;

    JS_ToUint32(ctx, &n, len);
    JS_FreeValue(ctx, len);
    for (uint32_t i = 0; i < n && !any; i++) {
        JSValue c = JS_GetPropertyUint32(ctx, list, i);
        const lxb_dom_node_t *p = node_of(c);

        while (under != NULL && p != NULL && p != under) p = p->parent;
        any = p != NULL && constraint_validation_is_candidate(ctx, c) && constraint_validation_flags(ctx, c) != 0;
        JS_FreeValue(ctx, c);
    }
    JS_FreeValue(ctx, list);
    return any;
}

/* Whether a listed element in the fieldset's subtree is invalid, whichever form owns it. */
static bool cp_fieldset_invalid(JSContext *ctx, lxb_dom_node_t *fieldset)
{
    for (lxb_dom_node_t *n = node_next_in(fieldset, fieldset); n != NULL; n = node_next_in(n, fieldset)) {
        JSValue w;
        bool bad;

        if (n->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
        w = node_wrap(ctx, n);
        bad = html_form_is_submittable(ctx, w) && constraint_validation_is_candidate(ctx, w) &&
              constraint_validation_flags(ctx, w) != 0;
        JS_FreeValue(ctx, w);
        if (bad) return true;
    }
    return false;
}

static bool cp_validity(JSContext *ctx, lxb_dom_node_t *n, JSValueConst w, lxb_css_selector_pseudo_class_id_t id)
{
    const bool range = id == LXB_CSS_SELECTOR_PSEUDO_CLASS_IN_RANGE || id == LXB_CSS_SELECTOR_PSEUDO_CLASS_OUT_OF_RANGE;
    const bool user = id == LXB_CSS_SELECTOR_PSEUDO_CLASS_USER_VALID || id == LXB_CSS_SELECTOR_PSEUDO_CLASS_USER_INVALID;
    const bool good = id == LXB_CSS_SELECTOR_PSEUDO_CLASS_VALID || id == LXB_CSS_SELECTOR_PSEUDO_CLASS_USER_VALID ||
                      id == LXB_CSS_SELECTOR_PSEUDO_CLASS_IN_RANGE;
    uint32_t flags;

    if (!user && !range && cp_tag(n, LXB_TAG_FORM)) return cp_any_invalid(ctx, w, NULL) != good;
    if (!user && !range && cp_tag(n, LXB_TAG_FIELDSET)) return cp_fieldset_invalid(ctx, n) != good;
    if (!html_form_is_submittable(ctx, w) || !constraint_validation_is_candidate(ctx, w)) return false;
    if (user && !html_form_user_validity(n)) return false;
    if (range && !constraint_validation_has_range(n)) return false;
    flags = constraint_validation_flags(ctx, w);
    if (range) flags &= (1u << CV_RANGE_UNDERFLOW) | (1u << CV_RANGE_OVERFLOW);
    return (flags == 0) == good;
}

/* `:default`: a form's default button, a checkbox or radio button with a `checked` attribute, an option with a `selected`
   one. */
static bool cp_default(JSContext *ctx, lxb_dom_node_t *n, JSValueConst w)
{
    HtmlInputState st = html_form_input_state(n);
    JSValue form, list;
    bool is = false, found = false;

    if (cp_tag(n, LXB_TAG_OPTION)) return cp_has(n, "selected");
    if (cp_tag(n, LXB_TAG_INPUT) && (st == INPUT_STATE_CHECKBOX || st == INPUT_STATE_RADIO)) return cp_has(n, "checked");
    if (!html_form_is_submit_button(ctx, w)) return false;
    form = html_form_owner_of(ctx, w);
    if (JS_IsObject(form)) {
        list = html_form_submittable_controls(ctx, form);
        for (uint32_t i = 0; !found; i++) {
            JSValue c = JS_GetPropertyUint32(ctx, list, i);

            found = JS_IsUndefined(c) || html_form_is_submit_button(ctx, c);
            is = found && node_of(c) == n;
            JS_FreeValue(ctx, c);
        }
        JS_FreeValue(ctx, list);
    }
    JS_FreeValue(ctx, form);
    return is;
}

/* `:read-write`: an input whose `readonly` applies or a textarea, mutable; otherwise an editing host or an editable element. */
static bool cp_read_write(JSContext *ctx, lxb_dom_node_t *n, JSValueConst w)
{
    if (cp_tag(n, LXB_TAG_TEXTAREA)) return html_form_textarea_is_mutable(ctx, w);
    if (cp_tag(n, LXB_TAG_INPUT))
        return html_form_readonly_applies(html_form_input_state(n)) && html_form_input_is_mutable(ctx, w);
    return html_editing_host_of(n) != NULL;
}

/* `:placeholder-shown`: the placeholder is shown while the control shows no text; an unknown value is not the empty one. */
static bool cp_placeholder_shown(JSContext *ctx, lxb_dom_node_t *n)
{
    HtmlInputState st = html_form_input_state(n);
    JSValue v;
    bool empty = false;

    if (!cp_has(n, "placeholder")) return false;
    if (cp_tag(n, LXB_TAG_INPUT)) {
        if (st != INPUT_STATE_TEXT && st != INPUT_STATE_SEARCH && st != INPUT_STATE_TEL && st != INPUT_STATE_URL &&
            st != INPUT_STATE_EMAIL && st != INPUT_STATE_PASSWORD && st != INPUT_STATE_NUMBER)
            return false;
    } else if (!cp_tag(n, LXB_TAG_TEXTAREA)) {
        return false;
    }
    v = html_form_shown_value(ctx, lxb_dom_interface_element(n));
    if (!concolic_is(v)) {
        size_t len = 1;
        const char *s = JS_ToCStringLen(ctx, &len, v);

        CHECK(s != NULL, "OOM reading a control's value for a selector");
        empty = len == 0;
        JS_FreeCString(ctx, s);
    }
    JS_FreeValue(ctx, v);
    return empty;
}

bool control_pseudo_class_matches(JSContext *realm, lxb_dom_node_t *node, lxb_css_selector_pseudo_class_id_t id)
{
    JSValue w;
    bool control, required, is;

    if (realm == NULL) return false;
    w = node_wrap(realm, node);
    CHECK(JS_IsObject(w), "OOM asking a control's state for a selector");
    switch (id) {
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_REQUIRED:
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_OPTIONAL:
        control = cp_tag(node, LXB_TAG_INPUT) || cp_tag(node, LXB_TAG_SELECT) || cp_tag(node, LXB_TAG_TEXTAREA) ||
                  cp_tag(node, LXB_TAG_BUTTON);
        required = control && !cp_tag(node, LXB_TAG_BUTTON) && cp_has(node, "required") &&
                   (!cp_tag(node, LXB_TAG_INPUT) || constraint_validation_required_applies(html_form_input_state(node)));
        is = control && required == (id == LXB_CSS_SELECTOR_PSEUDO_CLASS_REQUIRED);
        break;
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_VALID:
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_INVALID:
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_USER_VALID:
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_USER_INVALID:
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_IN_RANGE:
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_OUT_OF_RANGE:
        is = cp_validity(realm, node, w, id);
        break;
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_DEFAULT:
        is = cp_default(realm, node, w);
        break;
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_READ_WRITE:
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_READ_ONLY:
        is = cp_read_write(realm, node, w) == (id == LXB_CSS_SELECTOR_PSEUDO_CLASS_READ_WRITE);
        break;
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_PLACEHOLDER_SHOWN:
        is = cp_placeholder_shown(realm, node);
        break;
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_PLAYING:
        is = media_element_is(node) && !media_element_flag(realm, w, MEDIA_FLAG_PAUSED);
        break;
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_PAUSED:
        is = media_element_is(node) && media_element_flag(realm, w, MEDIA_FLAG_PAUSED);
        break;
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_MUTED:
        is = media_element_is(node) && media_element_flag(realm, w, MEDIA_FLAG_MUTED);
        break;
    case LXB_CSS_SELECTOR_PSEUDO_CLASS_SEEKING:
        is = media_element_is(node) && media_element_flag(realm, w, MEDIA_FLAG_SEEKING);
        break;
    default:
        is = false;
    }
    JS_FreeValue(realm, w);
    return is;
}
