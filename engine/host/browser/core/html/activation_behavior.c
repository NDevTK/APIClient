/* The activation behavior of DOM §2.9 "Dispatching events", for the HTML elements that define one this engine
   builds: following the hyperlink of an `a` or `area` (HTML §4.6.5, core/html/hyperlink.c); the submit and reset
   buttons of §4.10.5.1.18 to §4.10.5.1.20 and §4.10.6 (core/html/html_form.c); the Checkbox and Radio Button states
   of `input` (§4.10.5.1.15 and §4.10.5.1.16, core/html/input_checkedness.c); `label` (§4.10.4,
   core/html/html_label.c); `summary` (§4.11.2, core/html/html_details.c); and a button's command and popover target
   (§4.10.6 and §6.12.1, core/html/button_command.c).

   An element is one kind. The kind is fixed at the behavior's first entry and kept in `phase`, because the behavior
   parks on the page's listeners, which may change the element. */
#include "check.h"
#include "core/html/activation_behavior.h"

#include "core/dom/node.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/html/button_command.h"
#include "core/html/html_details.h"
#include "core/html/html_form.h"
#include "core/html/html_label.h"
#include "core/html/hyperlink.h"
#include "core/html/input_checkedness.h"

/* `phase` while a behavior of this file's runs; hyperlink.c's own phases are below 0x80. A label's own phase is the
   low bits of ACT_LABEL's. */
enum { ACT_FORM_CONTROL = 0x80, ACT_INPUT_EVENT, ACT_CHANGE_EVENT, ACT_COMMAND, ACT_LABEL = 0x90, ACT_LABEL_MASK = 0xf0 };

static bool is_checkable(JSValueConst el)
{
    HtmlInputState st = html_form_input_state(node_of(el));

    return st == INPUT_STATE_CHECKBOX || st == INPUT_STATE_RADIO;
}

static bool activation_has(JSContext *ctx, JSValueConst el)
{
    return hyperlink_has_activation(ctx, el) || html_form_activation_has(ctx, el) || is_checkable(el) ||
           button_command_activation_has(ctx, el) ||
           html_label_activation_has(ctx, el) || html_summary_is_for_parent_details(node_of(el));
}

/* The input activation behavior of the Checkbox and Radio Button states: "fire an event named input at the element
   with the bubbles and composed attributes initialized to true", then "change" with bubbles. */
static int fire_input_or_change(JSContext *ctx, JSValueConst el, bool input, uint8_t *call_phase, JSValue *cb,
                                int cb_cap, JSValue in, JSValue **out_cb, int *out_argc)
{
    JSValue ev = JS_UNDEFINED;
    int r;

    if (*call_phase == 0) {
        JSValue type = JS_NewString(ctx, input ? "input" : "change");

        ev = event_new_derived(ctx, event_proto(ctx), type, /*bubbles*/ true, /*cancelable*/ false,
                               /*composed*/ input, /*trusted*/ true);
        JS_FreeValue(ctx, type);
        CHECK(!JS_IsException(ev), "a checkbox's or radio button's event could not be allocated");
    }
    r = event_target_fire_run(ctx, call_phase, cb, cb_cap, el, ev, JS_UNDEFINED, in, NULL, out_cb, out_argc);
    JS_FreeValue(ctx, ev);
    return r;
}

static int activation_run(JSContext *ctx, JSStepHdr *h, JSValueConst el, JSValueConst ev, JSValueConst pre_state,
                          uint8_t *phase, uint8_t *ua_phase, uint8_t *call_phase, JSValue *cb, int cb_cap, JSValue in,
                          uint32_t *req, JSValue **out_cb, int *out_argc)
{
    int r;

    if (*phase == 0 && *call_phase == 0) {
        if (is_checkable(el) || !JS_IsUndefined(pre_state)) {
            if (!input_checkedness_activation_fires(ctx, el, pre_state)) {
                JS_FreeValue(ctx, in);
                return JS_STEP_DONE;
            }
            *phase = ACT_INPUT_EVENT;
        } else if (html_form_activation_has(ctx, el)) {
            *phase = ACT_FORM_CONTROL;
        } else if (button_command_activation_has(ctx, el)) {
            *phase = ACT_COMMAND;
        } else if (html_label_activation_has(ctx, el)) {
            *phase = ACT_LABEL;
        } else if (html_summary_is_for_parent_details(node_of(el))) {
            JSValue target = event_target(ctx, ev);

            html_summary_activate(node_of(el), node_of(target));
            JS_FreeValue(ctx, target);
            JS_FreeValue(ctx, in);
            return JS_STEP_DONE;
        }
    }
    if (*phase == ACT_INPUT_EVENT) {
        r = fire_input_or_change(ctx, el, true, call_phase, cb, cb_cap, in, out_cb, out_argc);
        if (r) return r;
        in = JS_UNDEFINED;
        *phase = ACT_CHANGE_EVENT;
    }
    if (*phase == ACT_CHANGE_EVENT) {
        r = fire_input_or_change(ctx, el, false, call_phase, cb, cb_cap, in, out_cb, out_argc);
    } else if ((*phase & ACT_LABEL_MASK) == ACT_LABEL) {
        uint8_t p = *phase & (uint8_t)~ACT_LABEL_MASK;

        r = html_label_activation_run(ctx, el, ev, &p, call_phase, cb, cb_cap, in, out_cb, out_argc);
        *phase = ACT_LABEL | p;
    } else if (*phase == ACT_COMMAND) {
        JSValue target = event_target(ctx, ev);

        r = button_command_activation_run(ctx, el, target, call_phase, cb, cb_cap, in, out_cb, out_argc);
        JS_FreeValue(ctx, target);
    } else if (*phase == ACT_FORM_CONTROL) {
        r = html_form_activation_run(ctx, el, call_phase, cb, cb_cap, in, out_cb, out_argc);
    } else {
        return hyperlink_run_activation(ctx, h, el, ev, phase, ua_phase, call_phase, cb, cb_cap, in, req, out_cb,
                                        out_argc);
    }
    if (r > 0) return r;
    *phase = 0;
    return r < 0 ? JS_STEP_ABRUPT : JS_STEP_DONE;
}

static const EventActivation ACTIVATION_BEHAVIOR = {
    activation_has, input_checkedness_pre_activate, input_checkedness_cancel, activation_run
};

void activation_behavior_declare(void)
{
    event_target_set_activation(&ACTIVATION_BEHAVIOR);
}

void activation_behavior_free(void)
{
    event_target_set_activation(NULL);
}
