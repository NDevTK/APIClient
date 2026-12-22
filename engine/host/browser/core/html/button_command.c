/* HTML §4.10.6 "The button element"'s activation behavior from its step 4 on: the command for the commandfor-associated
   element, else the popover target attribute activation behavior (§6.12.1). A form's submit and reset buttons are
   core/html/html_form.c's, and so are asked first.

   Chrome 159.0.8154.112 acts on the popover target where the button's command is not valid for its commandfor target;
   the standard's step 5.2 returns there. */
#include <string.h>

#include "check.h"
#include "core/html/button_command.h"

#include "core/agent_state.h"
#include "core/dom/element.h"
#include "core/dom/element_reference.h"
#include "core/dom/node.h"
#include "core/dom/shadow_root.h"
#include "core/events/event_target.h"
#include "core/html/command_event.h"
#include "core/html/enumerated_attribute.h"
#include "core/html/html_dialog.h"
#include "core/html/html_form.h"
#include "core/html/popover.h"
#include "core/html/popover_target.h"
#include "core/idl_args.h"
#include "quickjs-step.h"

typedef enum {
    CMD_UNKNOWN = 0, CMD_CUSTOM, CMD_TOGGLE_POPOVER, CMD_SHOW_POPOVER, CMD_HIDE_POPOVER, CMD_CLOSE, CMD_REQUEST_CLOSE,
    CMD_SHOW_MODAL
} Command;
static const EnumeratedKeyword COMMAND_KW[] = {
    { "toggle-popover", CMD_TOGGLE_POPOVER }, { "show-popover", CMD_SHOW_POPOVER },
    { "hide-popover", CMD_HIDE_POPOVER }, { "close", CMD_CLOSE }, { "request-close", CMD_REQUEST_CLOSE },
    { "show-modal", CMD_SHOW_MODAL }, { NULL, 0 }
};

static const char *element_attr_bytes(const lxb_dom_node_t *n, const char *name, size_t *len)
{
    return (const char *)lxb_dom_element_get_attribute(lxb_dom_interface_element((lxb_dom_node_t *)n),
                                                       (const lxb_char_t *)name, strlen(name), len);
}

static Command command_state(const lxb_dom_node_t *button)
{
    size_t len = 0;
    const char *v = element_attr_bytes(button, "command", &len);

    if (v && len >= 2 && v[0] == '-' && v[1] == '-') return CMD_CUSTOM;
    return (Command)enumerated_attribute_state(lxb_dom_interface_element((lxb_dom_node_t *)button), "command",
                                               COMMAND_KW, CMD_UNKNOWN, CMD_UNKNOWN, CMD_UNKNOWN);
}

/* The command getter steps. Owned. */
static JSValue command_value(JSContext *ctx, const lxb_dom_node_t *button)
{
    const Command c = command_state(button);
    const EnumeratedKeyword *k;
    size_t len = 0;
    const char *v;

    if (c == CMD_CUSTOM) {
        v = element_attr_bytes(button, "command", &len);
        return JS_NewStringLen(ctx, v, len);
    }
    for (k = COMMAND_KW; k->keyword; k++)
        if (k->state == (int)c) return JS_NewString(ctx, k->keyword);
    return JS_NewString(ctx, "");
}

/* "Determine if a command is valid for a target". */
static bool command_valid(Command c, const lxb_dom_node_t *target)
{
    if (c == CMD_UNKNOWN) return false;
    if (c == CMD_CUSTOM) return true;
    if (target->ns != LXB_NS_HTML) return false;
    if (c == CMD_TOGGLE_POPOVER || c == CMD_SHOW_POPOVER || c == CMD_HIDE_POPOVER) return true;
    return html_dialog_is_dialog(target);
}

/* The element `button`'s command is dispatched at, or NULL. */
static lxb_dom_node_t *command_target(JSContext *ctx, const lxb_dom_node_t *button)
{
    lxb_dom_node_t *t = html_form_is_button_element(button) ? element_reference_get(ctx, button, ELEMENT_REF_COMMANDFOR)
                                                            : NULL;

    return t && command_valid(command_state(button), t) ? t : NULL;
}

bool button_command_activation_has(JSContext *ctx, JSValueConst el)
{
    lxb_dom_node_t *n = node_of(el);
    JSValue owner;
    bool form;

    if (!n || !html_form_is_button(ctx, el) || html_form_control_is_disabled(ctx, el)) return false;
    /* Steps 3.1 to 3.3: a form's submit button, reset button and button in the Auto state run no command. */
    owner = html_form_owner_of(ctx, el);
    form = !JS_IsNull(owner) && !JS_IsUndefined(owner);
    JS_FreeValue(ctx, owner);
    if (form && html_form_is_button_element(n) && !html_form_button_type_is_button(n)) return false;
    return command_target(ctx, n) != NULL || popover_target_element(ctx, n) != NULL;
}

lxb_dom_node_t *popover_target_of(JSContext *ctx, lxb_dom_node_t *node)
{
    JSValue wrap;
    lxb_dom_node_t *t;
    Command c;

    if (node->type != LXB_DOM_NODE_TYPE_ELEMENT) return NULL;
    if (!html_form_is_button_element(node) || !element_reference_get(ctx, node, ELEMENT_REF_COMMANDFOR))
        return popover_target_element(ctx, node);
    wrap = node_wrap(ctx, node);
    t = button_command_activation_has(ctx, wrap) ? command_target(ctx, node) : NULL;
    JS_FreeValue(ctx, wrap);
    c = command_state(node);
    if (!t || (c != CMD_TOGGLE_POPOVER && c != CMD_SHOW_POPOVER && c != CMD_HIDE_POPOVER)) return NULL;
    return popover_attribute_state(lxb_dom_interface_element(t)) == POPOVER_STATE_NONE ? NULL : t;
}

#define COMMAND_STAGES(X)                                                                                         \
    X(BC_BEGIN, "HTML §4.10.6 a button's activation behavior step 5.3 (create the command event), or §6.12.1's "    \
                "popover target attribute activation behavior steps 1-5")                                           \
    X(BC_FIRE,  "HTML §4.10.6 step 5.3 (fire an event named command at target)")                                    \
    X(BC_ACT,   "HTML §4.10.6 steps 5.7-5.10, or §6.12.1's steps 6-7 (show or hide the popover, or run the dialog's " \
                "command steps)")
enum { IDL_STEP_STAGE_BASE(COMMAND_STAGES) COMMAND_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const COMMAND_STEPS[] = { COMMAND_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSValue target;    /* the commandfor-associated element or the popover target element (owned) */
    JSValue ev;        /* the command event (owned) */
    Command command;   /* the command to run at `target` */
    uint8_t phase;
    PopoverHideCb cb;  /* the widest request: hide a popover's */
} CommandState;

static void command_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    CommandState *s = st;
    int k;

    v->val(ctx, &s->target);
    v->val(ctx, &s->ev);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
}

/* §6.12.1's steps 1 to 5: the command its remaining steps amount to, or CMD_UNKNOWN where they return. */
static Command popover_target_command(JSContext *ctx, const lxb_dom_node_t *button, const lxb_dom_node_t *popover,
                                      const lxb_dom_node_t *event_target)
{
    const int action = popover_target_action(button);
    JSValue wrap;
    bool showing;

    if (shadow_root_is_shadow_including_inclusive_ancestor(popover, event_target) && popover != button &&
        shadow_root_is_shadow_including_inclusive_ancestor(button, popover))
        return CMD_UNKNOWN;
    wrap = node_wrap(ctx, (lxb_dom_node_t *)popover);
    showing = popover_element_is_showing(ctx, wrap);
    JS_FreeValue(ctx, wrap);
    if (action == POPOVER_TARGET_SHOW && showing) return CMD_UNKNOWN;
    if (action == POPOVER_TARGET_HIDE && !showing) return CMD_UNKNOWN;
    return showing ? CMD_HIDE_POPOVER : CMD_SHOW_POPOVER;
}

/* Begins the call that performs `s->command` at `s->target` for `button`, or answers 0 where nothing is to be done. */
static int command_act(JSContext *ctx, CommandState *s, JSValueConst button, JSValue **out_cb, int *out_argc)
{
    lxb_dom_node_t *t = node_of(s->target);
    const bool showing = popover_element_is_showing(ctx, s->target);
    JSValueConst args[POPOVER_HIDE_ARGC];
    JSValue fn, value = JS_NULL, ignored = JS_UNDEFINED;
    size_t len = 0;
    const char *v;
    int r, argc;

    switch (s->command) {
    case CMD_TOGGLE_POPOVER: case CMD_HIDE_POPOVER: case CMD_SHOW_POPOVER:
        if (showing && s->command != CMD_SHOW_POPOVER) {
            args[0] = s->target;
            args[1] = JS_TRUE;    /* focusPreviousElement */
            args[2] = JS_TRUE;    /* fireEvents */
            args[3] = JS_FALSE;   /* throwExceptions */
            args[4] = button;     /* source */
            fn = popover_hide_algorithm(ctx);
            argc = POPOVER_HIDE_ARGC;
        } else if (!showing && s->command != CMD_HIDE_POPOVER) {
            args[0] = button;
            fn = popover_show_algorithm(ctx);
            argc = 1;
        } else {
            return 0;
        }
        break;
    case CMD_CLOSE: case CMD_REQUEST_CLOSE: case CMD_SHOW_MODAL: {
        const bool open = lxb_dom_element_attr_is_exist(lxb_dom_interface_element(t), (const lxb_char_t *)"open", 4);

        /* The dialog's command steps. */
        if (showing || open == (s->command == CMD_SHOW_MODAL)) return 0;
        v = element_attr_bytes(node_of(button), "value", &len);
        if (v) value = JS_NewStringLen(ctx, v, len);   /* source's optional value */
        CHECK(!JS_IsException(value), "a button's optional value could not be read");
        args[0] = value;
        args[1] = button;
        fn = html_dialog_command_function(ctx, s->command == CMD_CLOSE ? DIALOG_COMMAND_CLOSE
                                             : s->command == CMD_REQUEST_CLOSE ? DIALOG_COMMAND_REQUEST_CLOSE
                                             : DIALOG_COMMAND_SHOW_MODAL);
        argc = 2;
        break;
    }
    default:
        DFAIL("a button's command reached its action in a state that has none");
        return 0;
    }
    r = step_call_run(ctx, &s->phase, STEP_CB(s->cb), fn, s->target, argc, args, JS_UNDEFINED, &ignored, out_cb,
                      out_argc);
    JS_FreeValue(ctx, value);
    JS_FreeValue(ctx, fn);
    if (r <= 0) JS_FreeValue(ctx, ignored);
    return r;
}

/* `runCommand(eventTarget)` on the button. */
static int js_button_command(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv, JSValue cb_result,
                             JSValue *presult, JSValue **out_cb, int *out_argc)
{
    CommandState *s = st;
    lxb_dom_node_t *button = node_of(hdr->this_val), *target;
    JSValue value, ignored = JS_UNDEFINED;
    bool not_canceled = true;
    const char *c;
    int r, k;

    *presult = JS_UNDEFINED;
    STEP_DISPATCH(COMMAND_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(BC_BEGIN);
    JS_FreeValue(ctx, cb_result);
    s->target = s->ev = JS_UNDEFINED;
    STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
    s->phase = 0;
    DCHECK(argc == 1 && button != NULL, "a button's command was called without the click's target");
    target = command_target(ctx, button);
    if (target) {
        s->command = command_state(button);
        s->target = node_wrap(ctx, target);
        value = command_value(ctx, button);
        c = JS_ToCString(ctx, value);
        CHECK(c != NULL, "a button's command could not be read");
        s->ev = command_event_new(ctx, c, hdr->this_val);
        JS_FreeCString(ctx, c);
        JS_FreeValue(ctx, value);
        STEP_GOTO(hdr->stage, BC_FIRE, &s->phase, NULL);
        return JS_STEP_YIELD;
    }
    target = popover_target_element(ctx, button);
    if (!target) return JS_STEP_DONE;   /* a listener of the click took it away */
    s->command = popover_target_command(ctx, button, target, node_of(argv[0]));
    if (s->command == CMD_UNKNOWN) return JS_STEP_DONE;
    s->target = node_wrap(ctx, target);
    STEP_GOTO(hdr->stage, BC_ACT, &s->phase, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(BC_FIRE);
    r = event_target_fire_run(ctx, &s->phase, STEP_CB(s->cb), s->target, s->ev, JS_UNDEFINED, cb_result, &not_canceled,
                              out_cb, out_argc);
    if (r > 0) return r;
    DCHECK(r == 0, "a command event's dispatch threw, where a listener's exception is reported");
    if (!not_canceled || !node_is_connected(node_of(s->target)) || s->command == CMD_CUSTOM) return JS_STEP_DONE;
    STEP_GOTO(hdr->stage, BC_ACT, &s->phase, NULL);
    return JS_STEP_YIELD;

    STEP_ARM(BC_ACT);
    if (s->phase == 0) {
        JS_FreeValue(ctx, cb_result);
        r = command_act(ctx, s, hdr->this_val, out_cb, out_argc);
    } else {
        r = step_call_run(ctx, &s->phase, STEP_CB(s->cb), JS_UNDEFINED, JS_UNDEFINED, 0, NULL, cb_result, &ignored,
                          out_cb, out_argc);
        JS_FreeValue(ctx, ignored);
    }
    if (r > 0) return r;
    /* "If this throws an exception, catch it, and let validity be false." */
    if (r < 0) JS_FreeValue(ctx, JS_GetException(ctx));
    return JS_STEP_DONE;
}

static const IdlStepDecl COMMAND_DECL = {
    js_button_command, sizeof(CommandState), command_visit, NULL,
    "HTML §4.10.6 a button's activation behavior from step 4 on", COMMAND_STEPS, .catches_abrupt = 1
};

static int g_id_run = -1, g_id_set_command = -1, g_id_set_for = -1;

int button_command_activation_run(JSContext *ctx, JSValueConst el, JSValueConst event_target, uint8_t *call_phase,
                                  JSValue *cb, int cb_cap, JSValue in, JSValue **out_cb, int *out_argc)
{
    JSValue fn, out = JS_UNDEFINED;
    int r;

    DCHECK(cb_cap >= BUTTON_COMMAND_CB_SLOTS, "a button command's request buffer is narrower than its call");
    if (*call_phase != 0) {
        r = step_call_run(ctx, call_phase, cb, cb_cap, JS_UNDEFINED, JS_UNDEFINED, 1, NULL, in, &out, out_cb, out_argc);
        JS_FreeValue(ctx, out);
        return r;
    }
    fn = idl_step_function(ctx, "runCommand", g_id_run);
    CHECK(!JS_IsException(fn), "a button's command call could not be allocated");
    r = step_call_run(ctx, call_phase, cb, cb_cap, fn, el, 1, &event_target, in, &out, out_cb, out_argc);
    JS_FreeValue(ctx, fn);
    if (r <= 0) JS_FreeValue(ctx, out);
    return r;
}

/* ---- the IDL attributes ---------------------------------------------------------------------------------- */

static lxb_dom_node_t *button_receiver(JSContext *ctx, JSValueConst v)
{
    lxb_dom_node_t *n = node_of(v);

    if (n && html_form_is_button_element(n)) return n;
    JS_ThrowTypeError(ctx, "Illegal invocation");
    return NULL;
}

static JSValue js_get_command(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *n = button_receiver(ctx, this_val);

    (void)magic;
    return n ? command_value(ctx, n) : JS_EXCEPTION;
}

static JSValue js_set_command(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    (void)magic;
    if (!button_receiver(ctx, this_val)) return JS_EXCEPTION;
    element_attr_set_value(ctx, this_val, "command", val);
    return JS_UNDEFINED;
}

static JSValue js_get_for(JSContext *ctx, JSValueConst this_val, int magic)
{
    lxb_dom_node_t *n = button_receiver(ctx, this_val), *t;

    (void)magic;
    if (!n) return JS_EXCEPTION;
    t = element_reference_get(ctx, n, ELEMENT_REF_COMMANDFOR);
    return t ? node_wrap(ctx, t) : JS_NULL;
}

static JSValue js_set_for(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    (void)magic;
    if (!button_receiver(ctx, this_val)) return JS_EXCEPTION;
    element_reference_set(ctx, this_val, ELEMENT_REF_COMMANDFOR, val);
    return JS_UNDEFINED;
}

void button_command_declare(JSContext *ctx)
{
    static const IdlArgType ONE_ANY[1] = { IDL_ANY };

    DCHECK(g_id_run < 0, "button_command_declare ran twice in one agent");
    command_event_init(ctx);
    popover_target_declare(ctx);
    g_id_run = idl_method_id_step(ctx, ONE_ANY, 1, NULL, 0, &COMMAND_DECL, 0);
    g_id_set_command = idl_setter_id(ctx, IDL_DOMSTRING, false, js_set_command, 0);
    g_id_set_for = idl_setter_id(ctx, IDL_INTERFACE_NULLABLE, false, js_set_for, 0);
    idl_iface_brand(node_class_id());
    idl_iface_narrow(element_is);
}

void button_command_install(JSContext *ctx, JSValueConst button_proto)
{
    idl_install_accessor(ctx, button_proto, "command", js_get_command, 0, g_id_set_command);
    idl_install_accessor(ctx, button_proto, "commandForElement", js_get_for, 0, g_id_set_for);
}

void button_command_free(JSRuntime *rt)
{
    command_event_free(rt);
    g_id_run = g_id_set_command = g_id_set_for = -1;
}
