/* HTML §4.10.12 The output element. See html_output.h. The default value override is an internal slot, absent for
   null, so it is per flow; the element's value is its descendant text content. */
#include "check.h"
#include "core/html/html_output.h"

#include "core/dom/node.h"
#include "core/dom/node_replace.h"
#include "core/idl_args.h"
#include "quickjs-step.h"

#define SLOT_OVERRIDE "defaultValueOverride"

enum { OP_GET_VALUE = 0, OP_SET_VALUE, OP_GET_DEFAULT, OP_SET_DEFAULT, OP_RESET, OP_N };
static int g_id[OP_N] = { -1, -1, -1, -1, -1 };

typedef struct {
    NodeTextState text;
    NodeReplaceAllState all;
} OutputState;

#define OUTPUT_STAGES(X) \
    X(OUT_ENTER, "HTML §4.10.12 the value and defaultValue getter and setter steps, and the reset algorithm (the " \
                 "default value override)") \
    X(OUT_TEXT,  "HTML §4.10.12 → DOM §4.4 descendant text content (the element's value, or its default value), one " \
                 "node per step") \
    NODE_REPLACE_ALL_ALGO_STAGES(X, OUT_ALL, "HTML §4.10.12 → DOM §4.4 string replace all step 3") \
    X(OUT_DONE,  "HTML §4.10.12 (replace all is done; the reset algorithm sets the override to null)")
enum { IDL_STEP_STAGE_BASE(OUTPUT_STAGES) OUTPUT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const OUTPUT_STEPS[] = { OUTPUT_STAGES(JS_STEP_STAGE_LABEL) NULL };

static void output_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    OutputState *s = st;

    node_text_visit(ctx, &s->text, v);
    node_replace_all_visit(ctx, &s->all, v);
}

static const char *output_script_forbidden(int stage, const void *st)
{
    (void)st;
    return node_replace_all_script_forbidden(stage, OUT_ALL_RM_RANGES);
}

/* The rest of the operation once the element's text is known; `text` is consumed. */
static int output_with_text(JSContext *ctx, JSStepHdr *hdr, OutputState *s, JSValueConst *argv, JSValue text,
                            JSValue *presult)
{
    lxb_dom_node_t *n = node_of(hdr->this_val);
    int r = 0;

    switch (idl_step_magic(hdr)) {
    case OP_SET_VALUE:   /* "Set this's default value override to its default value", then string replace all */
        node_internal_slot_set(ctx, n, SLOT_OVERRIDE, text);
        r = node_string_replace_all_start(ctx, hdr, &s->all, argv[0], n, OUT_ALL_RM_RANGES, OUT_DONE);
        break;
    case OP_RESET:
        r = node_string_replace_all_start(ctx, hdr, &s->all, text, n, OUT_ALL_RM_RANGES, OUT_DONE);
        break;
    default:
        *presult = text;
        return JS_STEP_DONE;
    }
    JS_FreeValue(ctx, text);
    return r < 0 ? JS_STEP_ABRUPT : JS_STEP_YIELD;
}

static int js_output_step(JSContext *ctx, JSStepHdr *hdr, void *st, int argc, JSValueConst *argv, JSValue cb_result,
                          JSValue *presult, JSValue **out_cb, int *out_argc)
{
    OutputState *s = st;
    lxb_dom_node_t *n = node_of(hdr->this_val);
    int op = idl_step_magic(hdr), r;
    JSValue text;

    (void)argc; (void)out_cb; (void)out_argc;
    JS_FreeValue(ctx, cb_result);
    *presult = JS_UNDEFINED;
    STEP_DISPATCH(OUTPUT_STAGES, hdr->stage, hdr->def->algorithm, JS_STEP_ABRUPT);

    STEP_ARM(OUT_ENTER);
    {
        JSValue override = node_internal_slot(n, SLOT_OVERRIDE);

        if (!JS_IsUninitialized(override)) {
            if (op == OP_GET_DEFAULT) {
                *presult = override;
                return JS_STEP_DONE;
            }
            if (op == OP_RESET) return output_with_text(ctx, hdr, s, argv, override, presult);
            JS_FreeValue(ctx, override);
            if (op == OP_SET_DEFAULT) {
                node_internal_slot_set(ctx, n, SLOT_OVERRIDE, argv[0]);
                return JS_STEP_DONE;
            }
        }
        /* The defaultValue setter without an override, and the value setter with one. */
        if (op == OP_SET_DEFAULT || (op == OP_SET_VALUE && !JS_IsUninitialized(override))) {
            r = node_string_replace_all_start(ctx, hdr, &s->all, argv[0], n, OUT_ALL_RM_RANGES, OUT_DONE);
            return r < 0 ? JS_STEP_ABRUPT : JS_STEP_YIELD;
        }
        text = node_text_begin(&s->text, n, /*children_only*/ false);
        if (!JS_IsUninitialized(text)) return output_with_text(ctx, hdr, s, argv, text, presult);
        hdr->stage = OUT_TEXT;
        return JS_STEP_YIELD;
    }

    STEP_ARM(OUT_TEXT);
    if (node_text_run(ctx, &s->text, &text)) return JS_STEP_YIELD;
    if (JS_IsException(text)) return JS_STEP_ABRUPT;
    return output_with_text(ctx, hdr, s, argv, text, presult);

    NODE_REPLACE_ALL_ALGO_STAGES(JS_STEP_STAGE_ARM, OUT_ALL, "")
    return node_replace_all_run(ctx, hdr, &s->all, OUT_ALL_RM_RANGES);

    STEP_ARM(OUT_DONE);
    if (op == OP_RESET) node_internal_slot_clear(ctx, n, SLOT_OVERRIDE);
    return JS_STEP_DONE;
}

static const IdlStepDecl OUTPUT_DECL = {
    js_output_step, sizeof(OutputState), output_visit, NULL,
    "HTML §4.10.12 HTMLOutputElement's value and defaultValue, and the reset algorithm for output elements",
    OUTPUT_STEPS, .script_forbidden = output_script_forbidden
};

static bool output_value_is(JSValueConst v)
{
    lxb_dom_node_t *n = node_of(v);

    return n != NULL && n->type == LXB_DOM_NODE_TYPE_ELEMENT && n->ns == LXB_NS_HTML &&
           n->local_name == LXB_TAG_OUTPUT;
}

/* "The type getter steps are to return `output`." */
static JSValue js_output_type(JSContext *ctx, JSValueConst this_val, int magic)
{
    (void)magic;
    if (!output_value_is(this_val))
        return JS_ThrowTypeError(ctx, "HTMLOutputElement.type was read on something that is not an output element");
    return JS_NewString(ctx, "output");
}

void html_output_declare(JSContext *ctx)
{
    DCHECK(g_id[OP_RESET] < 0, "html_output_declare ran twice in one agent");
    g_id[OP_GET_VALUE] = idl_getter_id_step(ctx, &OUTPUT_DECL, OP_GET_VALUE);
    idl_this_iface(output_value_is, "HTMLOutputElement");
    g_id[OP_SET_VALUE] = idl_setter_id_step(ctx, IDL_DOMSTRING, false, &OUTPUT_DECL, OP_SET_VALUE);
    idl_this_iface(output_value_is, "HTMLOutputElement");
    g_id[OP_GET_DEFAULT] = idl_getter_id_step(ctx, &OUTPUT_DECL, OP_GET_DEFAULT);
    idl_this_iface(output_value_is, "HTMLOutputElement");
    g_id[OP_SET_DEFAULT] = idl_setter_id_step(ctx, IDL_DOMSTRING, false, &OUTPUT_DECL, OP_SET_DEFAULT);
    idl_this_iface(output_value_is, "HTMLOutputElement");
    g_id[OP_RESET] = idl_method_id_step(ctx, NULL, 0, NULL, 0, &OUTPUT_DECL, OP_RESET);
    idl_this_iface(output_value_is, "HTMLOutputElement");
}

void html_output_install(JSContext *ctx, JSValueConst proto)
{
    idl_install_accessor(ctx, proto, "type", js_output_type, 0, -1);
    idl_install_accessor_step(ctx, proto, "value", g_id[OP_GET_VALUE], g_id[OP_SET_VALUE]);
    idl_install_accessor_step(ctx, proto, "defaultValue", g_id[OP_GET_DEFAULT], g_id[OP_SET_DEFAULT]);
}

JSValue html_output_reset_function(JSContext *ctx)
{
    JSValue fn = idl_step_function(ctx, "resetOutput", g_id[OP_RESET]);

    CHECK(!JS_IsException(fn), "the output element's reset function could not be allocated");
    return fn;
}

void html_output_free(void)
{
    int i;

    for (i = 0; i < OP_N; i++) g_id[i] = -1;
}
