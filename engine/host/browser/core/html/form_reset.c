/* HTML §4.10.22.6 Resetting a form and §4.10.3's reset(). See form_reset.h. It fires an event and walks as many
   controls as the page made, so it is a step machine. */
#include "check.h"
#include "core/html/form_reset.h"

#include "core/dom/node.h"
#include "core/events/event.h"
#include "core/events/event_target.h"
#include "core/html/custom_elements.h"
#include "core/html/html_form.h"
#include "core/html/html_option.h"
#include "core/html/html_output.h"
#include "core/html/html_select.h"
#include "core/html/input_value.h"
#include "core/html/text_control_selection.h"
#include "core/idl_args.h"
#include "quickjs-step.h"

/* §4.10.3's locked for reset. */
#define SLOT_LOCKED "lockedForReset"

static int g_id_reset = -1;

typedef struct {
    uint8_t     fphase;     /* the `reset` fire's phase, then an output element's reset's */
    JSValue     ev;         /* owned */
    JSValue     controls;   /* the resettable elements whose form owner is the form, an Array (owned) */
    uint32_t    i, n;
    EventFireCb cb;
} FormResetState;

#define FORM_RESET_STAGES(X) \
    X(FR_ENTER, "HTML §4.10.3 reset() method steps 1-2 (return if locked for reset; lock the form)") \
    X(FR_FIRE,  "HTML §4.10.22.6 reset step 1 (fire an event named reset at form)") \
    X(FR_RESET, "HTML §4.10.22.6 reset step 2 (the reset algorithm of one resettable element whose form owner is " \
                "form), then §4.10.3 step 4 (unlock the form)")
enum { IDL_STEP_STAGE_BASE(FORM_RESET_STAGES) FORM_RESET_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const FORM_RESET_STEPS[] = { FORM_RESET_STAGES(JS_STEP_STAGE_LABEL) NULL };

static void form_reset_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    FormResetState *s = st;
    int k;

    v->val(ctx, &s->ev);
    v->val(ctx, &s->controls);
    STEP_CB_FOREACH(s->cb, k) v->val(ctx, &s->cb[k]);
}

/* §4.10.7's reset algorithm for select elements: every option's dirtiness false and its selectedness that of its
   `selected` attribute, then the element asks for a reset. */
static void select_reset(JSContext *ctx, lxb_dom_node_t *select)
{
    lxb_dom_node_t *n = NULL;

    while ((n = html_form_option_list_walk_next(select, n)) != NULL)
        if (n->type == LXB_DOM_NODE_TYPE_ELEMENT && n->ns == LXB_NS_HTML && n->local_name == LXB_TAG_OPTION)
            html_option_reset(ctx, lxb_dom_interface_element(n));
    /* A select a page set to no option shows one again, then of several selected options the last stays. */
    html_select_reset_selectedness(ctx, select);
    html_form_selectedness_setting_algorithm(ctx, select);
}

/* The reset algorithm of one resettable element. An output element's replaces its children, so it is the request that
   the caller parks on: the function to call with the element as `this` (owned), or JS_UNDEFINED when it is done. */
static JSValue control_reset(JSContext *ctx, JSValueConst wrap)
{
    lxb_dom_node_t *n = node_of(wrap);

    if (n->ns == LXB_NS_HTML && n->local_name == LXB_TAG_OUTPUT) return html_output_reset_function(ctx);
    html_form_clear_user_validity(ctx, wrap);
    if (html_form_input_state(n) != INPUT_STATE_NONE) {
        input_value_reset(ctx, wrap);
    } else if (html_form_is_textarea(n)) {
        html_form_textarea_reset(ctx, wrap);
        text_control_selection_value_changed(ctx, wrap);
    } else if (n->ns == LXB_NS_HTML && n->local_name == LXB_TAG_SELECT) {
        select_reset(ctx, n);
    } else {
        /* §4.13.6: the reset algorithm of a form-associated custom element enqueues its formResetCallback. */
        DCHECK(custom_elements_is_form_associated(ctx, wrap),
               "an element of no resettable kind of HTML §4.10.2 was on a form's list of resettable elements");
        custom_elements_enqueue_form_callback(ctx, wrap, CE_FORM_CB_RESET, 0, NULL);
    }
    return JS_UNDEFINED;
}

static int js_form_reset(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv, JSValue cb_result,
                         JSValue *presult, JSValue **out_cb, int *out_argc)
{
    FormResetState *s = st;
    lxb_dom_node_t *form = node_of(hdr->this_val);
    bool not_canceled = true;
    int r, k;

    (void)argc; (void)argv;
    *presult = JS_UNDEFINED;
    STEP_DISPATCH(FORM_RESET_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(FR_ENTER);
    {
        JSValue type;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->ev = s->controls = JS_UNDEFINED;
        STEP_CB_FOREACH(s->cb, k) s->cb[k] = JS_UNDEFINED;
        if (!JS_IsUninitialized(node_internal_slot(form, SLOT_LOCKED))) return JS_STEP_DONE;
        type = JS_NewString(ctx, "reset");
        s->ev = event_new_derived(ctx, event_proto(ctx), type, /*bubbles*/ true, /*cancelable*/ true,
                                  /*composed*/ false, /*trusted*/ true);
        JS_FreeValue(ctx, type);
        if (JS_IsException(s->ev)) {
            s->ev = JS_UNDEFINED;
            return JS_STEP_ABRUPT;
        }
        node_internal_slot_set(ctx, form, SLOT_LOCKED, JS_TRUE);
        STEP_GOTO(hdr->stage, FR_FIRE, &s->fphase, NULL);
    }

    STEP_ARM(FR_FIRE);
    r = event_target_fire_run(ctx, &s->fphase, STEP_CB(s->cb), hdr->this_val, s->ev, JS_UNDEFINED, cb_result,
                              &not_canceled, out_cb, out_argc);
    if (r) return r;
    cb_result = JS_UNDEFINED;
    if (not_canceled) {
        JSValue len;

        s->controls = html_form_resettable_controls(ctx, hdr->this_val);
        len = JS_GetPropertyStr(ctx, s->controls, "length");
        s->n = (uint32_t)JS_VALUE_GET_INT(len);
    }
    STEP_GOTO(hdr->stage, FR_RESET, &s->fphase, NULL);

    STEP_ARM(FR_RESET);
    if (s->fphase != 0 || s->i < s->n) {
        JSValue el = JS_UNDEFINED, fn = JS_UNDEFINED, ignored = JS_UNDEFINED;

        if (s->fphase == 0) {
            JS_FreeValue(ctx, cb_result);
            cb_result = JS_UNDEFINED;
            el = JS_GetPropertyUint32(ctx, s->controls, s->i++);
            fn = control_reset(ctx, el);
        }
        if (s->fphase == 0 && JS_IsUndefined(fn)) {
            JS_FreeValue(ctx, el);
            return JS_STEP_YIELD;
        }
        r = step_call_run(ctx, &s->fphase, STEP_CB(s->cb), fn, el, 0, NULL, cb_result, &ignored, out_cb, out_argc);
        JS_FreeValue(ctx, fn);
        JS_FreeValue(ctx, el);
        JS_FreeValue(ctx, ignored);
        return r > 0 ? r : JS_STEP_YIELD;
    }
    JS_FreeValue(ctx, cb_result);
    node_internal_slot_clear(ctx, form, SLOT_LOCKED);
    return JS_STEP_DONE;
}

static const IdlStepDecl FORM_RESET_DECL = {
    js_form_reset, sizeof(FormResetState), form_reset_visit, NULL,
    "HTML §4.10.3 HTMLFormElement.reset() (over §4.10.22.6 Resetting a form)", FORM_RESET_STEPS
};

void form_reset_declare(JSContext *ctx)
{
    DCHECK(g_id_reset < 0, "form_reset_declare ran twice in one agent");
    g_id_reset = idl_method_id_step(ctx, NULL, 0, NULL, 0, &FORM_RESET_DECL, 0);
    idl_this_iface(html_form_is_form_element, "HTMLFormElement");
}

void form_reset_install(JSContext *ctx, JSValueConst form_proto)
{
    idl_install_method(ctx, form_proto, "reset", g_id_reset);
}

JSValue form_reset_function(JSContext *ctx)
{
    JSValue fn = idl_step_function(ctx, "reset", g_id_reset);

    CHECK(!JS_IsException(fn), "a form's reset function could not be allocated");
    return fn;
}

void form_reset_free(void)
{
    g_id_reset = -1;
}
