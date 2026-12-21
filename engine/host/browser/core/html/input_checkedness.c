/* HTML §4.10.5's checkedness and §4.10.5.1.16's radio button group. See input_checkedness.h.

   Each state is an internal slot of the element, so it is per flow. An absent checkedness slot means the checkedness
   tracks the `checked` content attribute, which it does while the dirty checkedness flag is false and no other member
   of the group has turned it off.

   Named residual. Not covered: a radio button that joins a group by its form owner changing in a tree that is not
   connected, and one whose form owner changes because an ancestor form or a form's id did. Next diff builds: the form
   owner's reset for built-in controls at each of §4.10.18.3's moments, which would call
   input_checkedness_group_changed. Absence shows as: two checked radio buttons appended to a detached form both
   reading `checked` until the form is inserted. */
#include <string.h>

#include "check.h"
#include "core/html/input_checkedness.h"

#include "core/agent_state.h"
#include "core/dom/attr_list.h"
#include "core/dom/node.h"
#include "core/html/html_form.h"
#include "core/idl_args.h"
#include "core/rendering/visual_update.h"
#include "core/timing/thread_work.h"

#define SLOT_CHECKEDNESS   "checked"
#define SLOT_DIRTY         "dirtyCheckedness"
#define SLOT_INDETERMINATE "indeterminate"

static int g_id_checked = -1, g_id_indeterminate = -1;

static bool slot_bool(const lxb_dom_element_t *el, const char *name, bool absent)
{
    JSValue v = node_internal_slot(lxb_dom_interface_node(el), name);

    if (JS_IsUninitialized(v)) return absent;
    DCHECK(JS_VALUE_GET_TAG(v) == JS_TAG_BOOL, "a checkedness slot holds something other than a boolean, and this "
                                               "file is its only writer");
    return JS_VALUE_GET_BOOL(v);
}

/* A write that changes nothing records nothing in the flow's delta. §4.16.3's :checked and :indeterminate read the
   state, so a write that changes it may change what the document renders. */
static void slot_set_bool(JSContext *ctx, lxb_dom_element_t *el, const char *name, bool on)
{
    JSValue v = node_internal_slot(lxb_dom_interface_node(el), name);

    if (!JS_IsUninitialized(v) && JS_VALUE_GET_BOOL(v) == on) return;
    node_internal_slot_set(ctx, lxb_dom_interface_node(el), name, JS_NewBool(ctx, on));
    visual_update_document_changed(lxb_dom_interface_node(el)->owner_document);
}

static void slot_clear(JSContext *ctx, lxb_dom_element_t *el, const char *name)
{
    if (JS_IsUninitialized(node_internal_slot(lxb_dom_interface_node(el), name))) return;
    node_internal_slot_clear(ctx, lxb_dom_interface_node(el), name);
    visual_update_document_changed(lxb_dom_interface_node(el)->owner_document);
}

static HtmlInputState state_of(const lxb_dom_element_t *el)
{
    return html_form_input_state(lxb_dom_interface_node(el));
}

/* The element's non-empty name, or NULL. */
static const lxb_char_t *radio_name(lxb_dom_element_t *el, size_t *len)
{
    lxb_dom_attr_t *a = dom_attr_get_ns(el, NULL, "name");
    const lxb_char_t *v = a ? lxb_dom_attr_value(a, len) : NULL;

    return v && *len ? v : NULL;
}

bool input_checkedness(const lxb_dom_element_t *el)
{
    DCHECK(el != NULL, "HTML §4.10.5's checkedness was asked of no element");
    return slot_bool(el, SLOT_CHECKEDNESS, dom_attr_get_ns((lxb_dom_element_t *)el, NULL, "checked") != NULL);
}

bool input_indeterminateness(const lxb_dom_element_t *el)
{
    return slot_bool(el, SLOT_INDETERMINATE, false);
}

bool radio_group_begin(JSContext *ctx, RadioGroupWalk *w, lxb_dom_element_t *el)
{
    JSValue wrap;

    *w = (RadioGroupWalk){ .el = el, .owner = JS_UNDEFINED };
    if (state_of(el) != INPUT_STATE_RADIO) return false;
    w->name = radio_name(el, &w->name_len);
    if (!w->name) return false;
    wrap = node_wrap(ctx, lxb_dom_interface_node(el));
    w->owner = html_form_owner_of(ctx, wrap);
    JS_FreeValue(ctx, wrap);
    w->root = w->cursor = node_root(lxb_dom_interface_node(el));
    return true;
}

lxb_dom_element_t *radio_group_next(JSContext *ctx, RadioGroupWalk *w)
{
    uint64_t walked = 0;
    lxb_dom_element_t *found = NULL;

    while (w->cursor && !found) {
        lxb_dom_node_t *n = w->cursor;
        const lxb_char_t *name;
        size_t len = 0;

        w->cursor = node_next_in(n, w->root);
        walked++;
        if (n == lxb_dom_interface_node(w->el) || html_form_input_state(n) != INPUT_STATE_RADIO) continue;
        name = radio_name(lxb_dom_interface_element(n), &len);
        if (!name || len != w->name_len || memcmp(name, w->name, len) != 0) continue;
        {
            JSValue wrap = node_wrap(ctx, n), owner = html_form_owner_of(ctx, wrap);

            if (JS_VALUE_GET_TAG(owner) == JS_VALUE_GET_TAG(w->owner) &&
                (!JS_IsObject(owner) || JS_VALUE_GET_PTR(owner) == JS_VALUE_GET_PTR(w->owner)))
                found = lxb_dom_interface_element(n);
            JS_FreeValue(ctx, owner);
            JS_FreeValue(ctx, wrap);
        }
    }
    thread_work_charge(THREAD_WORK_DOM_WALK, walked);
    return found;
}

void radio_group_end(JSContext *ctx, RadioGroupWalk *w)
{
    JS_FreeValue(ctx, w->owner);
    w->owner = JS_UNDEFINED;
}

/* §4.10.5.1.16: "if the element's checkedness state is true after the occurrence, the checkedness state of all the
   other elements in the same radio button group must be set to false". HTML groups the radio buttons of any one tree;
   Chrome 159.0.8154.112 leaves two checked ones alone in a tree that is not connected, unless a form owns them. */
static void radio_uncheck_others(JSContext *ctx, lxb_dom_element_t *el)
{
    RadioGroupWalk w;
    lxb_dom_element_t *other;

    if (radio_group_begin(ctx, &w, el) &&
        (JS_IsObject(w.owner) || node_is_connected(lxb_dom_interface_node(el))))
        while ((other = radio_group_next(ctx, &w)) != NULL)
            if (input_checkedness(other)) slot_set_bool(ctx, other, SLOT_CHECKEDNESS, false);
    radio_group_end(ctx, &w);
}

/* Sets the checkedness as the page or the person does, which sets the dirty checkedness flag. */
static void checkedness_set(JSContext *ctx, lxb_dom_element_t *el, bool on)
{
    slot_set_bool(ctx, el, SLOT_CHECKEDNESS, on);
    slot_set_bool(ctx, el, SLOT_DIRTY, true);
    if (on) radio_uncheck_others(ctx, el);
}

void input_checkedness_group_changed(JSContext *ctx, lxb_dom_element_t *el)
{
    if (state_of(el) == INPUT_STATE_RADIO && input_checkedness(el)) radio_uncheck_others(ctx, el);
}

void input_checkedness_reset(JSContext *ctx, lxb_dom_element_t *el)
{
    slot_clear(ctx, el, SLOT_DIRTY);
    slot_clear(ctx, el, SLOT_CHECKEDNESS);
    input_checkedness_group_changed(ctx, el);
}

void input_checkedness_attr_changed(JSContext *ctx, lxb_dom_element_t *el, const char *ns, const char *local,
                                    const char *old_val, const char *val)
{
    if (ns != NULL || state_of(el) == INPUT_STATE_NONE) return;
    if (!strcmp(local, "checked")) {
        /* "When the checked content attribute is added, if the control does not have dirty checkedness, the user
           agent must set the checkedness of the element to true", and to false when it is removed. */
        if ((old_val == NULL) == (val == NULL) || slot_bool(el, SLOT_DIRTY, false)) return;
        slot_clear(ctx, el, SLOT_CHECKEDNESS);
    } else if (strcmp(local, "name") && strcmp(local, "form") && strcmp(local, "type")) {
        return;
    }
    input_checkedness_group_changed(ctx, el);
}

void input_checkedness_cloned(JSContext *ctx, lxb_dom_node_t *src, lxb_dom_node_t *copy)
{
    static const char *const SLOT[] = { SLOT_CHECKEDNESS, SLOT_DIRTY, SLOT_INDETERMINATE };
    size_t i;

    if (html_form_input_state(src) == INPUT_STATE_NONE) return;
    /* HTML names the checkedness and its flag; Chrome 159.0.8154.112 copies the indeterminateness too. */
    for (i = 0; i < sizeof SLOT / sizeof SLOT[0]; i++) {
        JSValue v = node_internal_slot(src, SLOT[i]);

        if (!JS_IsUninitialized(v)) node_internal_slot_set(ctx, copy, SLOT[i], v);
    }
}

/* ---- the legacy activation behaviors ------------------------------------------------------------------------ */

/* The Checkbox state's pre-activation state, an Int32. The Radio Button state's is the member that was checked, which
   may be the element itself, or null. */
enum { PRE_CHECKED = 1, PRE_INDETERMINATE = 2 };

JSValue input_checkedness_pre_activate(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_node_t *n = node_of(wrap);
    lxb_dom_element_t *el = lxb_dom_interface_element(n), *checked = NULL;
    HtmlInputState st = html_form_input_state(n);
    RadioGroupWalk w;
    JSValue pre;

    if (st == INPUT_STATE_CHECKBOX) {
        pre = JS_NewInt32(ctx, (input_checkedness(el) ? PRE_CHECKED : 0) |
                                   (input_indeterminateness(el) ? PRE_INDETERMINATE : 0));
        checkedness_set(ctx, el, !input_checkedness(el));
        if (input_indeterminateness(el)) slot_clear(ctx, el, SLOT_INDETERMINATE);
        return pre;
    }
    if (st != INPUT_STATE_RADIO) return JS_UNDEFINED;
    if (input_checkedness(el)) {
        checked = el;
    } else {
        if (radio_group_begin(ctx, &w, el))
            while ((checked = radio_group_next(ctx, &w)) != NULL && !input_checkedness(checked))
                ;
        radio_group_end(ctx, &w);
    }
    pre = checked ? node_wrap(ctx, lxb_dom_interface_node(checked)) : JS_NULL;
    checkedness_set(ctx, el, true);
    return pre;
}

void input_checkedness_cancel(JSContext *ctx, JSValueConst wrap, JSValueConst pre_state)
{
    lxb_dom_node_t *n = node_of(wrap);
    lxb_dom_element_t *el = lxb_dom_interface_element(n);
    HtmlInputState st = html_form_input_state(n);

    if (st == INPUT_STATE_CHECKBOX && JS_VALUE_GET_TAG(pre_state) == JS_TAG_INT) {
        int pre = JS_VALUE_GET_INT(pre_state);

        checkedness_set(ctx, el, (pre & PRE_CHECKED) != 0);
        if (pre & PRE_INDETERMINATE) slot_set_bool(ctx, el, SLOT_INDETERMINATE, true);
        else slot_clear(ctx, el, SLOT_INDETERMINATE);
    } else if (st == INPUT_STATE_RADIO && JS_IsNull(pre_state)) {
        checkedness_set(ctx, el, false);
    } else if (st == INPUT_STATE_RADIO && JS_IsObject(pre_state)) {
        /* The member that was checked is checked again while it is still in the group. HTML unchecks the element when
           it is not; Chrome 159.0.8154.112 leaves the element checked. */
        lxb_dom_element_t *was = lxb_dom_interface_element(node_of(pre_state)), *m = was == el ? el : NULL;
        RadioGroupWalk w;

        if (!m) {
            if (radio_group_begin(ctx, &w, el))
                while ((m = radio_group_next(ctx, &w)) != NULL && m != was)
                    ;
            radio_group_end(ctx, &w);
        }
        if (m) checkedness_set(ctx, m, true);
    }
}

bool input_checkedness_activation_fires(JSContext *ctx, JSValueConst wrap, JSValueConst pre_state)
{
    lxb_dom_node_t *n = node_of(wrap);
    HtmlInputState st = html_form_input_state(n);

    (void)ctx;
    /* "If the element is not connected, then return." */
    if (!node_is_connected(n)) return false;
    if (st == INPUT_STATE_CHECKBOX) return JS_VALUE_GET_TAG(pre_state) == JS_TAG_INT;
    /* HTML fires both events for every click on a radio button. Chrome 159.0.8154.112 fires neither at one that was
       already checked. */
    if (st == INPUT_STATE_RADIO)
        return !JS_IsUndefined(pre_state) && input_checkedness(lxb_dom_interface_element(n)) &&
               !(JS_IsObject(pre_state) && node_of(pre_state) == n);
    return false;
}

/* ---- the IDL attributes -------------------------------------------------------------------------------------- */

enum { M_CHECKED = 0, M_INDETERMINATE };

static lxb_dom_element_t *input_receiver(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *n = node_of(this_val);

    if (html_form_input_state(n) != INPUT_STATE_NONE) return lxb_dom_interface_element(n);
    JS_ThrowTypeError(ctx, "HTMLInputElement.%s was accessed on something that is not an input element",
                      magic == M_CHECKED ? "checked" : "indeterminate");
    return NULL;
}

static JSValue js_input_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_element_t *el = input_receiver(ctx, this_val, magic);

    if (!el) return JS_EXCEPTION;
    return JS_NewBool(ctx, magic == M_CHECKED ? input_checkedness(el) : input_indeterminateness(el));
}

static JSValue js_input_set(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    lxb_dom_element_t *el = input_receiver(ctx, this_val, magic);

    if (!el) return JS_EXCEPTION;
    DCHECK(JS_IsBool(val), "a checkedness member's setter was reached without its declared boolean conversion");
    if (magic == M_CHECKED) checkedness_set(ctx, el, JS_VALUE_GET_BOOL(val));
    else if (input_indeterminateness(el) != JS_VALUE_GET_BOOL(val))
        slot_set_bool(ctx, el, SLOT_INDETERMINATE, JS_VALUE_GET_BOOL(val));
    return JS_UNDEFINED;
}

void input_checkedness_declare(JSContext *ctx)
{
    DCHECK(g_id_checked < 0, "input_checkedness_declare ran twice in one agent");
    g_id_checked = idl_setter_id(ctx, IDL_BOOLEAN, false, js_input_set, M_CHECKED);
    g_id_indeterminate = idl_setter_id(ctx, IDL_BOOLEAN, false, js_input_set, M_INDETERMINATE);
}

void input_checkedness_install(JSContext *ctx, JSValueConst input_proto)
{
    idl_install_accessor(ctx, input_proto, "checked", js_input_get, M_CHECKED, g_id_checked);
    idl_install_accessor(ctx, input_proto, "indeterminate", js_input_get, M_INDETERMINATE, g_id_indeterminate);
}

void input_checkedness_free(void)
{
    g_id_checked = g_id_indeterminate = -1;
}
