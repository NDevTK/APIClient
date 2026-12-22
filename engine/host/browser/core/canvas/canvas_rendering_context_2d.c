/* HTML §4.12.5.1 "The 2D rendering context": the CanvasRenderingContext2D interface, its creation from
   `getContext("2d")`, the canvas state, and the members that paint on the bitmap and read it.

   A painting member records an operation on the canvas's bitmap (core/canvas/canvas_op.h) and getImageData paints what is
   recorded (core/html/html_canvas_element.h's canvas_bitmap_paint_step). */
#include <math.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/agent_state.h"
#include "core/canvas/canvas_flush.h"
#include "core/canvas/canvas_gradient.h"
#include "core/canvas/canvas_image_source.h"
#include "core/canvas/canvas_inputs.h"
#include "core/canvas/canvas_op.h"
#include "core/canvas/canvas_path.h"
#include "core/canvas/canvas_path_members.h"
#include "core/canvas/canvas_pattern.h"
#include "core/canvas/canvas_radii.h"
#include "core/canvas/canvas_rendering_context_2d.h"
#include "core/canvas/canvas_state.h"
#include "core/canvas/canvas_computed_style.h"
#include "core/canvas/canvas_text.h"
#include "core/canvas/image_data.h"
#include "core/canvas/path_2d.h"
#include "core/canvas/text_metrics.h"
#include "core/css/css_color.h"
#include "core/css/css_font_shorthand.h"
#include "core/dom/document.h"
#include "core/dom/node.h"
#include "core/geometry/dom_matrix.h"
#include "core/graphics/affine.h"
#include "core/graphics/composite_operator.h"
#include "core/graphics/rasterizer.h"
#include "core/html/html_canvas_element.h"
#include "core/idl_args.h"
#include "core/idl_slots.h"
#include "core/realm.h"
#include "core/timing/thread_work.h"
#include "solver/concolic.h"
#include "solver/flow.h"
#include <lexbor/core/base.h>   /* lexbor_malloc: the allocator the engine gives its refusal edge */

/* The interface's members, whose magic each body dispatches on. The attributes come first. */
#define CTX2D_ATTRIBUTES(X)                                            \
    X(CANVAS, "canvas")                                                \
    X(GLOBAL_ALPHA, "globalAlpha")                                     \
    X(COMPOSITE, "globalCompositeOperation")                           \
    X(SMOOTHING, "imageSmoothingEnabled")                              \
    X(SMOOTHING_QUALITY, "imageSmoothingQuality")                      \
    X(STROKE_STYLE, "strokeStyle")                                     \
    X(FILL_STYLE, "fillStyle")                                         \
    X(SHADOW_OFFSET_X, "shadowOffsetX")                                \
    X(SHADOW_OFFSET_Y, "shadowOffsetY")                                \
    X(SHADOW_BLUR, "shadowBlur")                                       \
    X(SHADOW_COLOR, "shadowColor")                                     \
    X(LINE_WIDTH, "lineWidth")                                         \
    X(LINE_CAP, "lineCap")                                             \
    X(LINE_JOIN, "lineJoin")                                           \
    X(MITER_LIMIT, "miterLimit")                                       \
    X(DASH_OFFSET, "lineDashOffset")                                   \
    X(LANG, "lang")                                                    \
    X(FONT, "font")                                                    \
    X(TEXT_ALIGN, "textAlign")                                         \
    X(TEXT_BASELINE, "textBaseline")                                   \
    X(DIRECTION, "direction")                                          \
    X(LETTER_SPACING, "letterSpacing")                                 \
    X(FONT_KERNING, "fontKerning")                                     \
    X(FONT_STRETCH, "fontStretch")                                     \
    X(FONT_VARIANT_CAPS, "fontVariantCaps")                            \
    X(TEXT_RENDERING, "textRendering")                                 \
    X(WORD_SPACING, "wordSpacing")                                     \
    X(FILTER, "filter")
#define CTX2D_METHODS(X)                                               \
    X(GET_CONTEXT_ATTRIBUTES, "getContextAttributes")                  \
    X(SAVE, "save") X(RESTORE, "restore") X(RESET, "reset")            \
    X(IS_CONTEXT_LOST, "isContextLost")                                \
    X(SCALE, "scale") X(ROTATE, "rotate") X(TRANSLATE, "translate")    \
    X(TRANSFORM, "transform") X(GET_TRANSFORM, "getTransform")         \
    X(SET_TRANSFORM, "setTransform") X(RESET_TRANSFORM, "resetTransform") \
    X(LINEAR_GRADIENT, "createLinearGradient")                         \
    X(RADIAL_GRADIENT, "createRadialGradient")                         \
    X(CONIC_GRADIENT, "createConicGradient")                           \
    X(CLEAR_RECT, "clearRect") X(FILL_RECT, "fillRect") X(STROKE_RECT, "strokeRect") \
    X(BEGIN_PATH, "beginPath") X(FILL, "fill") X(STROKE, "stroke") X(CLIP, "clip") \
    X(IS_POINT_IN_PATH, "isPointInPath") X(IS_POINT_IN_STROKE, "isPointInStroke") \
    X(CREATE_PATTERN, "createPattern") X(DRAW_IMAGE, "drawImage")      \
    X(FILL_TEXT, "fillText") X(STROKE_TEXT, "strokeText") X(MEASURE_TEXT, "measureText") \
    X(SET_LINE_DASH, "setLineDash") X(GET_LINE_DASH, "getLineDash")    \
    X(CREATE_IMAGE_DATA, "createImageData") X(GET_IMAGE_DATA, "getImageData") X(PUT_IMAGE_DATA, "putImageData")
#define CTX2D_M(id, name) M_##id,
enum { CTX2D_ATTRIBUTES(CTX2D_M) CTX2D_METHODS(CTX2D_M) M_COUNT };
#undef CTX2D_M
#define CTX2D_NAME(id, name) name,
static const char *const NAMES[M_COUNT] = { CTX2D_ATTRIBUTES(CTX2D_NAME) CTX2D_METHODS(CTX2D_NAME) };
#undef CTX2D_NAME

/* Declared once per agent: the class, the setter of each attribute and the declaration of each method. */
static JSClassID g_class;
static int g_id[M_COUNT];
static int g_id_path[CANVAS_PATH_M_COUNT];   /* the CanvasPath members, by core/canvas/canvas_path_members.h's magic */
static int g_id_round_rect = -1;
static JSValue g_state_key = JS_UNDEFINED;
static JSAtom  g_atom_state = JS_ATOM_NULL;

/* `enum CanvasColorType`, in the IDL's order, by which a fork over an unknown value numbers its outcomes (Web
   IDL §3.2.18 "Enumeration types"). */
const char *const CANVAS_COLOR_TYPES[] = { "unorm8", "float16", NULL };

/* §4.12.5.1's `dictionary CanvasRenderingContext2DSettings`, whose `alpha` is true by default. The rows are in
   lexicographical order and not the IDL's: Web IDL §3.2.17 "Dictionary types" reads members in that order, and
   a page can see it through getters. */
const IdlDictMember CTX2D_SETTINGS[CTX2D_SETTINGS_N] = {
    { "alpha",              IDL_BOOLEAN, false, NULL, 0, NULL, IDL_DEFAULT_TRUE },
    { "colorSpace",         IDL_ENUM,    false, IMAGE_DATA_COLOR_SPACES, 0, NULL, IDL_DEFAULT_STRING, "srgb" },
    { "colorType",          IDL_ENUM,    false, CANVAS_COLOR_TYPES,      0, NULL, IDL_DEFAULT_STRING, "unorm8" },
    { "desynchronized",     IDL_BOOLEAN, false, NULL, 0, NULL, IDL_DEFAULT_FALSE },
    { "willReadFrequently", IDL_BOOLEAN, false, NULL, 0, NULL, IDL_DEFAULT_FALSE },
};

/* A context's record in a private slot, whose properties a flow's writes are captured from like any other: its canvas, its
   settings, the current default path, the drawing state and the stack of them. Owned. */
static JSValue ctx2d_state(JSContext *ctx, JSValueConst self)
{
    JSValue st;

    DCHECK(g_atom_state != JS_ATOM_NULL, "a 2D context's state was reached before §4.12.5.1 was declared");
    if (JS_GetOwnSlot(ctx, &st, self, g_atom_state) > 0) return st;
    /* Only the creation algorithm makes an object of this class, and it defines the slot. A CHECK, because
       every member would go on to read fields off undefined. */
    CHECK_FAIL("a CanvasRenderingContext2D carries no state record — the creation algorithm is its only mint");
    return JS_EXCEPTION;
}

/* The receiver's state, owned, or JS_EXCEPTION with a TypeError pending: the page chooses the receiver. */
static JSValue ctx2d_state_of(JSContext *ctx, JSValueConst this_val, const char *member)
{
    if (JS_GetClassID(this_val) != g_class)
        return JS_ThrowTypeError(ctx, "%s called on something that is not a CanvasRenderingContext2D", member);
    return ctx2d_state(ctx, this_val);
}

static int32_t ctx2d_int(JSContext *ctx, JSValueConst st, const char *name)
{
    JSValue v = JS_GetPropertyStr(ctx, st, name);
    int32_t out = 0;

    DCHECK(JS_IsNumber(v), "a 2D context state field this component alone writes is not a Number");
    JS_ToInt32(ctx, &out, v);
    JS_FreeValue(ctx, v);
    return out;
}

/* A path's count kept in the state, or -1 for none. */
static double ctx2d_count(JSContext *ctx, JSValueConst st, const char *name)
{
    JSValue v = JS_GetPropertyStr(ctx, st, name);
    double out = -1;

    if (JS_IsNumber(v)) JS_ToFloat64(ctx, &out, v);
    JS_FreeValue(ctx, v);
    return out;
}

static bool ctx2d_bool(JSContext *ctx, JSValueConst st, const char *name)
{
    JSValue v = JS_GetPropertyStr(ctx, st, name);
    bool out;

    DCHECK(JS_IsBool(v), "a 2D context state field this component alone writes is not a Boolean");
    out = JS_ToBool(ctx, v);
    JS_FreeValue(ctx, v);
    return out;
}

/* The colour with HTML-compatible serialization requested (CSS Color 4 §16.2.1): `#rrggbb` for an opaque sRGB
   colour, the CSS serialization of sRGB values for any other sRGB one, and the color() form otherwise. A
   missing component cannot be written in hex without becoming 0 (§16.2 "Serializing sRGB values"), so it takes
   the second form. */
static JSValue ctx2d_color_serialize(JSContext *ctx, const CssColor *c)
{
    char buf[CSS_COLOR_FUNCTION_MAX];
    char hex[8];
    size_t len;

    if (c->space == CSS_COLOR_SPACE_SRGB && c->missing == 0u && c->a == 1.0) {
        css_color_serialize_html(c, hex);
        return JS_NewString(ctx, hex);
    }
    len = c->space == CSS_COLOR_SPACE_SRGB ? css_color_serialize_srgb(c, buf)
                                           : css_color_serialize_function(c, buf);
    return JS_NewStringLen(ctx, buf, len);
}

/* §4.12.5.1.3 "The canvas state": the current drawing state, an immutable record (core/canvas/canvas_state.h). Owned. */
static JSValue ctx2d_drawing(JSContext *ctx, JSValueConst st)
{
    JSValue d = JS_GetPropertyStr(ctx, st, "drawing");

    CHECK(JS_IsObject(d), "§4.12.5.1.3: a CanvasRenderingContext2D carries no drawing state");
    return d;
}

/* The next drawing state, a copy of the current one at `*out` for the caller to change before ctx2d_drawing_set stores
   it. Owned. */
static JSValue ctx2d_drawing_edit(JSContext *ctx, JSValueConst st, CanvasState **out)
{
    JSValue d = ctx2d_drawing(ctx, st), next = canvas_state_edit(ctx, d, out);

    JS_FreeValue(ctx, d);
    return next;
}

static void ctx2d_drawing_set(JSContext *ctx, JSValueConst st, JSValue drawing)
{
    JS_SetPropertyStr(ctx, st, "drawing", drawing);
}

/* Stores `next` (taken), whose record is `s`, once the attribute `magic` was assigned `val`, which it took or ignored. An
   ignored known value leaves the state as it was. An unknown one is taken in some worlds, so the attribute is made from it
   and from what it was made from before. */
static void ctx2d_assigned(JSContext *ctx, JSValueConst st, JSValue next, CanvasState *s, int magic, JSValueConst val,
                           bool taken)
{
    if (!taken && !concolic_is(val)) {
        JS_FreeValue(ctx, next);
        return;
    }
    canvas_state_give(ctx, s, (uint32_t)magic,
                      canvas_inputs_add(ctx, taken ? JS_UNDEFINED : canvas_state_given(ctx, s, (uint32_t)magic), val));
    ctx2d_drawing_set(ctx, st, next);
}

/* The number a converted numeric argument denotes; NaN, which every member ignores, for an unknown with no example. */
static double ctx2d_number(JSContext *ctx, JSValueConst v)
{
    double d;

    if (JS_IsString(v)) return JS_ToFloat64(ctx, &d, v) < 0 ? NAN : d;   /* a position two overloads share */
    return idl_number_of(ctx, IDL_UNRESTRICTED_DOUBLE, v, &d) ? d : NAN;
}

/* The integer a converted `long` argument denotes, 0 for an unknown with no example. */
static int64_t ctx2d_long(JSContext *ctx, JSValueConst v)
{
    double d = ctx2d_number(ctx, v);

    return isfinite(d) ? (int64_t)d : 0;
}

static uint32_t ctx2d_stack_len(JSContext *ctx, JSValueConst stack)
{
    JSValue lv = JS_GetPropertyStr(ctx, stack, "length");
    uint32_t n = 0;

    if (JS_ToUint32(ctx, &n, lv) < 0) n = 0;
    JS_FreeValue(ctx, lv);
    return n;
}

/* The stack of drawing states. It is on the context and not in a drawing state. Owned. */
static JSValue ctx2d_stack(JSContext *ctx, JSValueConst st)
{
    JSValue stack = JS_GetPropertyStr(ctx, st, "stack");

    CHECK(JS_IsArray(stack), "§4.12.5.1.3: a CanvasRenderingContext2D carries no drawing state stack");
    return stack;
}

/* §4.12.5.1.13 "Drawing paths to the canvas": the current default path, which is not part of the drawing state.
   Owned. */
static JSValue ctx2d_path(JSContext *ctx, JSValueConst st)
{
    JSValue path = JS_GetPropertyStr(ctx, st, "path");

    CHECK(JS_IsArray(path), "§4.12.5.1.13: a CanvasRenderingContext2D carries no current default path");
    return path;
}

/* Empties the current default path: the steps of `beginPath` and step 2 of the reset. A new array and not a
   truncated one, because canvas_path_new writes the header the ops follow. */
static void ctx2d_empty_default_path(JSContext *ctx, JSValueConst st)
{
    JSValue path = JS_GetPropertyStr(ctx, st, "path");

    DCHECK(!JS_IsUndefined(path), "a 2D context carries no current default path");
    JS_FreeValue(ctx, path);
    path = canvas_path_new(ctx);
    CHECK(!JS_IsException(path), "§4.12.5.1.3: OOM emptying a 2D context's current default path");
    JS_SetPropertyStr(ctx, st, "path", path);
}

/* §4.12.5.1.3 reset the rendering context to its default state. */
static void ctx2d_reset_to_default(JSContext *ctx, JSValueConst st)
{
    JSValue canvas = JS_GetPropertyStr(ctx, st, "canvas"), stack = ctx2d_stack(ctx, st);

    /* Step 1. A context whose alpha is false clears to opaque black (§4.12.5.1.2 "The canvas settings"). */
    canvas_bitmap_clear(ctx, canvas, !ctx2d_bool(ctx, st, "alpha"));
    ctx2d_empty_default_path(ctx, st);                                                                   /* step 2 */
    CHECK(JS_SetPropertyStr(ctx, stack, "length", JS_NewUint32(ctx, 0)) >= 0,                            /* step 3 */
          "§4.12.5.1.3: a 2D context's drawing state stack could not be cleared");
    ctx2d_drawing_set(ctx, st, canvas_state_new(ctx));                                                   /* step 4 */
    JS_FreeValue(ctx, stack);
    JS_FreeValue(ctx, canvas);
}

/* The index of an enumeration member of the settings. `getContext` converted the dictionary as its argument
   (step 1 of the creation algorithm), where the page's getters can park. */
static int ctx2d_enum_index(JSContext *ctx, JSValueConst settings, const char *name,
                            const char *const *values, int dflt)
{
    JSValue v = idl_dict_get(ctx, settings, name);
    const char *s;
    int i;

    if (JS_IsUndefined(v)) { JS_FreeValue(ctx, v); return dflt; }
    s = JS_ToCString(ctx, v);
    JS_FreeValue(ctx, v);
    if (s == NULL) return dflt;
    for (i = 0; values[i] != NULL; i++)
        if (strcmp(values[i], s) == 0) { JS_FreeCString(ctx, s); return i; }
    /* The conversion refused every value outside the enumeration. */
    DFAIL("a declared enumeration member crossed carrying a value its own list does not contain");
    JS_FreeCString(ctx, s);
    return dflt;
}

static bool ctx2d_dict_bool(JSContext *ctx, JSValueConst settings, const char *name, bool dflt)
{
    JSValue v = idl_dict_get(ctx, settings, name);
    bool out;

    if (JS_IsUndefined(v)) { JS_FreeValue(ctx, v); return dflt; }
    DCHECK(JS_IsBool(v), "a declared boolean dictionary member crossed as something else");
    out = JS_ToBool(ctx, v);
    JS_FreeValue(ctx, v);
    return out;
}

/* §4.12.5 "The canvas element", the 2D context creation algorithm, whose step 1 was the conversion of `getContext`'s
   argument to `settings`. */
JSValue canvas_rendering_context_2d_create(JSContext *ctx, JSValueConst target, JSValueConst settings)
{
    JSValue proto, self, st, path, stack;

    DCHECK(g_class != 0, "a 2D context was minted before §4.12.5.1 was declared");
    DCHECK(canvas_element_is(target), "the 2D context creation algorithm was given a target that is not a "
                                      "canvas element");

    /* Step 2, with the calling realm's prototype. */
    proto = JS_GetClassProto(ctx, g_class);
    self = JS_NewObjectProtoClass(ctx, proto, g_class);
    JS_FreeValue(ctx, proto);
    if (JS_IsException(self)) return self;

    st = idl_slots_new(ctx);
    path = canvas_path_new(ctx);
    stack = JS_NewArray(ctx);
    CHECK(!JS_IsException(st) && !JS_IsException(path) && !JS_IsException(stack), "§4.12.5: OOM building a 2D context");
    JS_SetPropertyStr(ctx, st, "canvas", JS_DupValue(ctx, target));                                      /* step 3 */

    /* Step 6's five settings (§4.12.5.1.2 "The canvas settings"), before step 5, whose reset reads `alpha` to
       choose the colour it clears to. */
    JS_SetPropertyStr(ctx, st, "alpha",
                      JS_NewBool(ctx, ctx2d_dict_bool(ctx, settings, "alpha", true)));
    JS_SetPropertyStr(ctx, st, "desynchronized",
                      JS_NewBool(ctx, ctx2d_dict_bool(ctx, settings, "desynchronized", false)));
    JS_SetPropertyStr(ctx, st, "colorSpace",
                      JS_NewInt32(ctx, ctx2d_enum_index(ctx, settings, "colorSpace",
                                                        IMAGE_DATA_COLOR_SPACES, 0)));
    JS_SetPropertyStr(ctx, st, "colorType",
                      JS_NewInt32(ctx, ctx2d_enum_index(ctx, settings, "colorType", CANVAS_COLOR_TYPES, 0)));
    JS_SetPropertyStr(ctx, st, "willReadFrequently",
                      JS_NewBool(ctx, ctx2d_dict_bool(ctx, settings, "willReadFrequently", false)));

    JS_SetPropertyStr(ctx, st, "path", path);
    JS_SetPropertyStr(ctx, st, "drawing", canvas_state_new(ctx));
    JS_SetPropertyStr(ctx, st, "stack", stack);
    JS_DefinePropertyValue(ctx, self, g_atom_state, st, JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE);

    /* Step 4: the context reaches the bitmap through its canvas, so the two share it. Step 5, set bitmap dimensions, whose
       own step 1 is the reset. */
    ctx2d_reset_to_default(ctx, st);
    if (canvas_bitmap_set_dimensions_from_attributes(ctx, target) < 0) {
        JS_FreeValue(ctx, self);
        return JS_EXCEPTION;
    }
    return self;                                                                                         /* step 7 */
}

void canvas_rendering_context_2d_dimensions_changed(JSContext *ctx, JSValueConst context)
{
    JSValue st = ctx2d_state(ctx, context), canvas = JS_GetPropertyStr(ctx, st, "canvas");

    ctx2d_reset_to_default(ctx, st);
    canvas_bitmap_set_dimensions_from_attributes(ctx, canvas);
    JS_FreeValue(ctx, canvas);
    JS_FreeValue(ctx, st);
}

/* ---- the attributes ----------------------------------------------------------------------------------------- */

static const char *const CTX2D_CAPS[] = { "butt", "round", "square", NULL };
static const char *const CTX2D_JOINS[] = { "miter", "round", "bevel", NULL };
static const char *const CTX2D_QUALITIES[] = { "low", "medium", "high", NULL };
static const char *const CTX2D_FILL_RULES[] = { "nonzero", "evenodd", NULL };
static const char *const CTX2D_ALIGNS[] = { "start", "end", "left", "right", "center", NULL };
static const char *const CTX2D_BASELINES[] = { "top", "hanging", "middle", "alphabetic", "ideographic", "bottom", NULL };
static const char *const CTX2D_DIRECTIONS[] = { "ltr", "rtl", "inherit", NULL };
static const char *const CTX2D_KERNINGS[] = { "auto", "normal", "none", NULL };
static const char *const CTX2D_STRETCHES[] = { "normal", "ultra-condensed", "extra-condensed", "condensed",
                                               "semi-condensed", "semi-expanded", "expanded", "extra-expanded",
                                               "ultra-expanded", NULL };
static const char *const CTX2D_VARIANT_CAPS[] = { "normal", "small-caps", "all-small-caps", "petite-caps",
                                                  "all-petite-caps", "unicase", "titling-caps", NULL };
static const char *const CTX2D_RENDERINGS[] = { "auto", "optimizeSpeed", "optimizeLegibility", "geometricPrecision", NULL };
_Static_assert(CANVAS_ALIGN_CENTER == 4 && CANVAS_BASELINE_ALPHABETIC == 3 && CANVAS_BASELINE_BOTTOM == 5 &&
                   CANVAS_DIRECTION_INHERIT == 2 && CANVAS_KERNING_NONE == 2,
               "the text enumerations' strings stand in the order of the values they name");
_Static_assert(RASTER_LINE_CAP_ROUND == 1 && RASTER_LINE_CAP_SQUARE == 2 && RASTER_LINE_JOIN_ROUND == 1 &&
                   RASTER_LINE_JOIN_BEVEL == 2 && CANVAS_SMOOTHING_HIGH == 2 && RASTER_FILL_EVENODD == 1,
               "the enumerations' strings stand in the order of the values they name");

/* The index of the `len` bytes of `text` in `values`, or -1. */
static int ctx2d_index_of(const char *const *values, const char *text, size_t len)
{
    int i;

    for (i = 0; values[i] != NULL; i++)
        if (strlen(values[i]) == len && memcmp(values[i], text, len) == 0) return i;
    return -1;
}

/* The list an attribute's keyword is from and the field its index is in, or NULL for an attribute that is no keyword. */
static const char *const *ctx2d_keywords(CanvasState *s, int magic, uint8_t **field)
{
    switch (magic) {
    case M_SMOOTHING_QUALITY: *field = &s->smoothing_quality; return CTX2D_QUALITIES;
    case M_LINE_CAP: *field = &s->cap; return CTX2D_CAPS;
    case M_LINE_JOIN: *field = &s->join; return CTX2D_JOINS;
    case M_TEXT_ALIGN: *field = &s->align; return CTX2D_ALIGNS;
    case M_TEXT_BASELINE: *field = &s->baseline; return CTX2D_BASELINES;
    case M_DIRECTION: *field = &s->direction; return CTX2D_DIRECTIONS;
    case M_FONT_KERNING: *field = &s->kerning; return CTX2D_KERNINGS;
    case M_FONT_STRETCH: *field = &s->stretch; return CTX2D_STRETCHES;
    case M_FONT_VARIANT_CAPS: *field = &s->caps; return CTX2D_VARIANT_CAPS;
    case M_TEXT_RENDERING: *field = &s->rendering; return CTX2D_RENDERINGS;
    default: return NULL;
    }
}

static JSValue js_ctx2d_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue st, d, out = JS_UNDEFINED;
    const char *const *names;
    const CanvasState *s;
    CanvasState copy;
    uint8_t *field;
    JSValue given;

    DCHECK(magic >= 0 && magic <= M_FILTER, "a 2D context's attribute getter ran for a method");
    st = ctx2d_state_of(ctx, this_val, NAMES[magic]);
    if (JS_IsException(st)) return JS_EXCEPTION;
    d = ctx2d_drawing(ctx, st);
    s = canvas_state_of(d);
    switch (magic) {
    case M_CANVAS: out = JS_GetPropertyStr(ctx, st, "canvas"); break;
    case M_GLOBAL_ALPHA: out = JS_NewFloat64(ctx, s->global_alpha); break;
    case M_COMPOSITE: out = JS_NewString(ctx, composite_operator_name((CompositeOperator)s->op)); break;
    case M_SMOOTHING: out = JS_NewBool(ctx, s->smoothing); break;
    case M_STROKE_STYLE:
    case M_FILL_STYLE: {
        const CanvasStyle *style = magic == M_FILL_STYLE ? &s->fill : &s->stroke;

        out = JS_IsUndefined(style->object) ? ctx2d_color_serialize(ctx, &style->color) : JS_DupValue(ctx, style->object);
        break;
    }
    case M_SHADOW_OFFSET_X: out = JS_NewFloat64(ctx, s->shadow_x); break;
    case M_SHADOW_OFFSET_Y: out = JS_NewFloat64(ctx, s->shadow_y); break;
    case M_SHADOW_BLUR: out = JS_NewFloat64(ctx, s->shadow_blur); break;
    case M_SHADOW_COLOR: out = ctx2d_color_serialize(ctx, &s->shadow_color); break;
    case M_LINE_WIDTH: out = JS_NewFloat64(ctx, s->line_width); break;
    case M_MITER_LIMIT: out = JS_NewFloat64(ctx, s->miter_limit); break;
    case M_DASH_OFFSET: out = JS_NewFloat64(ctx, s->dash_offset); break;
    case M_FONT:
        out = JS_DupValue(ctx, s->font);
        if (strcmp(CTX2D_VARIANT_CAPS[s->caps], "small-caps") == 0) {
            const char *font = JS_ToCString(ctx, out);
            char *caps;

            CHECK(font != NULL, "a context's font could not be read back");
            caps = canvas_font_with_small_caps(font);
            JS_FreeCString(ctx, font);
            JS_FreeValue(ctx, out);
            out = JS_NewString(ctx, caps);
            free(caps);
        }
        break;
    case M_LANG: out = JS_DupValue(ctx, s->lang); break;
    case M_LETTER_SPACING: out = JS_DupValue(ctx, s->letter_spacing); break;
    case M_WORD_SPACING: out = JS_DupValue(ctx, s->word_spacing); break;
    case M_FILTER: out = JS_DupValue(ctx, s->filter_text); break;
    default:
        copy = *s;
        names = ctx2d_keywords(&copy, magic, &field);
        CHECK(names != NULL, "a 2D context's attribute getter has no arm for its member");
        out = JS_NewString(ctx, names[*field]);
        break;
    }
    /* A gradient or a pattern is the object the page made, whose own unknowns it carries. */
    given = JS_IsObject(out) ? JS_UNDEFINED : canvas_state_given(ctx, s, (uint32_t)magic);
    out = canvas_inputs_derive(ctx, given, NAMES[magic], NULL, 0, out);
    JS_FreeValue(ctx, given);
    JS_FreeValue(ctx, d);
    JS_FreeValue(ctx, st);
    return out;
}

/* The numeric attributes. The type is unrestricted double, so a value the attribute ignores ("zero, negative, infinite,
   and NaN values must be ignored, leaving the value unchanged") arrives here and is no TypeError. */
static JSValue js_ctx2d_set_number(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    JSValue st = ctx2d_state_of(ctx, this_val, NAMES[magic]), next;
    double v = ctx2d_number(ctx, val);
    bool taken = isfinite(v) && !(magic == M_GLOBAL_ALPHA && (v < 0 || v > 1)) && !(magic == M_SHADOW_BLUR && v < 0) &&
                 !((magic == M_LINE_WIDTH || magic == M_MITER_LIMIT) && v <= 0);
    CanvasState *s;

    if (JS_IsException(st)) return JS_EXCEPTION;
    next = ctx2d_drawing_edit(ctx, st, &s);
    if (taken) switch (magic) {
    case M_GLOBAL_ALPHA: s->global_alpha = v; break;
    case M_SHADOW_OFFSET_X: s->shadow_x = v; break;
    case M_SHADOW_OFFSET_Y: s->shadow_y = v; break;
    case M_SHADOW_BLUR: s->shadow_blur = v; break;
    case M_LINE_WIDTH: s->line_width = v; break;
    case M_MITER_LIMIT: s->miter_limit = v; break;
    case M_DASH_OFFSET: s->dash_offset = v; break;
    default: DFAIL("a 2D context's numeric setter has no arm for its member"); break;
    }
    ctx2d_assigned(ctx, st, next, s, magic, val, taken);
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;
}

static JSValue js_ctx2d_set_smoothing(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    JSValue st = ctx2d_state_of(ctx, this_val, NAMES[magic]), next;
    CanvasState *s;

    if (JS_IsException(st)) return JS_EXCEPTION;
    next = ctx2d_drawing_edit(ctx, st, &s);
    s->smoothing = (uint8_t)JS_ToBool(ctx, val);
    ctx2d_drawing_set(ctx, st, next);
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;
}

/* The attributes whose value is one of a list of keywords; any other string is ignored (Web IDL §3.7.6 "Attributes" for
   the enumerations, §4.12.5.1.17 for globalCompositeOperation). */
static JSValue js_ctx2d_set_keyword(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    JSValue st = ctx2d_state_of(ctx, this_val, NAMES[magic]), next;
    const char *const *names;
    CanvasState *s;
    uint8_t *field = NULL;
    const char *text;
    size_t len;
    int k;

    if (JS_IsException(st)) return JS_EXCEPTION;
    text = canvas_example_text(ctx, val, &len);
    if (JS_HasException(ctx)) {
        JS_FreeValue(ctx, st);
        return JS_EXCEPTION;
    }
    next = ctx2d_drawing_edit(ctx, st, &s);
    if (text == NULL) {
        k = -1;
    } else if (magic == M_COMPOSITE) {
        k = (int)composite_operator_of(text, len);
        if (k == COMPOSITE_OPERATOR_COUNT) k = -1;
        field = &s->op;
    } else {
        names = ctx2d_keywords(s, magic, &field);
        CHECK(names != NULL, "a 2D context's keyword setter has no arm for its member");
        k = ctx2d_index_of(names, text, len);
    }
    if (text != NULL) JS_FreeCString(ctx, text);
    if (k >= 0) *field = (uint8_t)k;
    ctx2d_assigned(ctx, st, next, s, magic, val, k >= 0);
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;
}

/* ---- what a member reads of its canvas's computed style ------------------------------------------------------- */

#define CANVAS_STYLE_STAGES(X) \
    X(CS_STYLE, "HTML §4.12.5.1.5 Text styles — the canvas element's computed style, then the member")
enum { IDL_STEP_STAGE_BASE(CANVAS_STYLE_STAGES) CANVAS_STYLE_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const CANVAS_STYLE_STEPS[] = { CANVAS_STYLE_STAGES(JS_STEP_STAGE_LABEL) NULL };

static void ctx2d_style_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    canvas_style_ask_visit(ctx, st, v);
}

/* The element of the context's canvas, held by the context. */
static lxb_dom_element_t *ctx2d_canvas_element(JSContext *ctx, JSValueConst st)
{
    JSValue canvas = JS_GetPropertyStr(ctx, st, "canvas");
    lxb_dom_element_t *el = lxb_dom_interface_element(node_of(canvas));

    JS_FreeValue(ctx, canvas);
    return el;
}

/* The canvas's computed style as canvas_style_ask_step answers it. The direction, which every text drawn under a
   `direction` of `inherit` reads, is kept in the context's slots beside the running path's counts of the writes it can
   change at, so a chart's labels ask the cascade once. */
static int ctx2d_direction_step(JSContext *ctx, JSStepHdr *hdr, void *ask, JSValueConst st, bool *rtl)
{
    uint64_t tree = 0, inputs = 0;
    bool kept = flow_running_tree_writes(&tree) != NULL;
    CanvasComputedStyle style;
    int rc;

    flow_running_cascade_writes(&inputs);
    if (kept && ctx2d_count(ctx, st, "styleTree") == (double)tree &&
        ctx2d_count(ctx, st, "styleInputs") == (double)inputs) {
        *rtl = ctx2d_bool(ctx, st, "styleRtl");
        return 0;
    }
    rc = canvas_style_ask_step(ctx, hdr, ask, ctx2d_canvas_element(ctx, st), &style);
    if (rc) return rc;
    *rtl = style.rtl;
    if (kept) {
        /* The style change event the ask ran may have written; the counts are those the answer was read at. */
        flow_running_tree_writes(&tree);
        flow_running_cascade_writes(&inputs);
        JS_SetPropertyStr(ctx, st, "styleTree", JS_NewFloat64(ctx, (double)tree));
        JS_SetPropertyStr(ctx, st, "styleInputs", JS_NewFloat64(ctx, (double)inputs));
        JS_SetPropertyStr(ctx, st, "styleRtl", JS_NewBool(ctx, style.rtl));
    }
    return 0;
}

/* The index in `names` of a `font` value's longhand `name`, 0 (`normal`) for a system font, which has none. */
static uint8_t ctx2d_font_keyword(const char *font, const char *name, const char *const *names)
{
    char *v = css_font_shorthand_is_system_font(font) ? NULL : css_font_shorthand_component(font, name);
    int k = v != NULL ? ctx2d_index_of(names, v, strlen(v)) : 0;

    free(v);
    return (uint8_t)(k > 0 ? k : 0);
}

/* §4.12.5.1.5 "Text styles"' string attributes, `font` (canvas_font_specified), `letterSpacing`, `wordSpacing` and `lang`,
   and §4.12.5.1.20 "Filters"' `filter`. A value the attribute does not take is ignored. */
static int js_ctx2d_set_text(JSContext *ctx, JSStepHdr *hdr, void *ask, int argc, JSValueConst *argv,
                             JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    int magic = idl_step_magic(hdr), rc;
    JSValue st = ctx2d_state_of(ctx, hdr->this_val, NAMES[magic]), next, *field;
    CanvasComputedStyle style = canvas_initial_style();
    FilterEffect *effects = NULL;
    lxb_dom_element_t *canvas;
    JSContext *realm;
    CanvasState *s;
    const char *text, *used;
    char *font = NULL;
    size_t len;
    uint32_t count = 0;
    bool taken = true;

    (void)argc; (void)cb_result; (void)out_cb; (void)out_argc;
    if (JS_IsException(st)) return JS_STEP_ABRUPT;
    text = canvas_example_text(ctx, argv[0], &len);
    if (text == NULL) {
        if (!JS_HasException(ctx)) {
            next = ctx2d_drawing_edit(ctx, st, &s);
            ctx2d_assigned(ctx, st, next, s, magic, argv[0], false);
        }
        JS_FreeValue(ctx, st);
        return JS_HasException(ctx) ? JS_STEP_ABRUPT : JS_STEP_DONE;
    }
    canvas = ctx2d_canvas_element(ctx, st);
    if (magic == M_FONT && canvas_font_reads_style(text)) {
        rc = canvas_style_ask_step(ctx, hdr, ask, canvas, &style);
        if (rc) {
            JS_FreeCString(ctx, text);
            JS_FreeValue(ctx, st);
            return rc;
        }
    }
    realm = document_active_realm_of(lxb_dom_interface_node(lxb_dom_interface_node(canvas)->owner_document));
    if (magic == M_FONT) {
        font = canvas_font_specified(realm, &style, text);
        taken = font != NULL;
    } else if (magic == M_LETTER_SPACING || magic == M_WORD_SPACING) {
        taken = isfinite(canvas_text_spacing(text, 10));
    }
    next = ctx2d_drawing_edit(ctx, st, &s);
    /* The filter's lengths are against the font it is set under: Chrome 159 blurs by 10px after `filter = 'blur(1em)'` and
       then a `font` of 40px. */
    if (magic == M_FILTER) {
        used = JS_ToCString(ctx, s->font);
        CHECK(used != NULL, "a context's font could not be read back");
        taken = canvas_filter_effects(realm, text, used, &effects, &count);
        JS_FreeCString(ctx, used);
        if (taken) {
            free(s->effects);
            s->effects = effects;
            s->effects_n = count;
        }
    }
    if (taken) {
        field = magic == M_FONT ? &s->font : magic == M_LANG ? &s->lang : magic == M_FILTER ? &s->filter_text
                : magic == M_LETTER_SPACING ? &s->letter_spacing : &s->word_spacing;
        JS_FreeValue(ctx, *field);
        *field = font != NULL ? JS_NewString(ctx, font) : JS_NewStringLen(ctx, text, len);
        /* Blink's SetFont takes both from the value, and SetLang builds the font again without its stretch. */
        if (magic == M_FONT) s->caps = ctx2d_font_keyword(text, "font-variant-caps", CTX2D_VARIANT_CAPS);
        if (magic == M_FONT) s->stretch = ctx2d_font_keyword(text, "font-stretch", CTX2D_STRETCHES);
        if (magic == M_LANG) s->stretch = 0;
    }
    ctx2d_assigned(ctx, st, next, s, magic, argv[0], taken);
    free(font);
    JS_FreeCString(ctx, text);
    JS_FreeValue(ctx, st);
    *presult = JS_UNDEFINED;
    return JS_STEP_DONE;
}

static const IdlStepDecl SET_TEXT_DECL = {
    js_ctx2d_set_text, sizeof(CanvasStyleAsk), ctx2d_style_visit, NULL,
    "HTML §4.12.5.1.5 CanvasTextDrawingStyles' string attributes and §4.12.5.1.20 filter", CANVAS_STYLE_STEPS
};

/* §4.12.5.1.10's fillStyle and strokeStyle setters, whose union's object arms cross as themselves, and §4.12.5.1.19's
   shadowColor. A string that is no CSS color is ignored. An sRGB colour is held at the bitmap's eight bits a component,
   which CSS Color 4 §16.2.1 "HTML-compatible serialization of sRGB values" writes its `#rrggbb` form for.

   Named residual. Not covered: step 1.2's context element, which css_color_parse takes no argument for, so
   `currentcolor` and the system colours resolve to initial values. Next diff builds: that argument on
   core/css/css_color.h's parse. Absence shows as: assigning `currentcolor` on a canvas whose computed `color`
   is not the initial one, and reading back the initial colour. */
static JSValue js_ctx2d_set_color(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    JSValue st = ctx2d_state_of(ctx, this_val, NAMES[magic]), next;
    bool object = magic != M_SHADOW_COLOR && (canvas_gradient_is(val) || canvas_pattern_is(val)), parsed = false;
    CanvasState *s;
    CssColor c;
    const char *text;
    size_t len;

    if (JS_IsException(st)) return JS_EXCEPTION;
    if (!object) {
        text = canvas_example_text(ctx, val, &len);
        if (text != NULL) {
            parsed = css_color_parse(text, len, &c);
            JS_FreeCString(ctx, text);
        }
        if (parsed && c.space == CSS_COLOR_SPACE_SRGB) css_color_quantize_8bit(&c);
    }
    next = ctx2d_drawing_edit(ctx, st, &s);
    if (object || parsed) {
        if (magic == M_SHADOW_COLOR) {
            s->shadow_color = c;
        } else {
            CanvasStyle *style = magic == M_FILL_STYLE ? &s->fill : &s->stroke;

            JS_FreeValue(ctx, style->object);
            style->object = object ? JS_DupValue(ctx, val) : JS_UNDEFINED;
            if (!object) style->color = c;
        }
    }
    ctx2d_assigned(ctx, st, next, s, magic, val, object || parsed);
    JS_FreeValue(ctx, st);
    return JS_HasException(ctx) ? JS_EXCEPTION : JS_UNDEFINED;
}

/* ---- the canvas state, the settings and the transformation matrix ---------------------------------------------- */

/* §4.12.5.1.8 "Transformations". A member with an infinite or NaN argument does nothing. */
static void ctx2d_transform(CanvasState *s, int magic, const double a[6])
{
    double by[6] = { 1, 0, 0, 1, 0, 0 };

    switch (magic) {
    case M_SCALE: by[0] = a[0]; by[3] = a[1]; break;
    case M_ROTATE: by[0] = by[3] = cos(a[0]); by[1] = sin(a[0]); by[2] = -by[1]; break;
    case M_TRANSLATE: by[4] = a[0]; by[5] = a[1]; break;
    case M_TRANSFORM: memcpy(by, a, sizeof by); break;
    default:   /* setTransform and resetTransform replace the matrix */
        memcpy(s->m, a, sizeof s->m);
        return;
    }
    affine_multiply(s->m, s->m, by);
}

static JSValue js_ctx2d_transform(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    static const double IDENTITY[6] = { 1, 0, 0, 1, 0, 0 };
    JSValue st = ctx2d_state_of(ctx, this_val, NAMES[magic]), next;
    int n = magic == M_ROTATE ? 1 : magic == M_SCALE || magic == M_TRANSLATE ? 2 : magic == M_RESET_TRANSFORM ? 0 : 6, i;
    double a[6];
    JSValue given = JS_UNDEFINED;
    CanvasState *s;

    if (JS_IsException(st)) return JS_EXCEPTION;
    memcpy(a, IDENTITY, sizeof a);
    if (magic == M_SET_TRANSFORM && argc < 6) {   /* setTransform(optional DOMMatrix2DInit transform = {}) */
        if (dom_matrix_init_2d(ctx, argc > 0 ? argv[0] : JS_UNDEFINED, a) < 0) {
            JS_FreeValue(ctx, st);
            return JS_EXCEPTION;
        }
    } else {
        for (i = 0; i < n; i++) a[i] = ctx2d_number(ctx, argv[i]);
    }
    for (i = 0; i < 6; i++) {
        if (isfinite(a[i])) continue;
        JS_FreeValue(ctx, st);
        return JS_UNDEFINED;
    }
    next = ctx2d_drawing_edit(ctx, st, &s);
    ctx2d_transform(s, magic, a);
    if (magic != M_SET_TRANSFORM && magic != M_RESET_TRANSFORM) given = canvas_state_given(ctx, s, M_TRANSFORM);
    for (i = 0; i < n && i < argc; i++) given = canvas_inputs_add(ctx, given, argv[i]);
    canvas_state_give(ctx, s, M_TRANSFORM, given);
    ctx2d_drawing_set(ctx, st, next);
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;
}

/* §4.12.5.1.4 "Line styles"'s setLineDash(segments): a list holding an infinite, NaN or negative value is ignored, and
   an odd number of segments is repeated. */
static void ctx2d_set_line_dash(JSContext *ctx, JSValueConst st, JSValueConst segments)
{
    JSValue lv = JS_GetPropertyStr(ctx, segments, "length"), next, given = JS_UNDEFINED;
    uint32_t n = 0, i, times;
    double *v;
    CanvasState *s;

    JS_ToUint32(ctx, &n, lv);
    JS_FreeValue(ctx, lv);
    times = n % 2 ? 2 : 1;
    CHECK(n <= UINT32_MAX / 2, "a dash list has more segments than a drawing state counts");
    v = n ? malloc(sizeof *v * n * times) : NULL;
    CHECK(n == 0 || v != NULL, "a dash list could not be allocated");
    for (i = 0; i < n; i++) {
        JSValue e = JS_GetPropertyUint32(ctx, segments, i);

        v[i] = v[i + (times == 2 ? n : 0)] = ctx2d_number(ctx, e);
        given = canvas_inputs_add(ctx, given, e);
        JS_FreeValue(ctx, e);
        if (!isfinite(v[i]) || v[i] < 0) {
            JS_FreeValue(ctx, given);
            free(v);
            return;
        }
    }
    next = ctx2d_drawing_edit(ctx, st, &s);
    free(s->dash);
    s->dash = v;
    s->dash_n = n * times;
    canvas_state_give(ctx, s, M_SET_LINE_DASH, given);
    ctx2d_drawing_set(ctx, st, next);
}

static JSValue ctx2d_get_line_dash(JSContext *ctx, JSValueConst st)
{
    JSValue d = ctx2d_drawing(ctx, st), out = JS_NewArray(ctx);
    const CanvasState *s = canvas_state_of(d);
    uint32_t i;

    for (i = 0; !JS_IsException(out) && i < s->dash_n; i++)
        JS_DefinePropertyValueUint32(ctx, out, i, JS_NewFloat64(ctx, s->dash[i]), JS_PROP_C_W_E);
    JS_FreeValue(ctx, d);
    return out;
}

/* §4.12.5.1.2 getContextAttributes(): a new object for each call. */
static JSValue ctx2d_get_context_attributes(JSContext *ctx, JSValueConst st)
{
    JSValue out = JS_NewObject(ctx);

    if (JS_IsException(out)) return out;
    JS_SetPropertyStr(ctx, out, "alpha", JS_NewBool(ctx, ctx2d_bool(ctx, st, "alpha")));
    JS_SetPropertyStr(ctx, out, "desynchronized", JS_NewBool(ctx, ctx2d_bool(ctx, st, "desynchronized")));
    JS_SetPropertyStr(ctx, out, "colorSpace",
                      JS_NewString(ctx, IMAGE_DATA_COLOR_SPACES[ctx2d_int(ctx, st, "colorSpace")]));
    JS_SetPropertyStr(ctx, out, "colorType",
                      JS_NewString(ctx, CANVAS_COLOR_TYPES[ctx2d_int(ctx, st, "colorType")]));
    JS_SetPropertyStr(ctx, out, "willReadFrequently",
                      JS_NewBool(ctx, ctx2d_bool(ctx, st, "willReadFrequently")));
    return out;
}

/* The canvas's 2D bitmap can be lost only where it is not this agent's memory, so isContextLost() answers false; one past
   the size a canvas can have, which Chrome 159 reports as lost, holds no pixels. */
static JSValue ctx2d_is_context_lost(JSContext *ctx, JSValueConst st)
{
    JSValue canvas = JS_GetPropertyStr(ctx, st, "canvas");
    CanvasBitmap b;
    bool lost = canvas_bitmap_get(ctx, canvas, &b) && b.width != 0 && b.height != 0 && !canvas_bitmap_is_backed(&b);

    JS_FreeValue(ctx, canvas);
    return JS_NewBool(ctx, lost);
}

static JSValue js_ctx2d_state_member(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue st = ctx2d_state_of(ctx, this_val, NAMES[magic]), out = JS_UNDEFINED, stack, d;
    uint32_t n;

    (void)argc;
    if (JS_IsException(st)) return JS_EXCEPTION;
    switch (magic) {
    case M_SAVE:
        stack = ctx2d_stack(ctx, st);
        JS_DefinePropertyValueUint32(ctx, stack, ctx2d_stack_len(ctx, stack), ctx2d_drawing(ctx, st), JS_PROP_C_W_E);
        JS_FreeValue(ctx, stack);
        break;
    case M_RESTORE:   /* nothing where the stack is empty */
        stack = ctx2d_stack(ctx, st);
        n = ctx2d_stack_len(ctx, stack);
        if (n > 0) {
            ctx2d_drawing_set(ctx, st, JS_GetPropertyUint32(ctx, stack, n - 1));
            CHECK(JS_SetPropertyStr(ctx, stack, "length", JS_NewUint32(ctx, n - 1)) >= 0,
                  "§4.12.5.1.3: a 2D context's drawing state stack could not be popped");
        }
        JS_FreeValue(ctx, stack);
        break;
    case M_RESET: ctx2d_reset_to_default(ctx, st); break;
    case M_BEGIN_PATH: ctx2d_empty_default_path(ctx, st); break;
    case M_IS_CONTEXT_LOST: out = ctx2d_is_context_lost(ctx, st); break;
    case M_GET_CONTEXT_ATTRIBUTES: out = ctx2d_get_context_attributes(ctx, st); break;
    case M_GET_LINE_DASH: out = ctx2d_get_line_dash(ctx, st); break;
    case M_SET_LINE_DASH: ctx2d_set_line_dash(ctx, st, argv[0]); break;
    case M_GET_TRANSFORM:
        d = ctx2d_drawing(ctx, st);
        out = dom_matrix_new_2d(ctx, canvas_state_of(d)->m);
        JS_FreeValue(ctx, d);
        break;
    default: DFAIL("a 2D context's state member has no arm"); break;
    }
    JS_FreeValue(ctx, st);
    return out;
}

/* §4.12.5.1.10's gradient factories. */
static JSValue js_ctx2d_create_gradient(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue st = ctx2d_state_of(ctx, this_val, NAMES[magic]);
    int n = magic == M_LINEAR_GRADIENT ? 4 : magic == M_RADIAL_GRADIENT ? 6 : 3, i;
    double a[6] = { 0 };
    JSValue given = JS_UNDEFINED;

    (void)argc;
    if (JS_IsException(st)) return JS_EXCEPTION;
    JS_FreeValue(ctx, st);
    for (i = 0; i < n; i++)
        if (!idl_number_of(ctx, IDL_DOUBLE, argv[i], &a[i])) a[i] = 0;
    if (magic == M_RADIAL_GRADIENT && (a[2] < 0 || a[5] < 0))
        return JS_ThrowDOMException(ctx, "IndexSizeError", "createRadialGradient was given a negative radius");
    for (i = 0; i < n; i++) given = canvas_inputs_add(ctx, given, argv[i]);
    return canvas_gradient_new(ctx, magic == M_LINEAR_GRADIENT ? CANVAS_GRADIENT_LINEAR
                                    : magic == M_RADIAL_GRADIENT ? CANVAS_GRADIENT_RADIAL : CANVAS_GRADIENT_CONIC,
                               a, given);
}

/* ---- the current default path ------------------------------------------------------------------------------ */

static JSValue js_ctx2d_path_member(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue st, path, d;
    int r, i;

    DCHECK(magic >= 0 && magic < CANVAS_PATH_M_COUNT,
           "a CanvasPath member on a 2D context ran with a magic outside the mixin's own list");
    st = ctx2d_state_of(ctx, this_val, CANVAS_PATH_M_NAMES[magic]);
    if (JS_IsException(st)) return JS_EXCEPTION;
    path = ctx2d_path(ctx, st);
    d = ctx2d_drawing(ctx, st);
    canvas_inputs_note(ctx, path, canvas_state_given(ctx, canvas_state_of(d), M_TRANSFORM));
    for (i = 0; i < argc; i++) canvas_inputs_note(ctx, path, canvas_inputs_add(ctx, JS_UNDEFINED, argv[i]));
    r = canvas_path_member_mapped(ctx, path, magic, argc, argv, canvas_state_of(d)->m);
    JS_FreeValue(ctx, d);
    JS_FreeValue(ctx, path);
    JS_FreeValue(ctx, st);
    return r < 0 ? JS_EXCEPTION : JS_UNDEFINED;
}

static void round_rect_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    canvas_radii_visit(ctx, st, v);
}

#define ROUND_RECT_STAGES(X) X(ROUND_RECT, "HTML §4.12.5.1.6 roundRect() — its radii converted, then its steps")
enum { IDL_STEP_STAGE_BASE(ROUND_RECT_STAGES) ROUND_RECT_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const ROUND_RECT_STEPS[] = { ROUND_RECT_STAGES(JS_STEP_STAGE_LABEL) NULL };

static int js_ctx2d_round_rect(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv,
                               JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    CanvasRadiiWork *w = state;
    JSValue st, path, d;
    double a[4];
    int r = canvas_radii_run(ctx, hdr, w, argc > 4 ? argv[4] : JS_UNDEFINED, &cb_result, out_cb, out_argc), i;

    if (r > 0) return r;
    if (r < 0) return JS_STEP_ABRUPT;
    st = ctx2d_state_of(ctx, hdr->this_val, "roundRect");
    if (JS_IsException(st)) return JS_STEP_ABRUPT;
    for (i = 0; i < 4; i++) a[i] = ctx2d_number(ctx, argv[i]);
    path = ctx2d_path(ctx, st);
    d = ctx2d_drawing(ctx, st);
    canvas_inputs_note(ctx, path, canvas_state_given(ctx, canvas_state_of(d), M_TRANSFORM));
    for (i = 0; i < 4; i++) canvas_inputs_note(ctx, path, canvas_inputs_add(ctx, JS_UNDEFINED, argv[i]));
    r = canvas_path_round_rect(ctx, path, a, &w->radii, canvas_state_of(d)->m);
    JS_FreeValue(ctx, d);
    JS_FreeValue(ctx, path);
    JS_FreeValue(ctx, st);
    *presult = JS_UNDEFINED;
    return r < 0 ? JS_STEP_ABRUPT : JS_STEP_DONE;
}

static const IdlStepDecl ROUND_RECT_DECL = {
    js_ctx2d_round_rect, sizeof(CanvasRadiiWork), round_rect_visit, NULL,
    "HTML §4.12.5.1.6 CanvasRenderingContext2D's roundRect()", ROUND_RECT_STEPS
};

/* ---- painting -------------------------------------------------------------------------------------------------- */

/* Records an operation of `kind` over `path` (taken) on the canvas under the drawing state `d`, whose stroke is over the
   space `m` maps to device pixels. `covers` says that it hides every pixel under it, so what was recorded is dropped. */
static void ctx2d_record(JSContext *ctx, JSValueConst st, JSValueConst d, CanvasOpKind kind, RasterPath *path,
                         RasterFillRule rule, const double *m, bool covers)
{
    JSValue canvas = JS_GetPropertyStr(ctx, st, "canvas"), prev, op;
    const CanvasState *s = canvas_state_of(d);
    const CanvasStyle *style = kind == CANVAS_OP_STROKE ? &s->stroke : &s->fill;
    CanvasBitmap b;
    CanvasOp *o;

    if (canvas_bitmap_get(ctx, canvas, &b) && canvas_bitmap_is_backed(&b)) {
        if (covers) canvas_bitmap_clear(ctx, canvas, b.opaque);
        if (kind != CANVAS_OP_CLEAR || !covers) {
            prev = canvas_bitmap_operations(ctx, canvas);
            op = canvas_op_new(ctx, kind, prev, path, &o);
            JS_FreeValue(ctx, prev);
            o->state = JS_DupValue(ctx, d);
            if (kind != CANVAS_OP_CLEAR && !JS_IsUndefined(style->object)) {
                o->paint = canvas_gradient_is(style->object) ? canvas_gradient_value(ctx, style->object)
                                                             : canvas_pattern_value(ctx, style->object);
                if (canvas_pattern_is(style->object) && !canvas_pattern_value_of(o->paint)->clean)
                    canvas_bitmap_taint(ctx, canvas);
            }
            o->rule = (uint8_t)rule;
            if (m != NULL) memcpy(o->m, m, sizeof o->m);
            canvas_bitmap_record(ctx, canvas, op);
        }
    }
    JS_FreeValue(ctx, canvas);
}

/* Whether an operation of `kind`, one that draws a text where `text`, reads what the state's `key` gives it. */
static bool ctx2d_key_reaches(int key, CanvasOpKind kind, bool text)
{
    switch (key) {
    case M_FILL_STYLE: return kind == CANVAS_OP_FILL;
    case M_STROKE_STYLE: case M_LINE_WIDTH: case M_LINE_CAP: case M_LINE_JOIN: case M_MITER_LIMIT: case M_DASH_OFFSET:
    case M_SET_LINE_DASH:
        return kind == CANVAS_OP_STROKE;
    case M_FONT: case M_LANG: case M_TEXT_ALIGN: case M_TEXT_BASELINE: case M_DIRECTION: case M_LETTER_SPACING:
    case M_FONT_KERNING: case M_FONT_STRETCH: case M_FONT_VARIANT_CAPS: case M_TEXT_RENDERING: case M_WORD_SPACING:
        return text;
    case M_TRANSFORM: case M_CLIP: return true;
    default: return kind != CANVAS_OP_CLEAR;
    }
}

/* `list` (taken) with the unknowns such an operation reads of the state `s`. Owned. */
static JSValue ctx2d_state_inputs(JSContext *ctx, const CanvasState *s, CanvasOpKind kind, bool text, JSValue list)
{
    const JSValue *style = kind == CANVAS_OP_STROKE ? &s->stroke.object : &s->fill.object;
    JSValue more, value;
    int key;

    for (key = 0; !JS_IsUndefined(s->given) && key < M_COUNT; key++) {
        if (!ctx2d_key_reaches(key, kind, text)) continue;
        more = canvas_state_given(ctx, s, (uint32_t)key);
        list = canvas_inputs_join(ctx, list, more);
        JS_FreeValue(ctx, more);
    }
    if ((kind == CANVAS_OP_FILL || kind == CANVAS_OP_STROKE) && !JS_IsUndefined(*style)) {
        value = canvas_gradient_is(*style) ? canvas_gradient_value(ctx, *style) : canvas_pattern_value(ctx, *style);
        more = canvas_gradient_is(*style) ? canvas_gradient_inputs(ctx, value)
                                          : JS_DupValue(ctx, canvas_pattern_value_of(value)->inputs);
        list = canvas_inputs_join(ctx, list, more);
        JS_FreeValue(ctx, more);
        JS_FreeValue(ctx, value);
    }
    return list;
}

/* The canvas's bitmap from here on holds what an operation of `kind` painted from the unknowns among `argv`, those of
   `more` (a list, taken) and the state's. */
static void ctx2d_note_painted(JSContext *ctx, JSValueConst st, const CanvasState *s, CanvasOpKind kind, bool text,
                               int argc, JSValueConst *argv, JSValue more)
{
    JSValue canvas = JS_GetPropertyStr(ctx, st, "canvas");
    int i;

    for (i = 0; i < argc; i++) more = canvas_inputs_add(ctx, more, argv[i]);
    canvas_bitmap_note_inputs(ctx, canvas, ctx2d_state_inputs(ctx, s, kind, text, more));
    JS_FreeValue(ctx, canvas);
}

/* Whether the rectangle covers every pixel of the canvas under `s`'s matrix, with no clipping region. */
static bool ctx2d_rect_covers(JSContext *ctx, JSValueConst st, const CanvasState *s, double x, double y, double w,
                              double h)
{
    JSValue canvas = JS_GetPropertyStr(ctx, st, "canvas");
    double x0, y0, x1, y1;
    CanvasBitmap b;
    bool has = canvas_bitmap_get(ctx, canvas, &b);

    JS_FreeValue(ctx, canvas);
    if (!has || !JS_IsNull(s->clip) || s->m[1] != 0 || s->m[2] != 0) return false;
    affine_map(s->m, x, y, &x0, &y0);
    affine_map(s->m, x + w, y + h, &x1, &y1);
    return fmin(x0, x1) <= 0 && fmin(y0, y1) <= 0 && fmax(x0, x1) >= b.width && fmax(y0, y1) >= b.height;
}

/* §4.12.5.1.11 "Drawing rectangles to the bitmap". */
static JSValue js_ctx2d_rect(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue st = ctx2d_state_of(ctx, this_val, NAMES[magic]), d;
    const CanvasState *s;
    RasterPath user, device;
    double a[4];
    int i;

    (void)argc;
    if (JS_IsException(st)) return JS_EXCEPTION;
    for (i = 0; i < 4; i++) a[i] = ctx2d_number(ctx, argv[i]);
    if (!isfinite(a[0]) || !isfinite(a[1]) || !isfinite(a[2]) || !isfinite(a[3]) ||
        (magic == M_STROKE_RECT ? a[2] == 0 && a[3] == 0 : a[2] == 0 || a[3] == 0)) {
        JS_FreeValue(ctx, st);
        return JS_UNDEFINED;
    }
    d = ctx2d_drawing(ctx, st);
    s = canvas_state_of(d);
    raster_path_init(&user);
    if (magic == M_STROKE_RECT) {
        /* A rectangle with one zero side is stroked as the line between its corners. */
        if (a[2] != 0 && a[3] != 0) {
            raster_path_rect(&user, a[0], a[1], a[2], a[3]);
        } else {
            raster_path_move_to(&user, a[0], a[1]);
            raster_path_line_to(&user, a[0] + a[2], a[1] + a[3]);
        }
        ctx2d_record(ctx, st, d, CANVAS_OP_STROKE, &user, RASTER_FILL_NONZERO, s->m, false);
        ctx2d_note_painted(ctx, st, s, CANVAS_OP_STROKE, false, 4, argv, JS_UNDEFINED);
    } else {
        bool clear = magic == M_CLEAR_RECT, covers = ctx2d_rect_covers(ctx, st, s, a[0], a[1], a[2], a[3]);

        covers = covers && (clear || (s->op == COMPOSITE_SOURCE_OVER && s->global_alpha == 1 && s->shadow_color.a <= 0 &&
                                      JS_IsUndefined(s->fill.object) && s->fill.color.a == 1));
        raster_path_rect(&user, a[0], a[1], a[2], a[3]);
        raster_path_init(&device);
        raster_path_append_mapped(&device, user.v, user.n, s->m);
        ctx2d_record(ctx, st, d, clear ? CANVAS_OP_CLEAR : CANVAS_OP_FILL, &device, RASTER_FILL_NONZERO, NULL, covers);
        if (!clear || !covers)
            ctx2d_note_painted(ctx, st, s, clear ? CANVAS_OP_CLEAR : CANVAS_OP_FILL, false, 4, argv, JS_UNDEFINED);
        raster_path_free(&device);
    }
    raster_path_free(&user);
    JS_FreeValue(ctx, d);
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;
}

/* The intended path and rule of a member of §4.12.5.1.13: argv[*at] is a Path2D, which the matrix maps, or the first
   overload's next argument, and the current default path is in device pixels already. The path is appended to `out` in the
   space `to` maps device pixels to (NULL for device pixels). `*at` steps past a Path2D. `*inputs` is the path's
   (canvas_inputs.h). */
static void ctx2d_intended_path(JSContext *ctx, JSValueConst st, const CanvasState *s, JSValueConst *argv, int argc,
                                int *at, const double *to, RasterPath *out, JSValue *inputs)
{
    static const double IDENTITY[6] = { 1, 0, 0, 1, 0, 0 };

    if (*at < argc && path_2d_is(argv[*at])) {
        /* `to` undoes the matrix that would have mapped it. */
        canvas_path_to_raster(ctx, path_2d_path(argv[*at]), to != NULL ? IDENTITY : s->m, out);
        *inputs = canvas_inputs_of(ctx, path_2d_path(argv[*at]));
        (*at)++;
    } else {
        JSValue path = ctx2d_path(ctx, st);

        canvas_path_to_raster(ctx, path, to != NULL ? to : IDENTITY, out);
        *inputs = canvas_inputs_of(ctx, path);
        JS_FreeValue(ctx, path);
    }
}

/* A CanvasFillRule argument at argv[at], `nonzero` where it is absent: false with the TypeError of Web IDL §3.2.18
   "Enumeration types" pending for a string that is neither. */
static bool ctx2d_fill_rule(JSContext *ctx, int argc, JSValueConst *argv, int at, RasterFillRule *out)
{
    const char *text;
    size_t len;
    int k;

    *out = RASTER_FILL_NONZERO;
    if (at >= argc || JS_IsUndefined(argv[at])) return true;
    text = canvas_example_text(ctx, argv[at], &len);
    if (text == NULL) return !JS_HasException(ctx);
    k = ctx2d_index_of(CTX2D_FILL_RULES, text, len);
    JS_FreeCString(ctx, text);
    if (k < 0) return JS_ThrowTypeError(ctx, "the provided value is not a valid enum value of type CanvasFillRule"), false;
    *out = (RasterFillRule)k;
    return true;
}

/* §4.12.5.1.13's fill(), stroke() and clip(), with and without a Path2D. */
static JSValue js_ctx2d_draw_path(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue st = ctx2d_state_of(ctx, this_val, NAMES[magic]), d, next, out = JS_UNDEFINED, inputs = JS_UNDEFINED;
    const CanvasState *s;
    CanvasState *edit;
    RasterFillRule rule = RASTER_FILL_NONZERO;
    double inverse[6];
    RasterPath path;
    CanvasOp *o;
    int at = 0;

    if (JS_IsException(st)) return JS_EXCEPTION;
    d = ctx2d_drawing(ctx, st);
    s = canvas_state_of(d);
    raster_path_init(&path);
    if (magic == M_STROKE) {
        /* The stroke is traced in the space of the matrix; one with no inverse collapses it. */
        if (affine_invert(inverse, s->m)) {
            ctx2d_intended_path(ctx, st, s, argv, argc, &at, inverse, &path, &inputs);
            ctx2d_record(ctx, st, d, CANVAS_OP_STROKE, &path, rule, s->m, false);
            ctx2d_note_painted(ctx, st, s, CANVAS_OP_STROKE, false, 0, NULL, JS_DupValue(ctx, inputs));
        }
    } else {
        ctx2d_intended_path(ctx, st, s, argv, argc, &at, NULL, &path, &inputs);
        if (at == 0 && argc > 1) out = JS_ThrowTypeError(ctx, "%s's first argument is not a Path2D", NAMES[magic]);
        else if (!ctx2d_fill_rule(ctx, argc, argv, at, &rule)) out = JS_EXCEPTION;
        else if (magic == M_FILL) {
            ctx2d_record(ctx, st, d, CANVAS_OP_FILL, &path, rule, NULL, false);
            ctx2d_note_painted(ctx, st, s, CANVAS_OP_FILL, false, argc, argv, JS_DupValue(ctx, inputs));
        } else {
            JSValue clip = canvas_op_new(ctx, CANVAS_OP_CLIP, s->clip, &path, &o);

            o->rule = (uint8_t)rule;
            next = ctx2d_drawing_edit(ctx, st, &edit);
            JS_FreeValue(ctx, edit->clip);
            edit->clip = clip;
            for (; at < argc; at++) inputs = canvas_inputs_add(ctx, inputs, argv[at]);
            clip = canvas_state_given(ctx, s, M_CLIP);
            inputs = canvas_inputs_join(ctx, inputs, clip);
            JS_FreeValue(ctx, clip);
            canvas_state_give(ctx, edit, M_CLIP, JS_DupValue(ctx, inputs));
            ctx2d_drawing_set(ctx, st, next);
        }
    }
    JS_FreeValue(ctx, inputs);
    raster_path_free(&path);
    JS_FreeValue(ctx, d);
    JS_FreeValue(ctx, st);
    return out;
}

static bool ctx2d_edges_wind(const RasterEdges *e, RasterFillRule rule, double x, double y)
{
    long winding = 0;
    size_t i;

    for (i = 0; i < e->n; i++) {
        const RasterEdge *g = &e->v[i];
        double cross = (g->x1 - g->x0) * (y - g->y0) - (g->y1 - g->y0) * (x - g->x0);

        if (g->y0 <= y && g->y1 > y && cross > 0) winding++;
        else if (g->y1 <= y && g->y0 > y && cross < 0) winding--;
    }
    return rule == RASTER_FILL_EVENODD ? winding & 1 : winding != 0;
}

/* Whether (x, y) is inside the closed edges under `rule` or on the edge of their inside: "points on the path itself must be
   considered to be inside the path", which Chrome 159 holds of a path with an area and not of a rectangle with a zero
   side, so the point is asked with the four corners of a square about it far smaller than a pixel. */
static bool ctx2d_edges_hold(const RasterEdges *e, RasterFillRule rule, double x, double y)
{
    const double d = 1e-7 * (1 + fabs(x) + fabs(y));

    return ctx2d_edges_wind(e, rule, x, y) || ctx2d_edges_wind(e, rule, x - d, y - d) || ctx2d_edges_wind(e, rule, x + d, y - d) ||
           ctx2d_edges_wind(e, rule, x - d, y + d) || ctx2d_edges_wind(e, rule, x + d, y + d);
}

/* §4.12.5.1.13's isPointInPath() and isPointInStroke(), over a point "treated as coordinates in the canvas coordinate space
   unaffected by the current transformation". The
   answer over an unknown coordinate, path or matrix is an unknown derived from it. */
static JSValue js_ctx2d_is_point(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue st = ctx2d_state_of(ctx, this_val, NAMES[magic]), d, out = JS_FALSE, inputs = JS_UNDEFINED;
    RasterFillRule rule = RASTER_FILL_NONZERO;
    const CanvasState *s;
    double inverse[6], x = 0, y = 0;
    RasterEdges edges;
    RasterPath path;
    bool stroke = magic == M_IS_POINT_IN_STROKE;
    int at = 0;

    if (JS_IsException(st)) return JS_EXCEPTION;
    if (path_2d_is(argv[0]) && !idl_arg_given(argc, argv, 2)) {   /* two arguments are the numbers' overload: NaN */
        JS_FreeValue(ctx, st);
        return JS_FALSE;
    }
    d = ctx2d_drawing(ctx, st);
    s = canvas_state_of(d);
    raster_path_init(&path);
    raster_edges_init(&edges);
    if (!stroke || affine_invert(inverse, s->m)) {
        ctx2d_intended_path(ctx, st, s, argv, argc, &at, stroke ? inverse : NULL, &path, &inputs);
        if (!stroke && !ctx2d_fill_rule(ctx, argc, argv, at + 2, &rule)) out = JS_EXCEPTION;
        x = ctx2d_number(ctx, argv[at]);
        y = ctx2d_number(ctx, argv[at + 1]);
        if (!JS_IsException(out) && isfinite(x) && isfinite(y)) {
            if (stroke) {
                RasterStroke line = { s->line_width, (RasterLineCap)s->cap, (RasterLineJoin)s->join,
                                      fmax(s->miter_limit, 1), s->dash, s->dash_n, s->dash_offset };

                raster_path_stroke(&path, s->m, &line, 0.01, &edges);
            } else {
                raster_path_flatten(&path, 0.01, &edges);
            }
            thread_work_charge(THREAD_WORK_CANVAS_RASTER, edges.n);
            out = JS_NewBool(ctx, ctx2d_edges_hold(&edges, rule, x, y));
        }
        for (; at < argc; at++) inputs = canvas_inputs_add(ctx, inputs, argv[at]);
        inputs = ctx2d_state_inputs(ctx, s, stroke ? CANVAS_OP_STROKE : CANVAS_OP_CLEAR, false, inputs);
        if (!JS_IsUndefined(inputs)) {
            raster_edges_push(&edges, isfinite(x) ? x : 0, isfinite(y) ? y : 0, rule, 0);
            out = canvas_inputs_derive(ctx, inputs, NAMES[magic], edges.v, edges.n * sizeof *edges.v, out);
        }
        JS_FreeValue(ctx, inputs);
    }
    raster_edges_free(&edges);
    raster_path_free(&path);
    JS_FreeValue(ctx, d);
    JS_FreeValue(ctx, st);
    return out;
}

/* ---- §4.12.5.1.15 "Drawing images" and createPattern -------------------------------------------------------------- */

typedef struct {
    CanvasImageWork work;
} DrawImageState;

#define DRAW_IMAGE_STAGES(X) \
    X(DI_ENTER, "HTML §4.12.5.1.15 drawImage steps 1 and 2, or §4.12.5.1.10 createPattern's repetition") \
    X(DI_PIXELS, "HTML §4.12.5.1.15 check the usability of the image argument, and its pixels: one unit of an image's " \
                 "decode or of a canvas's painting per step")
enum { IDL_STEP_STAGE_BASE(DRAW_IMAGE_STAGES) DRAW_IMAGE_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const DRAW_IMAGE_STEPS[] = { DRAW_IMAGE_STAGES(JS_STEP_STAGE_LABEL) NULL };

static void draw_image_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    canvas_image_work_visit(ctx, &((DrawImageState *)st)->work, v);
}

/* drawImage's rectangles from its 3, 5 or 9 arguments: source and destination, each x, y, width and height. False where a
   coordinate is infinite or NaN, or a side is zero. */
static bool ctx2d_image_rects(JSContext *ctx, int argc, JSValueConst *argv, const CanvasImage *img, double src[4],
                              double dst[4])
{
    int n = argc >= 9 ? 8 : argc >= 5 ? 4 : 2, i;
    double a[8] = { 0 };

    for (i = 0; i < n; i++) {
        a[i] = ctx2d_number(ctx, argv[1 + i]);
        if (!isfinite(a[i])) return false;
    }
    src[0] = src[1] = 0;
    src[2] = img->drawn_w;
    src[3] = img->drawn_h;
    dst[2] = src[2];
    dst[3] = src[3];
    if (n == 8) memcpy(src, a, sizeof(double) * 4);
    memcpy(dst, n == 8 ? a + 4 : a, sizeof(double) * (n == 2 ? 2 : 4));
    return src[2] != 0 && src[3] != 0 && dst[2] != 0 && dst[3] != 0;
}

/* Step 5's clip of the source rectangle to the image, the destination cut in the same proportion, on one axis. */
static bool ctx2d_clip_axis(double *s, double *sl, double *d, double *dl, double limit)
{
    double lo, hi, k;

    if (*sl < 0) { *s += *sl; *sl = -*sl; }
    if (*dl < 0) { *d += *dl; *dl = -*dl; }
    lo = fmax(*s, 0);
    hi = fmin(*s + *sl, limit);
    if (!(lo < hi)) return false;
    k = *dl / *sl;
    *d += (lo - *s) * k;
    *dl = (hi - lo) * k;
    *s = lo;
    *sl = hi - lo;
    return true;
}

static void ctx2d_draw_image(JSContext *ctx, JSValueConst st, int argc, JSValueConst *argv, CanvasImage *img)
{
    JSValue canvas = JS_GetPropertyStr(ctx, st, "canvas"), d = ctx2d_drawing(ctx, st), prev, op;
    const CanvasState *s = canvas_state_of(d);
    double src[4], dst[4], place[6], inverse[6], x0, y0, x1, y1;
    RasterPath user, device;
    CanvasBitmap b;
    CanvasOp *o;

    if (ctx2d_image_rects(ctx, argc, argv, img, src, dst) && canvas_bitmap_get(ctx, canvas, &b) &&
        canvas_bitmap_is_backed(&b) && ctx2d_clip_axis(&src[0], &src[2], &dst[0], &dst[2], img->drawn_w) &&
        ctx2d_clip_axis(&src[1], &src[3], &dst[1], &dst[3], img->drawn_h) && affine_invert(inverse, img->m)) {
        raster_path_init(&user);
        raster_path_init(&device);
        raster_path_rect(&user, dst[0], dst[1], dst[2], dst[3]);
        raster_path_append_mapped(&device, user.v, user.n, s->m);
        prev = canvas_bitmap_operations(ctx, canvas);
        op = canvas_op_new(ctx, CANVAS_OP_IMAGE, prev, &device, &o);
        JS_FreeValue(ctx, prev);
        o->state = JS_DupValue(ctx, d);
        o->pixels = img->pixels;
        img->pixels = JS_UNDEFINED;
        o->width = img->width;
        o->height = img->height;
        o->straight = img->straight;
        /* The pixels' space to the image's natural size, that to the destination, and that by the matrix. */
        place[0] = dst[2] / src[2];
        place[1] = place[2] = 0;
        place[3] = dst[3] / src[3];
        place[4] = dst[0] - src[0] * place[0];
        place[5] = dst[1] - src[1] * place[3];
        affine_multiply(place, place, img->m);
        affine_multiply(o->m, s->m, place);
        affine_map(inverse, src[0], src[1], &x0, &y0);
        affine_map(inverse, src[0] + src[2], src[1] + src[3], &x1, &y1);
        o->src[0] = fmin(x0, x1);
        o->src[1] = fmin(y0, y1);
        o->src[2] = fmax(x0, x1);
        o->src[3] = fmax(y0, y1);
        canvas_bitmap_record(ctx, canvas, op);
        ctx2d_note_painted(ctx, st, s, CANVAS_OP_IMAGE, false, argc, argv, JS_DupValue(ctx, img->inputs));
        if (!img->clean) canvas_bitmap_taint(ctx, canvas);
        raster_path_free(&user);
        raster_path_free(&device);
    }
    JS_FreeValue(ctx, d);
    JS_FreeValue(ctx, canvas);
}

/* createPattern's repetition: false, with the SyntaxError pending, for a string that is none. */
static bool ctx2d_repetition(JSContext *ctx, JSValueConst v, bool *x, bool *y)
{
    static const char *const REPETITIONS[] = { "", "repeat", "repeat-x", "repeat-y", "no-repeat", NULL };
    const char *text;
    size_t len = 0;
    int k;

    text = JS_IsNull(v) ? NULL : canvas_example_text(ctx, v, &len);
    if (text == NULL && JS_HasException(ctx)) return false;
    k = text != NULL ? ctx2d_index_of(REPETITIONS, text, len) : 0;
    if (text != NULL) JS_FreeCString(ctx, text);
    if (k < 0) {
        JS_ThrowDOMException(ctx, "SyntaxError", "createPattern was given no repetition keyword");
        return false;
    }
    *x = k <= 2;
    *y = k <= 1 || k == 3;
    return true;
}

/* drawImage(image, dx, dy), (image, dx, dy, dw, dh) and (image, sx, sy, sw, sh, dx, dy, dw, dh), and
   createPattern(image, repetition). */
static int js_ctx2d_image(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv, JSValue cb_result,
                          JSValue *presult, JSValue **out_cb, int *out_argc)
{
    DrawImageState *s = state;
    int magic = idl_step_magic(hdr);
    JSValue st = ctx2d_state_of(ctx, hdr->this_val, NAMES[magic]);
    bool x = false, y = false;
    CanvasImage img;

    (void)cb_result; (void)out_cb; (void)out_argc;
    if (JS_IsException(st)) return JS_STEP_ABRUPT;
    if (hdr->stage == DI_ENTER) {
        if (magic == M_CREATE_PATTERN) ctx2d_repetition(ctx, argv[1], &x, &y);
        else if (argc != 3 && argc != 5 && argc < 9)
            JS_ThrowTypeError(ctx, "drawImage: valid arities are 3, 5 and 9, but %d arguments provided", argc);
        hdr->stage = DI_PIXELS;
        JS_FreeValue(ctx, st);
        return JS_HasException(ctx) ? JS_STEP_ABRUPT : JS_STEP_YIELD;
    }
    switch (canvas_image_source_resolve(ctx, argv[0], &s->work, &img)) {
    case CANVAS_IMAGE_NOT_YET:
        JS_FreeValue(ctx, st);
        return JS_STEP_YIELD;
    case CANVAS_IMAGE_BROKEN:
        JS_ThrowDOMException(ctx, "InvalidStateError", "%s: the image argument is broken, or a canvas with a zero side",
                             NAMES[magic]);
        break;
    case CANVAS_IMAGE_BAD:
        if (magic == M_CREATE_PATTERN) *presult = JS_NULL;
        break;
    case CANVAS_IMAGE_READY:
        if (magic == M_CREATE_PATTERN) {
            ctx2d_repetition(ctx, argv[1], &x, &y);
            *presult = canvas_pattern_new(ctx, &img, x, y);
        } else {
            ctx2d_draw_image(ctx, st, argc, argv, &img);
        }
        break;
    }
    JS_FreeValue(ctx, img.pixels);
    JS_FreeValue(ctx, img.inputs);
    JS_FreeValue(ctx, st);
    return JS_HasException(ctx) ? JS_STEP_ABRUPT : JS_STEP_DONE;
}

static const IdlStepDecl IMAGE_DECL = {
    js_ctx2d_image, sizeof(DrawImageState), draw_image_visit, NULL,
    "HTML §4.12.5.1.15 CanvasRenderingContext2D's drawImage() and §4.12.5.1.10's createPattern()", DRAW_IMAGE_STEPS
};

/* ---- §4.12.5.1.12 "Drawing text to the bitmap" ---------------------------------------------------------------- */

/* fillText(text, x, y, maxWidth), strokeText of the same, and measureText(text). A text wider than `maxWidth` is squeezed
   to it. */
static int js_ctx2d_draw_text(JSContext *ctx, JSStepHdr *hdr, void *ask, int argc, JSValueConst *argv,
                              JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    int magic = idl_step_magic(hdr), rc = 0;
    JSValue st = ctx2d_state_of(ctx, hdr->this_val, NAMES[magic]), d, out = JS_UNDEFINED;
    double x = 0, y = 0, most = INFINITY, squeeze = 1;
    const CanvasState *s;
    RasterPath user, device;
    const char *text, *held;
    CanvasText t;
    size_t len;
    bool rtl = false;

    (void)cb_result; (void)out_cb; (void)out_argc;
    if (JS_IsException(st)) return JS_STEP_ABRUPT;
    if (magic != M_MEASURE_TEXT) {
        x = ctx2d_number(ctx, argv[1]);
        y = ctx2d_number(ctx, argv[2]);
        if (idl_arg_given(argc, argv, 3)) {
            most = ctx2d_number(ctx, argv[3]);
            if (!isfinite(most) || most <= 0) x = NAN;
        }
    }
    held = text = canvas_example_text(ctx, argv[0], &len);
    if (text == NULL) {   /* an unknown with no example draws no glyph of its own, and its worlds do */
        text = "";
        len = 0;
    }
    if (JS_HasException(ctx) || !isfinite(x) || !isfinite(y)) {
        if (held != NULL) JS_FreeCString(ctx, held);
        JS_FreeValue(ctx, st);
        return JS_HasException(ctx) ? JS_STEP_ABRUPT : JS_STEP_DONE;
    }
    d = ctx2d_drawing(ctx, st);
    s = canvas_state_of(d);
    if (s->direction == CANVAS_DIRECTION_INHERIT) rc = ctx2d_direction_step(ctx, hdr, ask, st, &rtl);
    if (rc) {
        JS_FreeValue(ctx, d);
        if (held != NULL) JS_FreeCString(ctx, held);
        JS_FreeValue(ctx, st);
        return rc;
    }
    canvas_text_prepare(ctx, s, text, len, rtl, &t);
    if (magic == M_MEASURE_TEXT) {
        out = text_metrics_new(ctx, &t.metrics, ctx2d_state_inputs(ctx, s, CANVAS_OP_CLIP, true,
                                                                   canvas_inputs_add(ctx, JS_UNDEFINED, argv[0])));
    } else {
        raster_path_init(&user);
        if (t.metrics.width > most) squeeze = most / t.metrics.width;
        canvas_text_outline(&t, x, y, squeeze, &user);
        if (user.n != 0 && magic == M_STROKE_TEXT) {
            ctx2d_record(ctx, st, d, CANVAS_OP_STROKE, &user, RASTER_FILL_NONZERO, s->m, false);
        } else if (user.n != 0) {
            raster_path_init(&device);
            raster_path_append_mapped(&device, user.v, user.n, s->m);
            ctx2d_record(ctx, st, d, CANVAS_OP_FILL, &device, RASTER_FILL_NONZERO, NULL, false);
            raster_path_free(&device);
        }
        raster_path_free(&user);
        ctx2d_note_painted(ctx, st, s, magic == M_STROKE_TEXT ? CANVAS_OP_STROKE : CANVAS_OP_FILL, true, argc, argv,
                           JS_UNDEFINED);
    }
    canvas_text_free(&t);
    if (held != NULL) JS_FreeCString(ctx, held);
    JS_FreeValue(ctx, d);
    JS_FreeValue(ctx, st);
    *presult = out;
    return JS_IsException(out) ? JS_STEP_ABRUPT : JS_STEP_DONE;
}

static const IdlStepDecl DRAW_TEXT_DECL = {
    js_ctx2d_draw_text, sizeof(CanvasStyleAsk), ctx2d_style_visit, NULL,
    "HTML §4.12.5.1.12 fillText(), strokeText() and measureText()", CANVAS_STYLE_STEPS
};

/* ---- §4.12.5.1.16 "Pixel manipulation" -------------------------------------------------------------------------- */

/* The straight RGBA bytes at `px` from color space `from` to `to`, indices into IMAGE_DATA_COLOR_SPACES. */
static void ctx2d_convert_pixels(uint8_t *px, size_t n, int from, int to)
{
    static const CssColorSpace SPACES[] = { CSS_COLOR_SPACE_SRGB, CSS_COLOR_SPACE_SRGB_LINEAR, CSS_COLOR_SPACE_DISPLAY_P3,
                                            CSS_COLOR_SPACE_DISPLAY_P3_LINEAR };
    size_t i;
    int k;

    CHECK(from >= 0 && to >= 0 && (size_t)from < sizeof SPACES / sizeof *SPACES && (size_t)to < sizeof SPACES / sizeof *SPACES,
          "a PredefinedColorSpace value has no row in the pixel conversion's table");
    for (i = 0; from != to && i < n; i++) {
        uint8_t *p = px + i * 4;
        CssColor c = { .space = SPACES[from], .c = { p[0] / 255.0, p[1] / 255.0, p[2] / 255.0 }, .a = 1 };

        css_color_convert(&c, SPACES[to]);
        for (k = 0; k < 3; k++) p[k] = (uint8_t)lrint(fmin(fmax(c.c[k], 0), 1) * 255);
    }
}

/* An [EnforceRange] long a converted double at `v` denotes: false with the TypeError pending. */
static bool ctx2d_enforced_long(JSContext *ctx, JSValueConst v, int64_t *out)
{
    double d = trunc(ctx2d_number(ctx, v));

    if (!(d >= INT32_MIN && d <= INT32_MAX))
        return JS_ThrowTypeError(ctx, "createImageData: a side is outside the range of long"), false;
    *out = (int64_t)d;
    return true;
}

/* createImageData(sw, sh, settings) and createImageData(imageData), whose first arguments share a position. */
static JSValue js_ctx2d_create_image_data(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue st = ctx2d_state_of(ctx, this_val, NAMES[magic]);
    int64_t sw, sh;
    int cs;

    if (JS_IsException(st)) return JS_EXCEPTION;
    cs = ctx2d_int(ctx, st, "colorSpace");
    JS_FreeValue(ctx, st);
    if (image_data_color_space(argv[0]) >= 0) {
        ImageDataPixels like;

        image_data_pixels(ctx, argv[0], &like);
        return image_data_new(ctx, like.width, like.height, image_data_color_space(argv[0]));
    }
    if (!idl_arg_given(argc, argv, 1)) return JS_ThrowTypeError(ctx, "createImageData's argument is not an ImageData");
    if (!ctx2d_enforced_long(ctx, argv[0], &sw) || !ctx2d_enforced_long(ctx, argv[1], &sh)) return JS_EXCEPTION;
    if (sw == 0 || sh == 0)
        return JS_ThrowDOMException(ctx, "IndexSizeError", "createImageData was asked for a rectangle with a zero side");
    if (idl_arg_given(argc, argv, 2)) cs = ctx2d_enum_index(ctx, argv[2], "colorSpace", IMAGE_DATA_COLOR_SPACES, cs);
    return image_data_new(ctx, (uint32_t)(sw < 0 ? -sw : sw), (uint32_t)(sh < 0 ? -sh : sh), cs);
}

typedef struct {
    CanvasFlush *flush;   /* the walk painting the canvas's operations, a re-derivable cache */
} GetImageDataState;

#define GET_IMAGE_DATA_STAGES(X) \
    X(GID_ENTER, "HTML §4.12.5.1.16 getImageData steps 1 and 2") \
    X(GID_PAINT, "HTML §4.12.5.1.22 Drawing model — the canvas's recorded operations, a band of rows per step") \
    X(GID_READ,  "HTML §4.12.5.1.16 getImageData steps 3 to 7")
enum { IDL_STEP_STAGE_BASE(GET_IMAGE_DATA_STAGES) GET_IMAGE_DATA_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const GET_IMAGE_DATA_STEPS[] = { GET_IMAGE_DATA_STAGES(JS_STEP_STAGE_LABEL) NULL };

static void get_image_data_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    GetImageDataState *s = st;

    v->cache(ctx, (void **)&s->flush, canvas_flush_destroy);
}

/* Steps 3 to 7 over a painted bitmap. */
static JSValue ctx2d_read_pixels(JSContext *ctx, JSValueConst st, const CanvasBitmap *b, JSValueConst *argv)
{
    int own = ctx2d_int(ctx, st, "colorSpace"), cs, i;
    int64_t r[4], x, y;
    ImageDataPixels dst;
    JSValue out;

    for (i = 0; i < 4; i++) {
        double d = ctx2d_number(ctx, argv[i]);

        r[i] = isfinite(d) ? (int64_t)d : 1;
    }
    cs = ctx2d_enum_index(ctx, argv[4], "colorSpace", IMAGE_DATA_COLOR_SPACES, own);
    /* The conversion ([EnforceRange] long) bounded both sides, so their magnitudes fit. */
    out = image_data_new(ctx, (uint32_t)(r[2] < 0 ? -r[2] : r[2]), (uint32_t)(r[3] < 0 ? -r[3] : r[3]), cs);
    if (JS_IsException(out)) return out;
    if (r[2] < 0) { r[0] += r[2]; r[2] = -r[2]; }
    if (r[3] < 0) { r[1] += r[3]; r[3] = -r[3]; }
    CHECK(image_data_pixels(ctx, out, &dst), "§4.12.5.1.16: a freshly minted ImageData answered no pixels");
    /* Step 6: the pixels outside the bitmap stay transparent black, as the new ImageData is. */
    for (y = r[1] < 0 ? -r[1] : 0; canvas_bitmap_is_backed(b) && y < r[3] && r[1] + y < b->height; y++) {
        for (x = r[0] < 0 ? -r[0] : 0; x < r[2] && r[0] + x < b->width; x++) {
            uint8_t *to = dst.rgba + ((size_t)y * (size_t)r[2] + (size_t)x) * 4;

            if (b->premultiplied != NULL)
                composite_unpremultiply(to, b->premultiplied + ((size_t)(r[1] + y) * b->width + (size_t)(r[0] + x)) * 4);
            else if (b->opaque)
                to[3] = 255;
        }
    }
    ctx2d_convert_pixels(dst.rgba, (size_t)r[2] * (size_t)r[3], own, cs);
    thread_work_charge(THREAD_WORK_CANVAS_RASTER, (uint64_t)r[2] * (uint64_t)r[3] / 4);
    return out;
}

/* getImageData(sx, sy, sw, sh, settings), whose bytes over a bitmap holding unknowns are unknowns derived from them. */
static int js_ctx2d_get_image_data(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv,
                                   JSValue cb_result, JSValue *presult, JSValue **out_cb, int *out_argc)
{
    GetImageDataState *s = state;
    JSValue st, canvas, inputs;
    CanvasBitmap b;

    (void)argc; (void)cb_result; (void)out_cb; (void)out_argc;
    st = ctx2d_state_of(ctx, hdr->this_val, NAMES[M_GET_IMAGE_DATA]);
    if (JS_IsException(st)) return JS_STEP_ABRUPT;
    canvas = JS_GetPropertyStr(ctx, st, "canvas");
    canvas_bitmap_get(ctx, canvas, &b);
    switch (hdr->stage) {
    case GID_ENTER:
        if (ctx2d_number(ctx, argv[2]) == 0 || ctx2d_number(ctx, argv[3]) == 0) {                        /* step 1 */
            JS_ThrowDOMException(ctx, "IndexSizeError", "getImageData was asked for a rectangle with a zero side");
        } else if (!b.origin_clean) {                                                                    /* step 2 */
            JS_ThrowDOMException(ctx, "SecurityError", "getImageData on a canvas whose bitmap is not origin-clean");
        }
        hdr->stage = GID_PAINT;
        break;
    case GID_PAINT:
        if (canvas_bitmap_paint_step(ctx, canvas, &s->flush)) hdr->stage = GID_READ;
        break;
    case GID_READ:
        *presult = ctx2d_read_pixels(ctx, st, &b, argv);
        inputs = canvas_bitmap_inputs(ctx, canvas);
        if (!JS_IsException(*presult) && !JS_IsUndefined(inputs)) {
            image_data_mark_unknown(ctx, *presult, inputs);
        }
        JS_FreeValue(ctx, inputs);
        JS_FreeValue(ctx, canvas);
        JS_FreeValue(ctx, st);
        return JS_IsException(*presult) ? JS_STEP_ABRUPT : JS_STEP_DONE;
    }
    JS_FreeValue(ctx, canvas);
    JS_FreeValue(ctx, st);
    return JS_HasException(ctx) ? JS_STEP_ABRUPT : JS_STEP_YIELD;
}

static const IdlStepDecl GET_IMAGE_DATA_DECL = {
    js_ctx2d_get_image_data, sizeof(GetImageDataState), get_image_data_visit, NULL,
    "HTML §4.12.5.1.16 CanvasRenderingContext2D's getImageData()", GET_IMAGE_DATA_STEPS
};

static void ctx2d_free_pixels(JSRuntime *rt, void *opaque, void *px)
{
    (void)rt; (void)opaque;
    lexbor_free(px);
}

/* putImageData, both overloads: put pixels from an ImageData onto a bitmap. The shorter one's dirty rectangle is the whole
   ImageData. */
static JSValue js_ctx2d_put_image_data(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue st = ctx2d_state_of(ctx, this_val, NAMES[magic]), canvas, prev, op, given;
    int64_t dx, dy, dirty[4], x0, y0, x1, y1, y;
    ImageDataPixels src;
    CanvasBitmap b;
    CanvasOp *o;
    uint8_t *px;
    int i;

    if (JS_IsException(st)) return JS_EXCEPTION;
    /* Steps 1 and 2. The argument is declared `any`, so its brand is tested here. An ImageData can also have no
       pixels to give because its format is float16. */
    if (!image_data_pixels(ctx, argv[0], &src)) {
        JS_FreeValue(ctx, st);
        if (!src.is_image_data)
            return JS_ThrowTypeError(ctx, "putImageData's first argument is not an ImageData");
        if (src.detached)
            return JS_ThrowDOMException(ctx, "InvalidStateError",
                                        "putImageData was given an ImageData whose data is detached");
        DFAIL("§4.12.5.1.16: putImageData was given a float16 ImageData and this bitmap is unorm8 — the "
              "next diff is the colorType road, which gives the bitmap a float16 representation to convert to");
        return JS_EXCEPTION;
    }
    dx = ctx2d_long(ctx, argv[1]);
    dy = ctx2d_long(ctx, argv[2]);
    dirty[0] = dirty[1] = 0;
    dirty[2] = src.width;
    dirty[3] = src.height;
    for (i = 0; idl_arg_given(argc, argv, 3) && i < 4; i++) dirty[i] = ctx2d_long(ctx, argv[3 + i]);

    /* Steps 3 to 8: a negative side extends the other way, and the rectangle is cut to the ImageData. */
    if (dirty[2] < 0) { dirty[0] += dirty[2]; dirty[2] = -dirty[2]; }
    if (dirty[3] < 0) { dirty[1] += dirty[3]; dirty[3] = -dirty[3]; }
    canvas = JS_GetPropertyStr(ctx, st, "canvas");
    canvas_bitmap_get(ctx, canvas, &b);
#define CTX2D_MAX(a, b) ((a) > (b) ? (a) : (b))
#define CTX2D_MIN(a, b) ((a) < (b) ? (a) : (b))
    x0 = CTX2D_MAX(CTX2D_MAX(dirty[0], 0), -dx);
    y0 = CTX2D_MAX(CTX2D_MAX(dirty[1], 0), -dy);
    x1 = CTX2D_MIN(CTX2D_MIN(dirty[0] + dirty[2], (int64_t)src.width), (int64_t)b.width - dx);
    y1 = CTX2D_MIN(CTX2D_MIN(dirty[1] + dirty[3], (int64_t)src.height), (int64_t)b.height - dy);
#undef CTX2D_MAX
#undef CTX2D_MIN
    if (x0 < x1 && y0 < y1 && canvas_bitmap_is_backed(&b)) {                                             /* step 9 */
        size_t w = (size_t)(x1 - x0), h = (size_t)(y1 - y0);

        px = lexbor_malloc(w * h * 4);
        CHECK(px != NULL, "§4.12.5.1.16: OOM copying the pixels putImageData puts");
        for (y = y0; y < y1; y++)
            memcpy(px + (size_t)(y - y0) * w * 4, src.rgba + ((size_t)y * src.width + (size_t)x0) * 4, w * 4);
        ctx2d_convert_pixels(px, w * h, image_data_color_space(argv[0]), ctx2d_int(ctx, st, "colorSpace"));
        prev = canvas_bitmap_operations(ctx, canvas);
        op = canvas_op_new(ctx, CANVAS_OP_PUT, prev, NULL, &o);
        JS_FreeValue(ctx, prev);
        o->pixels = JS_NewArrayBuffer(ctx, px, w * h * 4, ctx2d_free_pixels, NULL, false);
        CHECK(!JS_IsException(o->pixels), "§4.12.5.1.16: OOM holding the pixels putImageData puts");
        o->x = (int32_t)(dx + x0);
        o->y = (int32_t)(dy + y0);
        o->width = (int32_t)w;
        o->height = (int32_t)h;
        canvas_bitmap_record(ctx, canvas, op);
        given = image_data_inputs(ctx, argv[0]);
        for (i = 1; i < argc; i++) given = canvas_inputs_add(ctx, given, argv[i]);
        canvas_bitmap_note_inputs(ctx, canvas, given);
    }
    JS_FreeValue(ctx, canvas);
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;
}

/* HTML §8.1.7.3 "Processing model", update the rendering step 13: run the context lost steps for each context
   whose backing storage was lost. None can be: an allocation of a bitmap that fails is fatal. A bitmap this
   agent does not own, such as one on a GPU, would have its loss detected here. */
void canvas_rendering_context_2d_step_13(JSContext *ctx)
{
    (void)ctx;
}

/* ---- the declaration and the install ------------------------------------------------------------------------------ */

static bool ctx2d_style_object_is(JSContext *ctx, JSValueConst v)
{
    (void)ctx;
    return canvas_gradient_is(v) || canvas_pattern_is(v);
}

static bool ctx2d_path_2d_is(JSContext *ctx, JSValueConst v)
{
    (void)ctx;
    return path_2d_is(v);
}

static bool ctx2d_image_data_is(JSContext *ctx, JSValueConst v)
{
    (void)ctx;
    return image_data_color_space(v) >= 0;
}

static void ctx2d_declare(JSContext *ctx, int m, const IdlArgType *types, int n, IdlBody body)
{
    g_id[m] = idl_method_id(ctx, types, n, body, m);
}

void canvas_rendering_context_2d_init(JSContext *ctx)
{
    static const IdlArgType NUMBERS[6] = { IDL_UNRESTRICTED_DOUBLE, IDL_UNRESTRICTED_DOUBLE, IDL_UNRESTRICTED_DOUBLE,
                                           IDL_UNRESTRICTED_DOUBLE, IDL_UNRESTRICTED_DOUBLE, IDL_UNRESTRICTED_DOUBLE };
    static const IdlArgType DOUBLES[6] = { IDL_DOUBLE, IDL_DOUBLE, IDL_DOUBLE, IDL_DOUBLE, IDL_DOUBLE, IDL_DOUBLE };
    static const IdlArgType SET_TRANSFORM[6] = { IDL_UNRESTRICTED_DOUBLE_OR_DICT, IDL_UNRESTRICTED_DOUBLE,
                                                 IDL_UNRESTRICTED_DOUBLE, IDL_UNRESTRICTED_DOUBLE,
                                                 IDL_UNRESTRICTED_DOUBLE, IDL_UNRESTRICTED_DOUBLE };
    static const IdlArgType DASH[1] = { IDL_SEQUENCE_UNRESTRICTED_DOUBLE };
    static const IdlArgType PATH_OR_RULE[2] = { IDL_STRING_UNLESS_IFACE, IDL_DOMSTRING };
    static const IdlArgType PATH[1] = { IDL_INTERFACE };
    static const IdlArgType ROUND_RECT_ARGS[5] = { IDL_UNRESTRICTED_DOUBLE, IDL_UNRESTRICTED_DOUBLE, IDL_UNRESTRICTED_DOUBLE,
                                                   IDL_UNRESTRICTED_DOUBLE, IDL_ANY };
    /* The third position is the first overload's rule or the second's y, and a Number's string reads back as it. */
    static const IdlArgType POINT[4] = { IDL_UNRESTRICTED_DOUBLE_UNLESS_IFACE, IDL_UNRESTRICTED_DOUBLE, IDL_DOMSTRING,
                                         IDL_DOMSTRING };
    static const IdlArgType POINT_STROKE[3] = { IDL_UNRESTRICTED_DOUBLE_UNLESS_IFACE, IDL_UNRESTRICTED_DOUBLE,
                                                IDL_UNRESTRICTED_DOUBLE };
    static const IdlArgType CREATE_IMAGE_DATA[3] = { IDL_UNRESTRICTED_DOUBLE_UNLESS_IFACE, IDL_UNRESTRICTED_DOUBLE,
                                                     IDL_DICT };
    static const IdlArgType GET_IMAGE_DATA[5] = { IDL_LONG_ENFORCE, IDL_LONG_ENFORCE, IDL_LONG_ENFORCE, IDL_LONG_ENFORCE,
                                                  IDL_DICT };
    /* Named residual. Not covered: Web IDL §3.6 "Overload resolution algorithm"'s refusal of four to six arguments of
       putImageData, which match neither overload. Next diff builds: the two argument counts in the declaration. Absence
       shows as: `ctx.putImageData(img, 0, 0, 1)` throwing no TypeError. */
    static const IdlArgType PUT_IMAGE_DATA[7] = {
        IDL_ANY, IDL_LONG_ENFORCE, IDL_LONG_ENFORCE,
        IDL_LONG_ENFORCE, IDL_LONG_ENFORCE, IDL_LONG_ENFORCE, IDL_LONG_ENFORCE
    };
    static const int SET_NUMBER[] = { M_GLOBAL_ALPHA, M_SHADOW_OFFSET_X, M_SHADOW_OFFSET_Y, M_SHADOW_BLUR, M_LINE_WIDTH,
                                      M_MITER_LIMIT, M_DASH_OFFSET };
    static const int SET_KEYWORD[] = { M_COMPOSITE, M_SMOOTHING_QUALITY, M_LINE_CAP, M_LINE_JOIN, M_TEXT_ALIGN,
                                       M_TEXT_BASELINE, M_DIRECTION, M_FONT_KERNING, M_FONT_STRETCH, M_FONT_VARIANT_CAPS,
                                       M_TEXT_RENDERING };
    static const IdlArgType IMAGE[9] = { IDL_INTERFACE, IDL_UNRESTRICTED_DOUBLE, IDL_UNRESTRICTED_DOUBLE,
                                         IDL_UNRESTRICTED_DOUBLE, IDL_UNRESTRICTED_DOUBLE, IDL_UNRESTRICTED_DOUBLE,
                                         IDL_UNRESTRICTED_DOUBLE, IDL_UNRESTRICTED_DOUBLE, IDL_UNRESTRICTED_DOUBLE };
    static const IdlArgType PATTERN[2] = { IDL_INTERFACE, IDL_DOMSTRING_NULLABLE };
    static const int SET_TEXT[] = { M_FONT, M_LANG, M_LETTER_SPACING, M_WORD_SPACING, M_FILTER };
    static const IdlArgType TEXT[4] = { IDL_DOMSTRING, IDL_UNRESTRICTED_DOUBLE, IDL_UNRESTRICTED_DOUBLE,
                                        IDL_UNRESTRICTED_DOUBLE };
    static const int STATE[] = { M_GET_CONTEXT_ATTRIBUTES, M_SAVE, M_RESTORE, M_RESET, M_IS_CONTEXT_LOST, M_GET_TRANSFORM,
                                 M_BEGIN_PATH, M_GET_LINE_DASH };
    JSClassDef def = { "CanvasRenderingContext2D", NULL, NULL };
    size_t i;
    int k, opt;

    DCHECK(g_class == 0, "canvas_rendering_context_2d_init ran twice — §4.12.5.1 is declared once per AGENT");
    JS_NewClassID(JS_GetRuntime(ctx), &g_class);
    JS_NewClass(JS_GetRuntime(ctx), g_class, &def);
    canvas_state_init(ctx);
    canvas_op_init(ctx);
    canvas_gradient_init(ctx);
    canvas_pattern_init(ctx);
    text_metrics_init(ctx);

    for (k = 0; k < M_COUNT; k++) g_id[k] = -1;
    for (i = 0; i < sizeof SET_NUMBER / sizeof SET_NUMBER[0]; i++)
        g_id[SET_NUMBER[i]] = idl_setter_id(ctx, IDL_UNRESTRICTED_DOUBLE, false, js_ctx2d_set_number, SET_NUMBER[i]);
    for (i = 0; i < sizeof SET_KEYWORD / sizeof SET_KEYWORD[0]; i++)
        g_id[SET_KEYWORD[i]] = idl_setter_id(ctx, IDL_DOMSTRING, false, js_ctx2d_set_keyword, SET_KEYWORD[i]);
    for (i = 0; i < sizeof SET_TEXT / sizeof SET_TEXT[0]; i++)
        g_id[SET_TEXT[i]] = idl_setter_id_step(ctx, IDL_DOMSTRING, false, &SET_TEXT_DECL, SET_TEXT[i]);
    g_id[M_SMOOTHING] = idl_setter_id(ctx, IDL_BOOLEAN, false, js_ctx2d_set_smoothing, M_SMOOTHING);
    g_id[M_SHADOW_COLOR] = idl_setter_id(ctx, IDL_DOMSTRING, false, js_ctx2d_set_color, M_SHADOW_COLOR);
    g_id[M_STROKE_STYLE] = idl_setter_id(ctx, IDL_STRING_UNLESS_IFACE, false, js_ctx2d_set_color, M_STROKE_STYLE);
    idl_arg_iface(0, ctx2d_style_object_is, "(CanvasGradient or CanvasPattern)");
    g_id[M_FILL_STYLE] = idl_setter_id(ctx, IDL_STRING_UNLESS_IFACE, false, js_ctx2d_set_color, M_FILL_STYLE);
    idl_arg_iface(0, ctx2d_style_object_is, "(CanvasGradient or CanvasPattern)");

    for (i = 0; i < sizeof STATE / sizeof STATE[0]; i++) ctx2d_declare(ctx, STATE[i], NULL, 0, js_ctx2d_state_member);
    ctx2d_declare(ctx, M_SET_LINE_DASH, DASH, 1, js_ctx2d_state_member);
    ctx2d_declare(ctx, M_SCALE, NUMBERS, 2, js_ctx2d_transform);
    ctx2d_declare(ctx, M_ROTATE, NUMBERS, 1, js_ctx2d_transform);
    ctx2d_declare(ctx, M_TRANSLATE, NUMBERS, 2, js_ctx2d_transform);
    ctx2d_declare(ctx, M_TRANSFORM, NUMBERS, 6, js_ctx2d_transform);
    ctx2d_declare(ctx, M_RESET_TRANSFORM, NULL, 0, js_ctx2d_transform);
    g_id[M_SET_TRANSFORM] = idl_method_id_dict(ctx, SET_TRANSFORM, 6, DOM_MATRIX_INIT_DECL.members, DOM_MATRIX_INIT_DECL.n,
                                               js_ctx2d_transform, M_SET_TRANSFORM);
    idl_optional_from(0);
    idl_overload_split_optional_from(6);
    ctx2d_declare(ctx, M_LINEAR_GRADIENT, DOUBLES, 4, js_ctx2d_create_gradient);
    ctx2d_declare(ctx, M_RADIAL_GRADIENT, DOUBLES, 6, js_ctx2d_create_gradient);
    ctx2d_declare(ctx, M_CONIC_GRADIENT, DOUBLES, 3, js_ctx2d_create_gradient);
    ctx2d_declare(ctx, M_CLEAR_RECT, NUMBERS, 4, js_ctx2d_rect);
    ctx2d_declare(ctx, M_FILL_RECT, NUMBERS, 4, js_ctx2d_rect);
    ctx2d_declare(ctx, M_STROKE_RECT, NUMBERS, 4, js_ctx2d_rect);
    ctx2d_declare(ctx, M_FILL, PATH_OR_RULE, 2, js_ctx2d_draw_path);
    idl_arg_iface(0, ctx2d_path_2d_is, "Path2D");
    idl_optional_from(0);
    ctx2d_declare(ctx, M_CLIP, PATH_OR_RULE, 2, js_ctx2d_draw_path);
    idl_arg_iface(0, ctx2d_path_2d_is, "Path2D");
    idl_optional_from(0);
    ctx2d_declare(ctx, M_STROKE, PATH, 1, js_ctx2d_draw_path);
    idl_arg_iface(0, ctx2d_path_2d_is, "Path2D");
    idl_optional_from(0);
    g_id[M_DRAW_IMAGE] = idl_method_id_step(ctx, IMAGE, 9, NULL, 0, &IMAGE_DECL, M_DRAW_IMAGE);
    idl_arg_iface(0, canvas_image_source_is, "CanvasImageSource");
    idl_optional_from(3);
    g_id[M_CREATE_PATTERN] = idl_method_id_step(ctx, PATTERN, 2, NULL, 0, &IMAGE_DECL, M_CREATE_PATTERN);
    idl_arg_iface(0, canvas_image_source_is, "CanvasImageSource");
    g_id[M_FILL_TEXT] = idl_method_id_step(ctx, TEXT, 4, NULL, 0, &DRAW_TEXT_DECL, M_FILL_TEXT);
    idl_optional_from(3);
    g_id[M_STROKE_TEXT] = idl_method_id_step(ctx, TEXT, 4, NULL, 0, &DRAW_TEXT_DECL, M_STROKE_TEXT);
    idl_optional_from(3);
    g_id[M_MEASURE_TEXT] = idl_method_id_step(ctx, TEXT, 1, NULL, 0, &DRAW_TEXT_DECL, M_MEASURE_TEXT);
    ctx2d_declare(ctx, M_IS_POINT_IN_PATH, POINT, 4, js_ctx2d_is_point);
    idl_arg_iface(0, ctx2d_path_2d_is, "Path2D");
    idl_optional_from(2);
    ctx2d_declare(ctx, M_IS_POINT_IN_STROKE, POINT_STROKE, 3, js_ctx2d_is_point);
    idl_arg_iface(0, ctx2d_path_2d_is, "Path2D");
    idl_optional_from(2);
    g_id[M_CREATE_IMAGE_DATA] = idl_method_id_dict(ctx, CREATE_IMAGE_DATA, 3, IMAGE_DATA_SETTINGS, IMAGE_DATA_SETTINGS_N,
                                                   js_ctx2d_create_image_data, M_CREATE_IMAGE_DATA);
    idl_arg_iface(0, ctx2d_image_data_is, "ImageData");
    idl_optional_from(1);
    g_id[M_GET_IMAGE_DATA] = idl_method_id_step(ctx, GET_IMAGE_DATA, 5, IMAGE_DATA_SETTINGS, IMAGE_DATA_SETTINGS_N,
                                                &GET_IMAGE_DATA_DECL, M_GET_IMAGE_DATA);
    idl_optional_from(4);
    ctx2d_declare(ctx, M_PUT_IMAGE_DATA, PUT_IMAGE_DATA, 7, js_ctx2d_put_image_data);
    idl_optional_from(3);
    for (k = 0; k < CANVAS_PATH_M_COUNT; k++) {
        g_id_path[k] = idl_method_id(ctx, canvas_path_member_types(k), CANVAS_PATH_M_ARGC[k], js_ctx2d_path_member, k);
        opt = canvas_path_member_optional_from(k);
        if (opt >= 0) idl_optional_from(opt);
    }
    g_id_round_rect = idl_method_id_step(ctx, ROUND_RECT_ARGS, 5, NULL, 0, &ROUND_RECT_DECL, 0);
    idl_optional_from(4);

    g_state_key = JS_NewPrivateSymbol(ctx, "canvasRenderingContext2DState");
    CHECK(!JS_IsException(g_state_key), "§4.12.5.1: the 2D context state slot key allocation failed");
    g_atom_state = JS_ValueToAtom(ctx, g_state_key);
    CHECK(g_atom_state != JS_ATOM_NULL, "§4.12.5.1: the 2D context state slot key could not be interned");

    /* The name is that of core/platform.c's row, which platform_check_agent_state matches by string, and not
       this file's. */
    agent_state_class("canvas_ctx2d", &g_class,
                      "§4.12.5.1's CanvasRenderingContext2D class, and the declaration latch");
    realm_declare_intrinsic(canvas_rendering_context_2d_install_realm);
}

/* This realm's CanvasRenderingContext2D.prototype and interface object (Web IDL §3.7.1 "Interface object",
   §3.7.3 "Interface prototype object"), CanvasGradient's, CanvasPattern's and TextMetrics'. The interface has no constructor.

   A missing method is a TypeError in the page, but an assignment to a missing attribute makes an ordinary property and
   says nothing, so an attribute is installed no later than the painting members that read it. */
void canvas_rendering_context_2d_install_realm(JSContext *ctx)
{
    JSValue proto, prev, global;

    DCHECK(g_class != 0, "a realm asked for CanvasRenderingContext2D.prototype before it was declared");
    prev = JS_GetClassProto(ctx, g_class);
    DCHECK(JS_IsNull(prev), "canvas_rendering_context_2d_install_realm ran twice in one realm");
    JS_FreeValue(ctx, prev);
    canvas_gradient_install_realm(ctx);
    canvas_pattern_install_realm(ctx);
    text_metrics_install_realm(ctx);

    proto = JS_NewObject(ctx);
    CHECK(!JS_IsException(proto), "CanvasRenderingContext2D.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "CanvasRenderingContext2D");

    /* In the IDL's order: the interface's own member, then those of each mixin (Web IDL §3.7.3). The names are literals
       because engine/idlgen.mjs reads an install's name from the source. */
    idl_install_accessor(ctx, proto, "canvas", js_ctx2d_get, M_CANVAS, -1);
    idl_install_method(ctx, proto, "getContextAttributes", g_id[M_GET_CONTEXT_ATTRIBUTES]);
    idl_install_method(ctx, proto, "save", g_id[M_SAVE]);
    idl_install_method(ctx, proto, "restore", g_id[M_RESTORE]);
    idl_install_method(ctx, proto, "reset", g_id[M_RESET]);
    idl_install_method(ctx, proto, "isContextLost", g_id[M_IS_CONTEXT_LOST]);
    idl_install_method(ctx, proto, "scale", g_id[M_SCALE]);
    idl_install_method(ctx, proto, "rotate", g_id[M_ROTATE]);
    idl_install_method(ctx, proto, "translate", g_id[M_TRANSLATE]);
    idl_install_method(ctx, proto, "transform", g_id[M_TRANSFORM]);
    idl_install_method(ctx, proto, "getTransform", g_id[M_GET_TRANSFORM]);
    idl_install_method(ctx, proto, "setTransform", g_id[M_SET_TRANSFORM]);
    idl_install_method(ctx, proto, "resetTransform", g_id[M_RESET_TRANSFORM]);
    idl_install_accessor(ctx, proto, "globalAlpha", js_ctx2d_get, M_GLOBAL_ALPHA, g_id[M_GLOBAL_ALPHA]);
    idl_install_accessor(ctx, proto, "globalCompositeOperation", js_ctx2d_get, M_COMPOSITE, g_id[M_COMPOSITE]);
    idl_install_accessor(ctx, proto, "imageSmoothingEnabled", js_ctx2d_get, M_SMOOTHING, g_id[M_SMOOTHING]);
    idl_install_accessor(ctx, proto, "imageSmoothingQuality", js_ctx2d_get, M_SMOOTHING_QUALITY, g_id[M_SMOOTHING_QUALITY]);
    idl_install_accessor(ctx, proto, "strokeStyle", js_ctx2d_get, M_STROKE_STYLE, g_id[M_STROKE_STYLE]);
    idl_install_accessor(ctx, proto, "fillStyle", js_ctx2d_get, M_FILL_STYLE, g_id[M_FILL_STYLE]);
    idl_install_method(ctx, proto, "createLinearGradient", g_id[M_LINEAR_GRADIENT]);
    idl_install_method(ctx, proto, "createRadialGradient", g_id[M_RADIAL_GRADIENT]);
    idl_install_method(ctx, proto, "createConicGradient", g_id[M_CONIC_GRADIENT]);
    idl_install_method(ctx, proto, "createPattern", g_id[M_CREATE_PATTERN]);
    idl_install_accessor(ctx, proto, "shadowOffsetX", js_ctx2d_get, M_SHADOW_OFFSET_X, g_id[M_SHADOW_OFFSET_X]);
    idl_install_accessor(ctx, proto, "shadowOffsetY", js_ctx2d_get, M_SHADOW_OFFSET_Y, g_id[M_SHADOW_OFFSET_Y]);
    idl_install_accessor(ctx, proto, "shadowBlur", js_ctx2d_get, M_SHADOW_BLUR, g_id[M_SHADOW_BLUR]);
    idl_install_accessor(ctx, proto, "shadowColor", js_ctx2d_get, M_SHADOW_COLOR, g_id[M_SHADOW_COLOR]);
    idl_install_method(ctx, proto, "clearRect", g_id[M_CLEAR_RECT]);
    idl_install_method(ctx, proto, "fillRect", g_id[M_FILL_RECT]);
    idl_install_method(ctx, proto, "strokeRect", g_id[M_STROKE_RECT]);
    idl_install_method(ctx, proto, "beginPath", g_id[M_BEGIN_PATH]);
    idl_install_method(ctx, proto, "fill", g_id[M_FILL]);
    idl_install_method(ctx, proto, "stroke", g_id[M_STROKE]);
    idl_install_method(ctx, proto, "clip", g_id[M_CLIP]);
    idl_install_method(ctx, proto, "isPointInPath", g_id[M_IS_POINT_IN_PATH]);
    idl_install_method(ctx, proto, "isPointInStroke", g_id[M_IS_POINT_IN_STROKE]);
    idl_install_method(ctx, proto, "fillText", g_id[M_FILL_TEXT]);
    idl_install_method(ctx, proto, "strokeText", g_id[M_STROKE_TEXT]);
    idl_install_method(ctx, proto, "measureText", g_id[M_MEASURE_TEXT]);
    idl_install_method(ctx, proto, "drawImage", g_id[M_DRAW_IMAGE]);
    idl_install_method(ctx, proto, "createImageData", g_id[M_CREATE_IMAGE_DATA]);
    idl_install_method(ctx, proto, "getImageData", g_id[M_GET_IMAGE_DATA]);
    idl_install_method(ctx, proto, "putImageData", g_id[M_PUT_IMAGE_DATA]);
    idl_install_accessor(ctx, proto, "lineWidth", js_ctx2d_get, M_LINE_WIDTH, g_id[M_LINE_WIDTH]);
    idl_install_accessor(ctx, proto, "lineCap", js_ctx2d_get, M_LINE_CAP, g_id[M_LINE_CAP]);
    idl_install_accessor(ctx, proto, "lineJoin", js_ctx2d_get, M_LINE_JOIN, g_id[M_LINE_JOIN]);
    idl_install_accessor(ctx, proto, "miterLimit", js_ctx2d_get, M_MITER_LIMIT, g_id[M_MITER_LIMIT]);
    idl_install_method(ctx, proto, "setLineDash", g_id[M_SET_LINE_DASH]);
    idl_install_method(ctx, proto, "getLineDash", g_id[M_GET_LINE_DASH]);
    idl_install_accessor(ctx, proto, "lineDashOffset", js_ctx2d_get, M_DASH_OFFSET, g_id[M_DASH_OFFSET]);
    idl_install_accessor(ctx, proto, "lang", js_ctx2d_get, M_LANG, g_id[M_LANG]);
    idl_install_accessor(ctx, proto, "font", js_ctx2d_get, M_FONT, g_id[M_FONT]);
    idl_install_accessor(ctx, proto, "textAlign", js_ctx2d_get, M_TEXT_ALIGN, g_id[M_TEXT_ALIGN]);
    idl_install_accessor(ctx, proto, "textBaseline", js_ctx2d_get, M_TEXT_BASELINE, g_id[M_TEXT_BASELINE]);
    idl_install_accessor(ctx, proto, "direction", js_ctx2d_get, M_DIRECTION, g_id[M_DIRECTION]);
    idl_install_accessor(ctx, proto, "letterSpacing", js_ctx2d_get, M_LETTER_SPACING, g_id[M_LETTER_SPACING]);
    idl_install_accessor(ctx, proto, "fontKerning", js_ctx2d_get, M_FONT_KERNING, g_id[M_FONT_KERNING]);
    idl_install_accessor(ctx, proto, "fontStretch", js_ctx2d_get, M_FONT_STRETCH, g_id[M_FONT_STRETCH]);
    idl_install_accessor(ctx, proto, "fontVariantCaps", js_ctx2d_get, M_FONT_VARIANT_CAPS, g_id[M_FONT_VARIANT_CAPS]);
    idl_install_accessor(ctx, proto, "textRendering", js_ctx2d_get, M_TEXT_RENDERING, g_id[M_TEXT_RENDERING]);
    idl_install_accessor(ctx, proto, "wordSpacing", js_ctx2d_get, M_WORD_SPACING, g_id[M_WORD_SPACING]);
    idl_install_accessor(ctx, proto, "filter", js_ctx2d_get, M_FILTER, g_id[M_FILTER]);
    idl_install_method(ctx, proto, "closePath", g_id_path[CANVAS_PATH_M_CLOSE_PATH]);
    idl_install_method(ctx, proto, "moveTo", g_id_path[CANVAS_PATH_M_MOVE_TO]);
    idl_install_method(ctx, proto, "lineTo", g_id_path[CANVAS_PATH_M_LINE_TO]);
    idl_install_method(ctx, proto, "quadraticCurveTo", g_id_path[CANVAS_PATH_M_QUADRATIC_CURVE_TO]);
    idl_install_method(ctx, proto, "bezierCurveTo", g_id_path[CANVAS_PATH_M_BEZIER_CURVE_TO]);
    idl_install_method(ctx, proto, "arcTo", g_id_path[CANVAS_PATH_M_ARC_TO]);
    idl_install_method(ctx, proto, "rect", g_id_path[CANVAS_PATH_M_RECT]);
    idl_install_method(ctx, proto, "arc", g_id_path[CANVAS_PATH_M_ARC]);
    idl_install_method(ctx, proto, "ellipse", g_id_path[CANVAS_PATH_M_ELLIPSE]);
    idl_install_method(ctx, proto, "roundRect", g_id_round_rect);
    _Static_assert(CANVAS_PATH_M_COUNT == 9, "the CanvasPath mixin's members and this includer's installs differ");

    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "CanvasRenderingContext2D",
                                         idl_interface_object(ctx, "CanvasRenderingContext2D", proto));
    JS_FreeValue(ctx, global);
    JS_SetClassProto(ctx, g_class, proto);      /* the realm owns it from here */
}

void canvas_rendering_context_2d_free(JSRuntime *rt)
{
    int i;

    /* The slot's key is the agent's. */
    if (g_atom_state != JS_ATOM_NULL) JS_FreeAtomRT(rt, g_atom_state);
    g_atom_state = JS_ATOM_NULL;
    JS_FreeValueRT(rt, g_state_key);
    g_state_key = JS_UNDEFINED;
    canvas_gradient_free(rt);
    canvas_pattern_free(rt);
    text_metrics_free();
    canvas_op_free();
    canvas_state_free();
    g_class = 0;
    for (i = 0; i < M_COUNT; i++) g_id[i] = -1;
    for (i = 0; i < CANVAS_PATH_M_COUNT; i++) g_id_path[i] = -1;
    g_id_round_rect = -1;
}
