/* CanvasPattern — see canvas_pattern.h. */
#include <math.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/agent_state.h"
#include "core/canvas/canvas_pattern.h"
#include "core/geometry/dom_matrix.h"
#include "core/idl_args.h"

static JSClassID g_class, g_value_class;
static JSValue   g_key = JS_UNDEFINED;
static JSAtom    g_atom = JS_ATOM_NULL;
static int       g_id_set_transform = -1;

static const uint16_t CP_VALUES[] = { offsetof(CanvasPatternValue, pixels), offsetof(CanvasPatternValue, inputs) };
static const JSRecordLayout CP_LAYOUT = { sizeof(CanvasPatternValue), CP_VALUES, 2, NULL, 0, NULL };

static JSValue cp_value_object(JSContext *ctx, const CanvasPatternValue *from)
{
    JSValue o = JS_NewObjectProtoClass(ctx, JS_NULL, g_value_class);
    CanvasPatternValue *v = malloc(sizeof *v);

    CHECK(!JS_IsException(o) && v != NULL, "a canvas pattern's value could not be allocated");
    *v = *from;
    JS_SetOpaque(o, v);
    return o;
}

const CanvasPatternValue *canvas_pattern_value_of(JSValueConst value)
{
    return JS_GetOpaque(value, g_value_class);
}

bool canvas_pattern_is(JSValueConst v)
{
    return g_class != 0 && JS_GetClassID(v) == g_class;
}

JSValue canvas_pattern_value(JSContext *ctx, JSValueConst pattern)
{
    JSValue v;

    CHECK(canvas_pattern_is(pattern) && JS_GetOwnSlot(ctx, &v, pattern, g_atom) > 0,
          "a CanvasPattern holds no value; canvas_pattern_new defines it");
    return v;
}

JSValue canvas_pattern_new(JSContext *ctx, CanvasImage *image, bool repeat_x, bool repeat_y)
{
    CanvasPatternValue v = { .pixels = image->pixels, .inputs = image->inputs, .m = { 1, 0, 0, 1, 0, 0 }, .width = image->width,
                             .height = image->height, .straight = image->straight, .clean = image->clean,
                             .repeat_x = repeat_x, .repeat_y = repeat_y };
    JSValue proto = JS_GetClassProto(ctx, g_class), o = JS_NewObjectProtoClass(ctx, proto, g_class);

    JS_FreeValue(ctx, proto);
    CHECK(!JS_IsException(o), "a CanvasPattern could not be allocated");
    memcpy(v.image, image->m, sizeof v.image);
    image->pixels = image->inputs = JS_UNDEFINED;
    JS_DefinePropertyValue(ctx, o, g_atom, cp_value_object(ctx, &v), JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE);
    return o;
}

static JSValue js_cp_set_transform(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    CanvasPatternValue next;
    JSValue value;
    double m[6];
    int i;

    (void)magic;
    if (!canvas_pattern_is(this_val)) return JS_ThrowTypeError(ctx, "setTransform called on no CanvasPattern");
    if (dom_matrix_init_2d(ctx, argc > 0 ? argv[0] : JS_UNDEFINED, m) < 0) return JS_EXCEPTION;
    for (i = 0; i < 6; i++)
        if (!isfinite(m[i])) return JS_UNDEFINED;
    value = canvas_pattern_value(ctx, this_val);
    next = *canvas_pattern_value_of(value);
    JS_DupValue(ctx, next.pixels);
    JS_DupValue(ctx, next.inputs);
    memcpy(next.m, m, sizeof m);
    JS_FreeValue(ctx, value);
    JS_SetProperty(ctx, this_val, g_atom, cp_value_object(ctx, &next));
    return JS_UNDEFINED;
}

void canvas_pattern_init(JSContext *ctx)
{
    static const IdlArgType MATRIX[1] = { IDL_DICT };
    JSClassDef def = { "CanvasPattern" }, value = { "CanvasPatternValue", .record = &CP_LAYOUT };
    JSRuntime *rt = JS_GetRuntime(ctx);

    DCHECK(g_class == 0, "canvas_pattern_init ran twice in one agent");
    JS_NewClassID(rt, &g_class);
    JS_NewClassID(rt, &g_value_class);
    CHECK(JS_NewClass(rt, g_class, &def) == 0 && JS_NewClass(rt, g_value_class, &value) == 0,
          "CanvasPattern's classes could not be registered");
    g_id_set_transform = idl_method_id_dict(ctx, MATRIX, 1, DOM_MATRIX_INIT_DECL.members, DOM_MATRIX_INIT_DECL.n,
                                            js_cp_set_transform, 0);
    idl_optional_from(0);
    g_key = JS_NewPrivateSymbol(ctx, "canvasPatternValue");
    CHECK(!JS_IsException(g_key), "a CanvasPattern's slot key could not be allocated");
    g_atom = JS_ValueToAtom(ctx, g_key);
    CHECK(g_atom != JS_ATOM_NULL, "a CanvasPattern's slot key could not be interned");
    agent_state_class("canvas_ctx2d", &g_class, "CanvasPattern's class");
    agent_state_class("canvas_ctx2d", &g_value_class, "a CanvasPattern's value class");
}

void canvas_pattern_install_realm(JSContext *ctx)
{
    JSValue proto = JS_NewObject(ctx), global = JS_GetGlobalObject(ctx);

    CHECK(!JS_IsException(proto), "CanvasPattern.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "CanvasPattern");
    idl_install_method(ctx, proto, "setTransform", g_id_set_transform);
    idl_define_global_property_reference(ctx, global, "CanvasPattern", idl_interface_object(ctx, "CanvasPattern", proto));
    JS_FreeValue(ctx, global);
    JS_SetClassProto(ctx, g_class, proto);
}

void canvas_pattern_free(JSRuntime *rt)
{
    if (g_atom != JS_ATOM_NULL) JS_FreeAtomRT(rt, g_atom);
    g_atom = JS_ATOM_NULL;
    JS_FreeValueRT(rt, g_key);
    g_key = JS_UNDEFINED;
    g_class = g_value_class = 0;
    g_id_set_transform = -1;
}
