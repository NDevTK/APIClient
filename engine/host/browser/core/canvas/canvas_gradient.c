/* CanvasGradient — see canvas_gradient.h. */
#include <math.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/agent_state.h"
#include "core/canvas/canvas_gradient.h"
#include "core/canvas/canvas_inputs.h"
#include "core/css/css_color.h"
#include "core/idl_args.h"

/* A value: the gradient, its stops as the page added them, in offset order. */
typedef struct {
    JSValue     inputs;  /* canvas_inputs.h's list; owned */
    SvgGradient g;
    uint8_t     empty;   /* the end points or circles coincide */
} GradientValue;

static JSClassID g_class, g_value_class;
static JSValue   g_key = JS_UNDEFINED;
static JSAtom    g_atom = JS_ATOM_NULL;
static int       g_id_add = -1;

static uint32_t cg_stops(const void *rec)
{
    return ((const GradientValue *)rec)->g.nstops;
}

static const JSRecordField CG_FIELDS[] = {
    { offsetof(GradientValue, g) + offsetof(SvgGradient, stops), JS_REC_POD_ARRAY, sizeof(SvgGradientStop), cg_stops },
};
static const uint16_t CG_VALUES[] = { offsetof(GradientValue, inputs) };
static const JSRecordLayout CG_LAYOUT = { sizeof(GradientValue), CG_VALUES, 1, CG_FIELDS, 1, NULL };

static JSValue cg_value_object(JSContext *ctx, GradientValue *v)
{
    JSValue o = JS_NewObjectProtoClass(ctx, JS_NULL, g_value_class);

    CHECK(!JS_IsException(o), "a canvas gradient's value could not be allocated");
    JS_SetOpaque(o, v);
    return o;
}

static const GradientValue *cg_of(JSValueConst value)
{
    const GradientValue *v = JS_GetOpaque(value, g_value_class);

    DCHECK(v != NULL, "a gradient's value was asked of an object that is none");
    return v;
}

bool canvas_gradient_value_is(JSValueConst v)
{
    return g_value_class != 0 && JS_GetClassID(v) == g_value_class;
}

bool canvas_gradient_is(JSValueConst v)
{
    return g_class != 0 && JS_GetClassID(v) == g_class;
}

JSValue canvas_gradient_value(JSContext *ctx, JSValueConst gradient)
{
    JSValue v;

    CHECK(canvas_gradient_is(gradient) && JS_GetOwnSlot(ctx, &v, gradient, g_atom) > 0,
          "a CanvasGradient holds no value; canvas_gradient_new defines it");
    return v;
}

JSValue canvas_gradient_inputs(JSContext *ctx, JSValueConst value)
{
    return JS_DupValue(ctx, cg_of(value)->inputs);
}

const SvgGradient *canvas_gradient_paint(JSValueConst value)
{
    const GradientValue *v = cg_of(value);

    return v->empty || v->g.nstops == 0 ? NULL : &v->g;
}

JSValue canvas_gradient_new(JSContext *ctx, CanvasGradientKind kind, const double args[6], JSValue inputs)
{
    GradientValue *v = calloc(1, sizeof *v);
    JSValue proto, o;

    CHECK(v != NULL, "a canvas gradient could not be allocated");
    v->inputs = inputs;
    v->g.radial = kind == CANVAS_GRADIENT_RADIAL;
    v->g.conic = kind == CANVAS_GRADIENT_CONIC;
    v->g.spread = SVG_SPREAD_PAD;
    v->g.m[0] = v->g.m[3] = 1;
    if (kind == CANVAS_GRADIENT_RADIAL) {   /* x0, y0, r0, x1, y1, r1: the start circle is SVG's focal one */
        v->g.v[0] = args[3]; v->g.v[1] = args[4]; v->g.v[2] = args[5];
        v->g.v[3] = args[0]; v->g.v[4] = args[1]; v->g.v[5] = args[2];
        v->empty = args[0] == args[3] && args[1] == args[4] && args[2] == args[5];
    } else {
        memcpy(v->g.v, args, sizeof(double) * (kind == CANVAS_GRADIENT_CONIC ? 3 : 4));
        v->empty = kind == CANVAS_GRADIENT_LINEAR && args[0] == args[2] && args[1] == args[3];
    }
    proto = JS_GetClassProto(ctx, g_class);
    o = JS_NewObjectProtoClass(ctx, proto, g_class);
    JS_FreeValue(ctx, proto);
    CHECK(!JS_IsException(o), "a CanvasGradient could not be allocated");
    JS_DefinePropertyValue(ctx, o, g_atom, cg_value_object(ctx, v), JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE);
    return o;
}

/* addColorStop(offset, color): "placed ... in the order they were added" among stops of one offset. */
static JSValue js_cg_add_color_stop(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    const GradientValue *from;
    GradientValue *to;
    JSValue value;
    CssColor color;
    const char *text;
    double offset;
    size_t len;
    uint32_t n, at;
    bool parsed;

    (void)argc; (void)magic;
    if (!canvas_gradient_is(this_val)) return JS_ThrowTypeError(ctx, "addColorStop called on no CanvasGradient");
    if (!idl_number_of(ctx, IDL_DOUBLE, argv[0], &offset)) offset = 0;
    if (!(offset >= 0 && offset <= 1))
        return JS_ThrowDOMException(ctx, "IndexSizeError", "a color stop's offset is not in the range 0 to 1");
    text = canvas_example_text(ctx, argv[1], &len);
    if (text == NULL) return JS_HasException(ctx) ? JS_EXCEPTION : JS_UNDEFINED;
    parsed = css_color_parse(text, len, &color);
    JS_FreeCString(ctx, text);
    if (!parsed) return JS_ThrowDOMException(ctx, "SyntaxError", "a color stop's color is not a CSS color");
    css_color_convert(&color, CSS_COLOR_SPACE_SRGB);

    value = canvas_gradient_value(ctx, this_val);
    from = cg_of(value);
    n = from->g.nstops;
    to = malloc(sizeof *to);
    CHECK(to != NULL, "a canvas gradient could not be allocated");
    *to = *from;
    to->inputs = canvas_inputs_add(ctx, canvas_inputs_add(ctx, JS_DupValue(ctx, from->inputs), argv[0]), argv[1]);
    /* svg_gradient_color_at takes two stops or more; one alone paints its colour everywhere, as two of it do. */
    if (n == 2 && from->g.stops[0].offset == from->g.stops[1].offset &&
        memcmp(&from->g.stops[0].color, &from->g.stops[1].color, sizeof(CssColor)) == 0)
        n = 1;
    to->g.stops = malloc(sizeof(SvgGradientStop) * (n + 1 < 2 ? 2 : n + 1));
    CHECK(to->g.stops != NULL, "a canvas gradient's stops could not be allocated");
    for (at = 0; at < n && from->g.stops[at].offset <= offset; at++) to->g.stops[at] = from->g.stops[at];
    to->g.stops[at].offset = offset;
    to->g.stops[at].color = color;
    if (at < n) memcpy(&to->g.stops[at + 1], &from->g.stops[at], sizeof(SvgGradientStop) * (n - at));
    if (n == 0) to->g.stops[1] = to->g.stops[0];
    to->g.nstops = n == 0 ? 2 : n + 1;
    JS_FreeValue(ctx, value);
    JS_SetProperty(ctx, this_val, g_atom, cg_value_object(ctx, to));
    return JS_UNDEFINED;
}

void canvas_gradient_init(JSContext *ctx)
{
    static const IdlArgType ADD[2] = { IDL_DOUBLE, IDL_DOMSTRING };
    JSClassDef def = { "CanvasGradient" }, value = { "CanvasGradientValue", .record = &CG_LAYOUT };
    JSRuntime *rt = JS_GetRuntime(ctx);

    DCHECK(g_class == 0, "canvas_gradient_init ran twice in one agent");
    JS_NewClassID(rt, &g_class);
    JS_NewClassID(rt, &g_value_class);
    CHECK(JS_NewClass(rt, g_class, &def) == 0 && JS_NewClass(rt, g_value_class, &value) == 0,
          "CanvasGradient's classes could not be registered");
    g_id_add = idl_method_id(ctx, ADD, 2, js_cg_add_color_stop, 0);
    g_key = JS_NewPrivateSymbol(ctx, "canvasGradientValue");
    CHECK(!JS_IsException(g_key), "a CanvasGradient's slot key could not be allocated");
    g_atom = JS_ValueToAtom(ctx, g_key);
    CHECK(g_atom != JS_ATOM_NULL, "a CanvasGradient's slot key could not be interned");
    agent_state_class("canvas_ctx2d", &g_class, "CanvasGradient's class");
    agent_state_class("canvas_ctx2d", &g_value_class, "a CanvasGradient's value class");
}

void canvas_gradient_install_realm(JSContext *ctx)
{
    JSValue proto = JS_NewObject(ctx), global = JS_GetGlobalObject(ctx);

    CHECK(!JS_IsException(proto), "CanvasGradient.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "CanvasGradient");
    idl_install_method(ctx, proto, "addColorStop", g_id_add);
    idl_define_global_property_reference(ctx, global, "CanvasGradient", idl_interface_object(ctx, "CanvasGradient", proto));
    JS_FreeValue(ctx, global);
    JS_SetClassProto(ctx, g_class, proto);
}

void canvas_gradient_free(JSRuntime *rt)
{
    if (g_atom != JS_ATOM_NULL) JS_FreeAtomRT(rt, g_atom);
    g_atom = JS_ATOM_NULL;
    JS_FreeValueRT(rt, g_key);
    g_key = JS_UNDEFINED;
    g_class = g_value_class = 0;
    g_id_add = -1;
}
