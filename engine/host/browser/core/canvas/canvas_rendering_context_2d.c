/* HTML §4.12.5.1 "The 2D rendering context": the CanvasRenderingContext2D interface, its creation from
   `getContext("2d")`, its drawing state, the current default path and §4.12.5.1.16 "Pixel manipulation".

   No member that paints is installed. The residuals at canvas_rendering_context_2d_install_realm say which
   members are missing and what decides the order they can be added in. */
#include <math.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/canvas/canvas_path.h"
#include "core/canvas/canvas_path_members.h"
#include "core/canvas/canvas_rendering_context_2d.h"
#include "core/canvas/image_data.h"
#include "core/css/css_color.h"
#include "core/html/html_canvas_element.h"
#include "core/idl_args.h"
#include "core/idl_slots.h"
#include "core/realm.h"

/* Declared once per agent. */
static JSClassID g_class;
static int g_id_attrs = -1, g_id_lost = -1, g_id_reset = -1,
           g_id_save = -1, g_id_restore = -1, g_id_set_alpha = -1,
           g_id_set_fill_style = -1,
           g_id_set_shadow_offset_x = -1, g_id_set_shadow_offset_y = -1,
           g_id_set_shadow_blur = -1, g_id_set_shadow_color = -1,
           g_id_get_image_data = -1, g_id_put_image_data = -1,
           g_id_begin_path = -1;
/* The CanvasPath members, indexed by core/canvas/canvas_path.h's magic. */
static int g_id_path[CANVAS_PATH_M_COUNT];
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

/* A context's state is a record in a private slot, whose properties a flow's writes are captured from like any
   other. The class is only the brand and holds no opaque. Owned. */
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

static bool ctx2d_bool(JSContext *ctx, JSValueConst st, const char *name)
{
    JSValue v = JS_GetPropertyStr(ctx, st, name);
    bool out;

    DCHECK(JS_IsBool(v), "a 2D context state field this component alone writes is not a Boolean");
    out = JS_ToBool(ctx, v);
    JS_FreeValue(ctx, v);
    return out;
}

static double ctx2d_double(JSContext *ctx, JSValueConst st, const char *name)
{
    JSValue v = JS_GetPropertyStr(ctx, st, name);
    double out = 0.0;

    DCHECK(JS_IsNumber(v), "a 2D context state field this component alone writes is not a Number");
    JS_ToFloat64(ctx, &out, v);
    JS_FreeValue(ctx, v);
    return out;
}

/* §4.12.5.1.3 "The canvas state".

   A field is drawing state exactly when it is in the drawing record. `save` copies the whole record, so a
   member added to it is saved without an edit there. What §4.12.5.1.3 excludes, the bitmap and the current
   default path, and the settings of §4.12.5.1.2, are on the context's own record. */

/* A drawing-state colour as six primitive fields, because ctx2d_drawing_copy copies one level deep. The colour's
   string would lose precision: a serialized alpha is rounded. The names are a table so that no site composes one. */

typedef struct {
    const char *space, *r, *g, *b, *alpha, *missing;
} Ctx2dColorFields;

/* §4.12.5.1.10 "Fill and stroke styles": the fill style. */
static const Ctx2dColorFields CTX2D_FILL_STYLE = {
    "fillStyleSpace", "fillStyleR", "fillStyleG", "fillStyleB", "fillStyleAlpha", "fillStyleMissing"
};

/* §4.12.5.1.19 "Shadows": the shadow color. */
static const Ctx2dColorFields CTX2D_SHADOW_COLOR = {
    "shadowColorSpace", "shadowColorR", "shadowColorG", "shadowColorB",
    "shadowColorAlpha", "shadowColorMissing"
};

/* Stores a colour, and quantizes an sRGB one to the bitmap's eight bits per component. CSS Color 4 §16.2.1
   "HTML-compatible serialization of sRGB values" writes the `#rrggbb` form only for components held as such
   integers. A colour of another space keeps its digits and is written by §16.5 "Serializing values of the
   color() function". */
static void ctx2d_color_store(JSContext *ctx, JSValueConst d, const Ctx2dColorFields *f, CssColor *c)
{
    if (c->space == CSS_COLOR_SPACE_SRGB) css_color_quantize_8bit(c);
    JS_SetPropertyStr(ctx, d, f->space,   JS_NewInt32(ctx, (int)c->space));
    JS_SetPropertyStr(ctx, d, f->r,       JS_NewFloat64(ctx, c->c[0]));
    JS_SetPropertyStr(ctx, d, f->g,       JS_NewFloat64(ctx, c->c[1]));
    JS_SetPropertyStr(ctx, d, f->b,       JS_NewFloat64(ctx, c->c[2]));
    JS_SetPropertyStr(ctx, d, f->alpha,   JS_NewFloat64(ctx, c->a));
    JS_SetPropertyStr(ctx, d, f->missing, JS_NewInt32(ctx, (int)c->missing));
}

/* Reads what ctx2d_color_store wrote. */
static void ctx2d_color_load(JSContext *ctx, JSValueConst d, const Ctx2dColorFields *f, CssColor *out)
{
    int space = ctx2d_int(ctx, d, f->space);

    DCHECKF(space >= 0 && space < (int)CSS_COLOR_SPACE__COUNT,
            "a drawing-state colour carries the colour space index %d, and `ctx2d_color_store` is the only "
            "thing that writes one", space);
    out->space   = (CssColorSpace)space;
    out->c[0]    = ctx2d_double(ctx, d, f->r);
    out->c[1]    = ctx2d_double(ctx, d, f->g);
    out->c[2]    = ctx2d_double(ctx, d, f->b);
    out->a       = ctx2d_double(ctx, d, f->alpha);
    out->missing = (unsigned)ctx2d_int(ctx, d, f->missing);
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

/* A drawing state with every member at its initial value. Owned. */
static JSValue ctx2d_drawing_new(JSContext *ctx)
{
    /* §4.12.5.1.10: the result of parsing this string. */
    static const char INITIAL_STYLE[] = "#000000";
    /* §4.12.5.1.19: transparent black, which is the `transparent` keyword (CSS Color 4 §6.3 "The transparent
       keyword"). */
    static const char INITIAL_SHADOW_COLOR[] = "transparent";
    JSValue d = idl_slots_new(ctx);
    CssColor black, clear;

    if (JS_IsException(d)) return d;
    /* §4.12.5.1.17 "Compositing". */
    JS_SetPropertyStr(ctx, d, "globalAlpha", JS_NewFloat64(ctx, 1.0));
    CHECK(css_color_parse(INITIAL_STYLE, sizeof INITIAL_STYLE - 1, &black),
          "§4.12.5.1.10: the initial fill style's own string did not parse as a CSS color");
    ctx2d_color_store(ctx, d, &CTX2D_FILL_STYLE, &black);

    /* §4.12.5.1.19. The names are ctx2d_shadow_number_field's. */
    JS_SetPropertyStr(ctx, d, "shadowOffsetX", JS_NewFloat64(ctx, 0.0));
    JS_SetPropertyStr(ctx, d, "shadowOffsetY", JS_NewFloat64(ctx, 0.0));
    JS_SetPropertyStr(ctx, d, "shadowBlur",    JS_NewFloat64(ctx, 0.0));
    CHECK(css_color_parse(INITIAL_SHADOW_COLOR, sizeof INITIAL_SHADOW_COLOR - 1, &clear),
          "§4.12.5.1.19: the initial shadow color's own string did not parse as a CSS color");
    ctx2d_color_store(ctx, d, &CTX2D_SHADOW_COLOR, &clear);
    return d;
}

/* The current drawing state, which exists from the creation on. Owned. */
static JSValue ctx2d_drawing(JSContext *ctx, JSValueConst st)
{
    JSValue d = JS_GetPropertyStr(ctx, st, "drawing");

    CHECK(JS_IsObject(d), "§4.12.5.1.3: a CanvasRenderingContext2D carries no drawing state");
    return d;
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

/* §4.12.5.1.3's copy of a drawing state, whatever members it holds. The copy is one level deep, so an object
   member would be shared between the two states, and the assert says to give it a copy of its own. */
static JSValue ctx2d_drawing_copy(JSContext *ctx, JSValueConst src)
{
    JSPropertyEnum *tab = NULL;
    uint32_t n = 0, i;
    JSValue dst = idl_slots_new(ctx);

    if (JS_IsException(dst)) return dst;
    /* The record has no prototype and no accessors, so only an allocation can fail. */
    CHECK(JS_GetOwnPropertyNames(ctx, &tab, &n, src, JS_GPN_STRING_MASK) == 0,
          "§4.12.5.1.3: a 2D context's drawing state could not be enumerated to be copied");
    for (i = 0; i < n; i++) {
        JSValue v = JS_GetProperty(ctx, src, tab[i].atom);

        CHECK(!JS_IsException(v), "§4.12.5.1.3: a member of a 2D context's drawing state could not be read "
                                  "back — the record is engine-built data properties with a null prototype");
        DCHECK(!JS_IsObject(v),
               "§4.12.5.1.3's drawing state gained a member that is an OBJECT, and `save()` copies this record "
               "exactly one property deep — the copy would ALIAS it, so a mutation made after a save() would "
               "be visible through the restore() that exists to undo it. Build the per-member copy that member "
               "needs before putting one here: the current dash list is a sequence<unrestricted double> and "
               "the current transformation matrix is six numbers, so each is a copy of its elements");
        CHECK(JS_DefinePropertyValue(ctx, dst, tab[i].atom, v, JS_PROP_C_W_E) >= 0,
              "§4.12.5.1.3: a member of a 2D context's drawing state could not be written to its copy");
    }
    JS_FreePropertyEnum(ctx, tab, n);
    return dst;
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
    JSValue canvas = JS_GetPropertyStr(ctx, st, "canvas");
    JSValue stack, drawing;

    /* Step 1. A context whose alpha is false clears to opaque black (§4.12.5.1.2 "The canvas settings"). */
    canvas_bitmap_clear(ctx, canvas, !ctx2d_bool(ctx, st, "alpha"));

    /* Step 2. */
    ctx2d_empty_default_path(ctx, st);

    /* Step 3. */
    stack = ctx2d_stack(ctx, st);
    CHECK(JS_SetPropertyStr(ctx, stack, "length", JS_NewUint32(ctx, 0)) >= 0,
          "§4.12.5.1.3 step 3: a 2D context's drawing state stack could not be cleared");
    JS_FreeValue(ctx, stack);

    /* Step 4. */
    drawing = ctx2d_drawing_new(ctx);
    CHECK(!JS_IsException(drawing), "§4.12.5.1.3 step 4: OOM resetting a 2D context's drawing state");
    JS_SetPropertyStr(ctx, st, "drawing", drawing);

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

/* §4.12.5 "The canvas element", the 2D context creation algorithm, steps 2 to 7. `settings` is step 1's dictionary. */
static JSValue ctx2d_create_from_settings(JSContext *ctx, JSValueConst target, JSValueConst settings)
{
    JSValue proto, self, st, path, drawing, stack;

    DCHECK(g_class != 0, "a 2D context was minted before §4.12.5.1 was declared");

    /* Step 2, with the calling realm's prototype. */
    proto = JS_GetClassProto(ctx, g_class);
    self = JS_NewObjectProtoClass(ctx, proto, g_class);
    JS_FreeValue(ctx, proto);
    if (JS_IsException(self)) return self;

    st = idl_slots_new(ctx);
    if (JS_IsException(st)) { JS_FreeValue(ctx, self); return JS_EXCEPTION; }

    /* Step 3. */
    JS_SetPropertyStr(ctx, st, "canvas", JS_DupValue(ctx, target));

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

    /* Always false (canvas_rendering_context_2d_step_13). */
    JS_SetPropertyStr(ctx, st, "contextLost", JS_FALSE);

    /* §4.12.5.1.6 "Building paths": zero subpaths. */
    path = canvas_path_new(ctx);
    if (JS_IsException(path)) { JS_FreeValue(ctx, st); JS_FreeValue(ctx, self); return JS_EXCEPTION; }
    JS_SetPropertyStr(ctx, st, "path", path);

    /* Both exist before step 5's reset, which replaces one and empties the other. */
    drawing = ctx2d_drawing_new(ctx);
    if (JS_IsException(drawing)) { JS_FreeValue(ctx, st); JS_FreeValue(ctx, self); return JS_EXCEPTION; }
    JS_SetPropertyStr(ctx, st, "drawing", drawing);
    stack = JS_NewArray(ctx);
    if (JS_IsException(stack)) { JS_FreeValue(ctx, st); JS_FreeValue(ctx, self); return JS_EXCEPTION; }
    JS_SetPropertyStr(ctx, st, "stack", stack);

    JS_DefinePropertyValue(ctx, self, g_atom_state, st, JS_PROP_CONFIGURABLE | JS_PROP_WRITABLE);


    /* Step 4: the context reaches the bitmap through its canvas, so the two share it.

       Step 5, set bitmap dimensions: the reset comes first and clears the old bitmap, and the resize then
       allocates the new one. */
    ctx2d_reset_to_default(ctx, st);                                              /* set bitmap dimensions step 1 */
    {
        /* The size is that of the content attributes now, not the current bitmap's. */
        if (canvas_bitmap_set_dimensions_from_attributes(ctx, target) < 0) {      /* steps 2 to 5 */
            JS_FreeValue(ctx, self);
            return JS_EXCEPTION;
        }
        /* The new bitmap is transparent black, and a context whose alpha is false starts opaque (§4.12.5.1.2). */
        if (!ctx2d_bool(ctx, st, "alpha")) canvas_bitmap_clear(ctx, target, true);
    }

    /* Step 7. */
    return self;
}

/* The 2D context creation algorithm, whose step 1 was the conversion of `getContext`'s argument. */
JSValue canvas_rendering_context_2d_create(JSContext *ctx, JSValueConst target, JSValueConst settings)
{
    DCHECK(canvas_element_is(target), "the 2D context creation algorithm was given a target that is not a "
                                      "canvas element");
    return ctx2d_create_from_settings(ctx, target, settings);
}

/* The attribute getters' magic. */

enum { M_CANVAS = 0, M_ATTRS, M_LOST, M_GLOBAL_ALPHA, M_FILL_STYLE,
       M_SHADOW_OFFSET_X, M_SHADOW_OFFSET_Y, M_SHADOW_BLUR, M_SHADOW_COLOR };

/* The drawing-state field of a shadow number, which has its attribute's name. */
static const char *ctx2d_shadow_number_field(int magic)
{
    switch (magic) {
    case M_SHADOW_OFFSET_X: return "shadowOffsetX";
    case M_SHADOW_OFFSET_Y: return "shadowOffsetY";
    case M_SHADOW_BLUR:     return "shadowBlur";
    default: break;
    }
    DFAIL("§4.12.5.1.19: a shadow number was asked for by a magic its own member list does not hold");
    return "shadowBlur";
}

static JSValue js_ctx2d_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    JSValue st, d, out;
    CssColor fill, shadow;

    switch (magic) {
    case M_CANVAS:
        st = ctx2d_state_of(ctx, this_val, "canvas");
        if (JS_IsException(st)) return JS_EXCEPTION;
        out = JS_GetPropertyStr(ctx, st, "canvas");   /* step 3's back-reference */
        JS_FreeValue(ctx, st);
        return out;
    case M_GLOBAL_ALPHA:
        st = ctx2d_state_of(ctx, this_val, "globalAlpha");
        if (JS_IsException(st)) return JS_EXCEPTION;
        d = ctx2d_drawing(ctx, st);
        out = JS_GetPropertyStr(ctx, d, "globalAlpha");
        JS_FreeValue(ctx, d);
        JS_FreeValue(ctx, st);
        return out;
    case M_FILL_STYLE:
        /* §4.12.5.1.10. The fill style is always a colour here, so the getter's second step is not reached. */
        st = ctx2d_state_of(ctx, this_val, "fillStyle");
        if (JS_IsException(st)) return JS_EXCEPTION;
        d = ctx2d_drawing(ctx, st);
        ctx2d_color_load(ctx, d, &CTX2D_FILL_STYLE, &fill);
        out = ctx2d_color_serialize(ctx, &fill);
        JS_FreeValue(ctx, d);
        JS_FreeValue(ctx, st);
        return out;
    case M_SHADOW_OFFSET_X:
    case M_SHADOW_OFFSET_Y:
    case M_SHADOW_BLUR: {
        const char *field = ctx2d_shadow_number_field(magic);

        st = ctx2d_state_of(ctx, this_val, field);
        if (JS_IsException(st)) return JS_EXCEPTION;
        d = ctx2d_drawing(ctx, st);
        /* Through ctx2d_double, whose assert catches a field name that nothing initialized. */
        out = JS_NewFloat64(ctx, ctx2d_double(ctx, d, field));
        JS_FreeValue(ctx, d);
        JS_FreeValue(ctx, st);
        return out;
    }
    case M_SHADOW_COLOR:
        /* §4.12.5.1.19. The initial transparent black reads as `rgba(0, 0, 0, 0)`. */
        st = ctx2d_state_of(ctx, this_val, "shadowColor");
        if (JS_IsException(st)) return JS_EXCEPTION;
        d = ctx2d_drawing(ctx, st);
        ctx2d_color_load(ctx, d, &CTX2D_SHADOW_COLOR, &shadow);
        out = ctx2d_color_serialize(ctx, &shadow);
        JS_FreeValue(ctx, d);
        JS_FreeValue(ctx, st);
        return out;
    default:
        DFAIL("a 2D context accessor dispatched on a magic its own member list does not hold");
        return JS_UNDEFINED;
    }
}

/* §4.12.5.1.17's globalAlpha setter: a value that is NaN, infinite or outside 0 to 1 is ignored, and the attribute
   keeps what it held. The type is unrestricted double, so such a value arrives here and is no TypeError. */
static JSValue js_ctx2d_set_global_alpha(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    JSValue st = ctx2d_state_of(ctx, this_val, "globalAlpha");
    JSValue d;
    double a;

    (void)magic;
    if (JS_IsException(st)) return JS_EXCEPTION;
    /* Already a Number: the argument's conversion ran the page's valueOf. */
    if (JS_ToFloat64(ctx, &a, val) < 0) { JS_FreeValue(ctx, st); return JS_EXCEPTION; }
    /* False for NaN too. */
    if (a >= 0.0 && a <= 1.0) {
        d = ctx2d_drawing(ctx, st);
        JS_SetPropertyStr(ctx, d, "globalAlpha", JS_NewFloat64(ctx, a));
        JS_FreeValue(ctx, d);
    }
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;
}

/* Parses a colour into a drawing-state member, or leaves the member as it is when the parse fails:
   §4.12.5.1.10's fillStyle setter steps 1.1 to 1.4 and §4.12.5.1.19's shadowColor setter steps.

   Named residual. Not covered: step 1.2's context element, which css_color_parse takes no argument for, so
   `currentcolor` and the system colours resolve to initial values. Next diff builds: that argument on
   core/css/css_color.h's parse. Absence shows as: assigning `currentcolor` on a canvas whose computed `color`
   is not the initial one, and reading back the initial colour. */
static JSValue ctx2d_set_color_member(JSContext *ctx, JSValueConst this_val, JSValueConst val,
                                      const char *member, const Ctx2dColorFields *f)
{
    JSValue st = ctx2d_state_of(ctx, this_val, member);
    JSValue d;
    CssColor parsed;
    const char *text;
    size_t len;

    if (JS_IsException(st)) return JS_EXCEPTION;
    /* Already a string: the argument's conversion ran the page's toString. */
    text = JS_ToCStringLen(ctx, &len, val);
    if (text == NULL) { JS_FreeValue(ctx, st); return JS_EXCEPTION; }
    if (css_color_parse(text, len, &parsed)) {
        d = ctx2d_drawing(ctx, st);
        ctx2d_color_store(ctx, d, f, &parsed);                     /* step 1.4 */
        JS_FreeValue(ctx, d);
    }
    JS_FreeCString(ctx, text);
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;                                           /* steps 1.3 and 1.5 */
}

/* §4.12.5.1.10's fillStyle setter. The IDL type is (DOMString or CanvasGradient or CanvasPattern), declared as
   its string arm: Web IDL §3.2.25 "Union types" takes another arm only for an object of that interface, and
   nothing here makes one.

   Named residual. Not covered: a CanvasGradient or a CanvasPattern, in the setter's steps 2 and 3 and the
   getter's step 2. Next diff builds: CanvasGradient, which §4.12.5.1.10 gives three factory methods and
   addColorStop; its object is shared by the states `save` copies, since a later addColorStop affects them all,
   so ctx2d_drawing_copy needs a rule for it. Absence shows as: `ctx.createLinearGradient` being undefined. */
static JSValue js_ctx2d_set_fill_style(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    (void)magic;
    return ctx2d_set_color_member(ctx, this_val, val, "fillStyle", &CTX2D_FILL_STYLE);
}

/* §4.12.5.1.19's shadowColor setter. */
static JSValue js_ctx2d_set_shadow_color(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    (void)magic;
    return ctx2d_set_color_member(ctx, this_val, val, "shadowColor", &CTX2D_SHADOW_COLOR);
}

/* §4.12.5.1.19's setters of shadowOffsetX, shadowOffsetY and shadowBlur. An infinite value or NaN is ignored,
   and for the blur a negative one too; an offset may be negative. */
static JSValue js_ctx2d_set_shadow_number(JSContext *ctx, JSValueConst this_val, JSValueConst val, int magic)
{
    const char *field = ctx2d_shadow_number_field(magic);
    JSValue st = ctx2d_state_of(ctx, this_val, field);
    JSValue d;
    double v;
    bool accept;

    if (JS_IsException(st)) return JS_EXCEPTION;
    if (JS_ToFloat64(ctx, &v, val) < 0) { JS_FreeValue(ctx, st); return JS_EXCEPTION; }
    accept = isfinite(v) && (magic != M_SHADOW_BLUR || v >= 0.0);
    if (accept) {
        d = ctx2d_drawing(ctx, st);
        JS_SetPropertyStr(ctx, d, field, JS_NewFloat64(ctx, v));
        JS_FreeValue(ctx, d);
    }
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;
}

/* §4.12.5.1.3 save(). */
static JSValue js_ctx2d_save(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue st = ctx2d_state_of(ctx, this_val, "save");
    JSValue d, copy, stack;

    (void)argc; (void)argv; (void)magic;
    if (JS_IsException(st)) return JS_EXCEPTION;
    d = ctx2d_drawing(ctx, st);
    copy = ctx2d_drawing_copy(ctx, d);
    JS_FreeValue(ctx, d);
    if (JS_IsException(copy)) { JS_FreeValue(ctx, st); return JS_EXCEPTION; }
    stack = ctx2d_stack(ctx, st);
    JS_DefinePropertyValueUint32(ctx, stack, ctx2d_stack_len(ctx, stack), copy, JS_PROP_C_W_E);
    JS_FreeValue(ctx, stack);
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;
}

/* §4.12.5.1.3 restore(), which does nothing when the stack is empty. */
static JSValue js_ctx2d_restore(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue st = ctx2d_state_of(ctx, this_val, "restore");
    JSValue stack, top;
    uint32_t n;

    (void)argc; (void)argv; (void)magic;
    if (JS_IsException(st)) return JS_EXCEPTION;
    stack = ctx2d_stack(ctx, st);
    n = ctx2d_stack_len(ctx, stack);
    if (n > 0) {
        top = JS_GetPropertyUint32(ctx, stack, n - 1);
        CHECK(JS_IsObject(top), "§4.12.5.1.3: a 2D context's drawing state stack holds an entry that is not a "
                                "drawing state — `save()` is the only thing that pushes one");
        /* The entry is a copy that `save` made and only the stack holds, so it is moved and not copied again. */
        JS_SetPropertyStr(ctx, st, "drawing", top);
        CHECK(JS_SetPropertyStr(ctx, stack, "length", JS_NewUint32(ctx, n - 1)) >= 0,
              "§4.12.5.1.3: a 2D context's drawing state stack could not be popped");
    }
    JS_FreeValue(ctx, stack);
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;
}


/* §4.12.5.1.6 "Building paths": the CanvasPath members, on the current default path. core/canvas/canvas_path.h
   has their list, types and steps, which Path2D shares.

   The coordinates are stored as the page gave them. The section transforms them by the current transformation
   matrix, and that is the identity while no CanvasTransform member is installed (asserted at the install). */

static JSValue js_ctx2d_path_member(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                    int magic)
{
    JSValue st, path;
    int r;

    DCHECK(magic >= 0 && magic < CANVAS_PATH_M_COUNT,
           "a CanvasPath member on a 2D context ran with a magic outside the mixin's own list");
    st = ctx2d_state_of(ctx, this_val, CANVAS_PATH_M_NAMES[magic]);
    if (JS_IsException(st)) return JS_EXCEPTION;
    path = ctx2d_path(ctx, st);
    r = canvas_path_member(ctx, path, magic, argc, argv);
    JS_FreeValue(ctx, path);
    JS_FreeValue(ctx, st);
    return r < 0 ? JS_EXCEPTION : JS_UNDEFINED;
}

/* §4.12.5.1.13 beginPath(). */
static JSValue js_ctx2d_begin_path(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                   int magic)
{
    JSValue st = ctx2d_state_of(ctx, this_val, "beginPath");

    (void)argc; (void)argv; (void)magic;
    if (JS_IsException(st)) return JS_EXCEPTION;
    ctx2d_empty_default_path(ctx, st);
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;
}

/* §4.12.5.1.2 getContextAttributes(): a new object for each call. */
static JSValue js_ctx2d_get_context_attributes(JSContext *ctx, JSValueConst this_val, int argc,
                                               JSValueConst *argv, int magic)
{
    JSValue st = ctx2d_state_of(ctx, this_val, "getContextAttributes");
    JSValue out;

    (void)argc; (void)argv; (void)magic;
    if (JS_IsException(st)) return JS_EXCEPTION;
    out = JS_NewObject(ctx);
    if (JS_IsException(out)) { JS_FreeValue(ctx, st); return out; }
    JS_SetPropertyStr(ctx, out, "alpha", JS_NewBool(ctx, ctx2d_bool(ctx, st, "alpha")));
    JS_SetPropertyStr(ctx, out, "desynchronized", JS_NewBool(ctx, ctx2d_bool(ctx, st, "desynchronized")));
    JS_SetPropertyStr(ctx, out, "colorSpace",
                      JS_NewString(ctx, IMAGE_DATA_COLOR_SPACES[ctx2d_int(ctx, st, "colorSpace")]));
    JS_SetPropertyStr(ctx, out, "colorType",
                      JS_NewString(ctx, CANVAS_COLOR_TYPES[ctx2d_int(ctx, st, "colorType")]));
    JS_SetPropertyStr(ctx, out, "willReadFrequently",
                      JS_NewBool(ctx, ctx2d_bool(ctx, st, "willReadFrequently")));
    JS_FreeValue(ctx, st);
    return out;
}

/* §4.12.5.1 isContextLost(). */
static JSValue js_ctx2d_is_context_lost(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                        int magic)
{
    JSValue st = ctx2d_state_of(ctx, this_val, "isContextLost");
    bool lost;

    (void)argc; (void)argv; (void)magic;
    if (JS_IsException(st)) return JS_EXCEPTION;
    lost = ctx2d_bool(ctx, st, "contextLost");
    JS_FreeValue(ctx, st);
    return JS_NewBool(ctx, lost);
}

/* §4.12.5.1.3 reset(). */
static JSValue js_ctx2d_reset(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv, int magic)
{
    JSValue st = ctx2d_state_of(ctx, this_val, "reset");

    (void)argc; (void)argv; (void)magic;
    if (JS_IsException(st)) return JS_EXCEPTION;
    ctx2d_reset_to_default(ctx, st);
    JS_FreeValue(ctx, st);
    return JS_UNDEFINED;
}

/* §4.12.5.1.16 "Pixel manipulation", getImageData(sx, sy, sw, sh, settings). No drawing state affects it. */

static JSValue js_ctx2d_get_image_data(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                       int magic)
{
    JSValue st = ctx2d_state_of(ctx, this_val, "getImageData");
    JSValue canvas, out;
    CanvasBitmap bm;
    ImageDataPixels dst;
    int64_t sx, sy, sw, sh;
    int cs;
    int64_t row;

    (void)magic; (void)argc;
    if (JS_IsException(st)) return JS_EXCEPTION;
    /* Every position read here is required, so each holds a converted value. */
    JS_ToInt64(ctx, &sx, argv[0]);
    JS_ToInt64(ctx, &sy, argv[1]);
    JS_ToInt64(ctx, &sw, argv[2]);
    JS_ToInt64(ctx, &sh, argv[3]);

    /* Step 1. */
    if (sw == 0 || sh == 0) {
        JS_FreeValue(ctx, st);
        return JS_ThrowDOMException(ctx, "IndexSizeError",
                                    "getImageData was asked for a rectangle with a zero side");
    }

    /* Step 2. Nothing here draws an image, so no bitmap has the flag cleared yet. */
    canvas = JS_GetPropertyStr(ctx, st, "canvas");
    if (canvas_bitmap_get(ctx, canvas, &bm) && !bm.origin_clean) {
        JS_FreeValue(ctx, canvas); JS_FreeValue(ctx, st);
        return JS_ThrowDOMException(ctx, "SecurityError",
                                    "getImageData on a canvas whose bitmap is not origin-clean");
    }

    /* Steps 3 and 4. The conversion ([EnforceRange] long) has bounded both sides, so their magnitudes fit. */
    cs = ctx2d_enum_index(ctx, argv[4], "colorSpace", IMAGE_DATA_COLOR_SPACES, ctx2d_int(ctx, st, "colorSpace"));
    out = image_data_new(ctx, (uint32_t)(sw < 0 ? -sw : sw), (uint32_t)(sh < 0 ? -sh : sh), cs);
    if (JS_IsException(out)) { JS_FreeValue(ctx, canvas); JS_FreeValue(ctx, st); return out; }

    /* Steps 5 and 6. A negative side extends the rectangle the other way. The new ImageData is transparent
       black, which is what step 6 gives the pixels outside the bitmap, so those are skipped.

       Named residual. Not covered: the conversion between the bitmap's color space and the ImageData's, here
       and in putImageData; the bytes are copied. Next diff builds: core/css/css_color.h's conversion for each
       pixel when the two differ. Absence shows as: `getImageData(0, 0, 1, 1, {colorSpace: "display-p3"})`
       returning an sRGB canvas's bytes unchanged. */
    if (sw < 0) { sx += sw; sw = -sw; }
    if (sh < 0) { sy += sh; sh = -sh; }
    if (!image_data_pixels(ctx, out, &dst)) {
        /* Made above in this realm, and nothing has run that could detach it. */
        DFAIL("§4.12.5.1.16: a freshly minted ImageData answered no pixels");
        JS_FreeValue(ctx, canvas); JS_FreeValue(ctx, st);
        return out;
    }
    if (bm.rgba != NULL) {
        for (row = 0; row < sh; row++) {
            int64_t by = sy + row, col;
            if (by < 0 || by >= (int64_t)bm.height) continue;
            for (col = 0; col < sw; col++) {
                int64_t bx = sx + col;
                if (bx < 0 || bx >= (int64_t)bm.width) continue;
                memcpy(dst.rgba + ((size_t)row * (size_t)sw + (size_t)col) * 4u,
                       bm.rgba + ((size_t)by * (size_t)bm.width + (size_t)bx) * 4u, 4u);
            }
        }
    }
    JS_FreeValue(ctx, canvas);
    JS_FreeValue(ctx, st);
    return out;                                                                   /* step 7 */
}

/* §4.12.5.1.16 putImageData, both overloads: put pixels from an ImageData onto a bitmap. The shorter one's
   dirty rectangle is the whole ImageData. */
static JSValue js_ctx2d_put_image_data(JSContext *ctx, JSValueConst this_val, int argc, JSValueConst *argv,
                                       int magic)
{
    JSValue st = ctx2d_state_of(ctx, this_val, "putImageData");
    JSValue canvas;
    CanvasBitmap bm;
    ImageDataPixels src;
    uint8_t *px;
    int64_t dx, dy, dirty_x, dirty_y, dirty_w, dirty_h, y;

    (void)magic;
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

    JS_ToInt64(ctx, &dx, argv[1]);
    JS_ToInt64(ctx, &dy, argv[2]);
    if (idl_arg_given(argc, argv, 3)) {
        JS_ToInt64(ctx, &dirty_x, argv[3]);
        JS_ToInt64(ctx, &dirty_y, argv[4]);
        JS_ToInt64(ctx, &dirty_w, argv[5]);
        JS_ToInt64(ctx, &dirty_h, argv[6]);
    } else {
        dirty_x = 0; dirty_y = 0;
        dirty_w = (int64_t)src.width; dirty_h = (int64_t)src.height;
    }

    /* Steps 3 to 8, whose order shows: step 5 sees the x that step 3 may have moved. */
    if (dirty_w < 0) { dirty_x += dirty_w; dirty_w = -dirty_w; }                  /* step 3 */
    if (dirty_h < 0) { dirty_y += dirty_h; dirty_h = -dirty_h; }                  /* step 4 */
    if (dirty_x < 0) { dirty_w += dirty_x; dirty_x = 0; }                         /* step 5 */
    if (dirty_y < 0) { dirty_h += dirty_y; dirty_y = 0; }                         /* step 6 */
    if (dirty_x + dirty_w > (int64_t)src.width)  dirty_w = (int64_t)src.width  - dirty_x;   /* step 7 */
    if (dirty_y + dirty_h > (int64_t)src.height) dirty_h = (int64_t)src.height - dirty_y;   /* step 8 */
    /* Step 9. */
    if (dirty_w <= 0 || dirty_h <= 0) { JS_FreeValue(ctx, st); return JS_UNDEFINED; }

    canvas = JS_GetPropertyStr(ctx, st, "canvas");
    px = canvas_bitmap_get_for_write(ctx, canvas, &bm);
    if (px != NULL) {
        bool opaque = !ctx2d_bool(ctx, st, "alpha");

        /* Step 10. */
        for (y = dirty_y; y < dirty_y + dirty_h; y++) {
            int64_t by = dy + y, x;
            if (by < 0 || by >= (int64_t)bm.height) continue;
            for (x = dirty_x; x < dirty_x + dirty_w; x++) {
                int64_t bx = dx + x;
                uint8_t *d;
                if (bx < 0 || bx >= (int64_t)bm.width) continue;
                d = px + ((size_t)by * (size_t)bm.width + (size_t)bx) * 4u;
                memcpy(d, src.rgba + ((size_t)y * (size_t)src.width + (size_t)x) * 4u, 4u);
                /* §4.12.5.1.2: with alpha false, every pixel stays opaque. */
                if (opaque) d[3] = 255;
            }
        }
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

void canvas_rendering_context_2d_init(JSContext *ctx)
{
    JSClassDef def = { "CanvasRenderingContext2D", NULL, NULL };
    /* `getImageData([EnforceRange] long sx, [EnforceRange] long sy, [EnforceRange] long sw, [EnforceRange] long
       sh, optional ImageDataSettings settings = {})` */
    static const IdlArgType GET_IMAGE_DATA[5] = {
        IDL_LONG_ENFORCE, IDL_LONG_ENFORCE, IDL_LONG_ENFORCE, IDL_LONG_ENFORCE, IDL_DICT
    };
    /* Both overloads of putImageData, which differ only in their number of arguments.

       Named residual. Not covered: Web IDL §3.6 "Overload resolution algorithm"'s refusal of four to six
       arguments, which match neither overload. Next diff builds: the two argument counts in the declaration.
       Absence shows as: `ctx.putImageData(img, 0, 0, 1)` throwing no TypeError. */
    static const IdlArgType PUT_IMAGE_DATA[7] = {
        IDL_ANY, IDL_LONG_ENFORCE, IDL_LONG_ENFORCE,
        IDL_LONG_ENFORCE, IDL_LONG_ENFORCE, IDL_LONG_ENFORCE, IDL_LONG_ENFORCE
    };
    DCHECK(g_class == 0, "canvas_rendering_context_2d_init ran twice — §4.12.5.1 is declared once per AGENT");
    JS_NewClassID(JS_GetRuntime(ctx), &g_class);
    JS_NewClass(JS_GetRuntime(ctx), g_class, &def);

    g_id_attrs = idl_method_id(ctx, NULL, 0, js_ctx2d_get_context_attributes, 0);
    g_id_lost  = idl_method_id(ctx, NULL, 0, js_ctx2d_is_context_lost, 0);
    g_id_reset = idl_method_id(ctx, NULL, 0, js_ctx2d_reset, 0);
    g_id_save    = idl_method_id(ctx, NULL, 0, js_ctx2d_save, 0);
    g_id_restore = idl_method_id(ctx, NULL, 0, js_ctx2d_restore, 0);
    /* `attribute unrestricted double globalAlpha` */
    g_id_set_alpha = idl_setter_id(ctx, IDL_UNRESTRICTED_DOUBLE, false, js_ctx2d_set_global_alpha, 0);
    /* `attribute (DOMString or CanvasGradient or CanvasPattern) fillStyle`, as its string arm
       (js_ctx2d_set_fill_style) */
    g_id_set_fill_style = idl_setter_id(ctx, IDL_DOMSTRING, false, js_ctx2d_set_fill_style, 0);
    /* Three `attribute unrestricted double`, whose magic names the member, and `attribute DOMString shadowColor`. */
    g_id_set_shadow_offset_x = idl_setter_id(ctx, IDL_UNRESTRICTED_DOUBLE, false,
                                             js_ctx2d_set_shadow_number, M_SHADOW_OFFSET_X);
    g_id_set_shadow_offset_y = idl_setter_id(ctx, IDL_UNRESTRICTED_DOUBLE, false,
                                             js_ctx2d_set_shadow_number, M_SHADOW_OFFSET_Y);
    g_id_set_shadow_blur     = idl_setter_id(ctx, IDL_UNRESTRICTED_DOUBLE, false,
                                             js_ctx2d_set_shadow_number, M_SHADOW_BLUR);
    g_id_set_shadow_color    = idl_setter_id(ctx, IDL_DOMSTRING, false, js_ctx2d_set_shadow_color, 0);

    g_id_get_image_data = idl_method_id_dict(ctx, GET_IMAGE_DATA, 5, IMAGE_DATA_SETTINGS,
                                             IMAGE_DATA_SETTINGS_N, js_ctx2d_get_image_data, 0);
    idl_optional_from(4);
    g_id_put_image_data = idl_method_id(ctx, PUT_IMAGE_DATA, 7, js_ctx2d_put_image_data, 0);
    idl_optional_from(3);

    g_id_begin_path = idl_method_id(ctx, NULL, 0, js_ctx2d_begin_path, 0);
    /* From the mixin's own tables, which Path2D declares its members from too. */
    {
        int i;

        for (i = 0; i < CANVAS_PATH_M_COUNT; i++) {
            int opt;

            g_id_path[i] = idl_method_id(ctx, canvas_path_member_types(i), CANVAS_PATH_M_ARGC[i],
                                         js_ctx2d_path_member, i);
            opt = canvas_path_member_optional_from(i);
            if (opt >= 0) idl_optional_from(opt);
        }
    }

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
   §3.7.3 "Interface prototype object"). The interface has no constructor.

   A missing method is a TypeError in the page, but an assignment to a missing attribute makes an ordinary
   property and says nothing. So a method that paints is installed only once every attribute it reads is:
   `fillRect` reads globalCompositeOperation, filter and the four shadow attributes (§4.12.5.1.11 "Drawing
   rectangles to the bitmap", §4.12.5.1.22 "Drawing model"), while the matrix and the clipping region can be
   taken at their initial values as long as the methods that change them are missing. */

/* Named residual. Not covered: every member that paints or measures (the rectangle, path, text and image
   methods), and the line, text, filter, smoothing, transform and stroke style members. Next diff builds, in
   this order: globalCompositeOperation, with the <blend-mode> and <composite-mode> values its setter tests
   against; filter, with the whole <filter-value-list> parser, since a setter that refuses a valid value is
   worse than none; an entry that presents a canvas bitmap as a RasterSurface for one call, asserting that the
   two extents agree, because the pixels are a JS typed array that an allocation may move; then the rectangle
   painters through core/graphics/rasterizer.c, with the span sink that removes coverage for clearRect. A loop
   over the bitmap's bytes here would be a second rasterizer. Absence shows as: a page's first drawing call
   throwing a TypeError. */

/* Named residual. Not covered: createImageData. Next diff builds: a declared type for a position that is a long
   in one overload and an ImageData in the other; the first overload alone would convert an ImageData to 0 and
   throw an IndexSizeError. Absence shows as: `ctx.createImageData` being undefined. */

/* Named residual. Not covered: §4.12.5.1.6's roundRect. Next diff builds: a declared type for its (unrestricted
   double or DOMPointInit or sequence) radii, whose conversion iterates and so can park, then the member in
   core/canvas/canvas_path.c for both interfaces. It may not be installed without that: pages test for it and
   fall back to a shape of their own. Absence shows as: `ctx.roundRect` being undefined. */

/* Named residual. Not covered: §4.12.5.1.13's isPointInPath. Next diff builds: a walk from a path's array to
   core/graphics's RasterPath, and a query of one point against it under a fill rule. Absence shows as:
   `ctx.isPointInPath` being undefined. */
void canvas_rendering_context_2d_install_realm(JSContext *ctx)
{
    JSValue proto, prev, global;

    DCHECK(g_class != 0, "a realm asked for CanvasRenderingContext2D.prototype before it was declared");
    prev = JS_GetClassProto(ctx, g_class);
    DCHECK(JS_IsNull(prev), "canvas_rendering_context_2d_install_realm ran twice in one realm");
    JS_FreeValue(ctx, prev);

    proto = JS_NewObject(ctx);
    CHECK(!JS_IsException(proto), "CanvasRenderingContext2D.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "CanvasRenderingContext2D");

    /* In the IDL's order: the interface's own member, then those of each mixin (Web IDL §3.7.3). */
    idl_install_accessor(ctx, proto, "canvas", js_ctx2d_get, M_CANVAS, -1);         /* the interface itself */
    idl_install_method(ctx, proto, "getContextAttributes", g_id_attrs);             /* CanvasSettings */
    idl_install_method(ctx, proto, "save", g_id_save);                              /* CanvasState */
    idl_install_method(ctx, proto, "restore", g_id_restore);                        /* CanvasState */
    idl_install_method(ctx, proto, "reset", g_id_reset);                            /* CanvasState */
    idl_install_method(ctx, proto, "isContextLost", g_id_lost);                     /* CanvasState */
    idl_install_accessor(ctx, proto, "globalAlpha", js_ctx2d_get, M_GLOBAL_ALPHA,
                         g_id_set_alpha);                                           /* CanvasCompositing */
    idl_install_accessor(ctx, proto, "fillStyle", js_ctx2d_get, M_FILL_STYLE,
                         g_id_set_fill_style);                                      /* CanvasFillStrokeStyles */
    idl_install_accessor(ctx, proto, "shadowOffsetX", js_ctx2d_get, M_SHADOW_OFFSET_X,
                         g_id_set_shadow_offset_x);                                 /* CanvasShadowStyles */
    idl_install_accessor(ctx, proto, "shadowOffsetY", js_ctx2d_get, M_SHADOW_OFFSET_Y,
                         g_id_set_shadow_offset_y);                                 /* CanvasShadowStyles */
    idl_install_accessor(ctx, proto, "shadowBlur", js_ctx2d_get, M_SHADOW_BLUR,
                         g_id_set_shadow_blur);                                     /* CanvasShadowStyles */
    idl_install_accessor(ctx, proto, "shadowColor", js_ctx2d_get, M_SHADOW_COLOR,
                         g_id_set_shadow_color);                                    /* CanvasShadowStyles */
    idl_install_method(ctx, proto, "beginPath", g_id_begin_path);                   /* CanvasDrawPath */
    idl_install_method(ctx, proto, "getImageData", g_id_get_image_data);            /* CanvasImageData */
    idl_install_method(ctx, proto, "putImageData", g_id_put_image_data);            /* CanvasImageData */
    /* The names are literals because engine/idlgen.mjs reads an install's name from the source. The loop below
       checks them against the mixin's list. */
    idl_install_method(ctx, proto, "closePath",        g_id_path[CANVAS_PATH_M_CLOSE_PATH]);        /* CanvasPath */
    idl_install_method(ctx, proto, "moveTo",           g_id_path[CANVAS_PATH_M_MOVE_TO]);           /* CanvasPath */
    idl_install_method(ctx, proto, "lineTo",           g_id_path[CANVAS_PATH_M_LINE_TO]);           /* CanvasPath */
    idl_install_method(ctx, proto, "quadraticCurveTo", g_id_path[CANVAS_PATH_M_QUADRATIC_CURVE_TO]); /* CanvasPath */
    idl_install_method(ctx, proto, "bezierCurveTo",    g_id_path[CANVAS_PATH_M_BEZIER_CURVE_TO]);   /* CanvasPath */
    idl_install_method(ctx, proto, "arcTo",            g_id_path[CANVAS_PATH_M_ARC_TO]);            /* CanvasPath */
    idl_install_method(ctx, proto, "rect",             g_id_path[CANVAS_PATH_M_RECT]);              /* CanvasPath */
    idl_install_method(ctx, proto, "arc",              g_id_path[CANVAS_PATH_M_ARC]);               /* CanvasPath */
    idl_install_method(ctx, proto, "ellipse",          g_id_path[CANVAS_PATH_M_ELLIPSE]);           /* CanvasPath */
#if APICLIENT_DEV
    {
        int i;

        for (i = 0; i < CANVAS_PATH_M_COUNT; i++) {
            JSValue m = JS_GetPropertyStr(ctx, proto, CANVAS_PATH_M_NAMES[i]);
            bool placed = JS_IsFunction(ctx, m);

            JS_FreeValue(ctx, m);
            DCHECKF(placed, "§4.12.5.1.6 declares `%s` and CanvasRenderingContext2D.prototype does not carry "
                            "it — the mixin's member list grew and this includer's install did not, which "
                            "core/canvas/canvas_path_members.h says is the one thing a shared list cannot "
                            "prevent by itself", CANVAS_PATH_M_NAMES[i]);
        }
    }
#endif

#if APICLIENT_DEV
    /* js_ctx2d_path_member stores coordinates untransformed, which is right only while no CanvasTransform
       member (§4.12.5.1.8 "Transformations") can move the matrix off the identity. */
    {
        static const char *const CANVAS_TRANSFORM_MEMBERS[] = {
            "scale", "rotate", "translate", "transform", "getTransform", "setTransform", "resetTransform", NULL
        };
        int i;

        for (i = 0; CANVAS_TRANSFORM_MEMBERS[i] != NULL; i++) {
            JSValue v = JS_GetPropertyStr(ctx, proto, CANVAS_TRANSFORM_MEMBERS[i]);
            bool placed = !JS_IsUndefined(v);

            JS_FreeValue(ctx, v);
            DCHECKF(!placed,
                    "§4.12.5.1.8's `%s` is now placed on CanvasRenderingContext2D.prototype, and the "
                    "§4.12.5.1.6 path builders beside it still store a page's coordinates UNCHANGED. Those "
                    "members were correct only while no member could move the current transformation matrix "
                    "off §4.12.5.1.8's initial identity, which this member can. The diff that places it owes "
                    "the transform at `js_ctx2d_path_member`: the matrix is §4.12.5.1.3's first drawing-state "
                    "item, so it is six numbers on the drawing state record (six PRIMITIVES, which is what "
                    "keeps `ctx2d_drawing_copy`'s one-property-deep copy total over it), and canvas_path.h's "
                    "`canvas_path_add_all` states the shape of applying one — a MOVE, LINE, QUAD or CUBIC's "
                    "coordinates map directly and an ARC decomposes, an affine image of an ellipse being "
                    "another ellipse whose centre, two radii and rotation all move",
                    CANVAS_TRANSFORM_MEMBERS[i]);
        }
    }
#endif

    /* Not constructible: a context is only made by `getContext`. */
    global = JS_GetGlobalObject(ctx);
    idl_define_global_property_reference(ctx, global, "CanvasRenderingContext2D",
                                         idl_interface_object(ctx, "CanvasRenderingContext2D", proto));
    JS_FreeValue(ctx, global);

    JS_SetClassProto(ctx, g_class, proto);      /* the realm owns it from here */
}

void canvas_rendering_context_2d_free(JSRuntime *rt)
{
    /* The slot's key is the agent's. */
    if (g_atom_state != JS_ATOM_NULL) JS_FreeAtomRT(rt, g_atom_state);
    g_atom_state = JS_ATOM_NULL;
    JS_FreeValueRT(rt, g_state_key);
    g_state_key = JS_UNDEFINED;
    g_class = 0;
    g_id_attrs = g_id_lost = g_id_reset = -1;
    g_id_save = g_id_restore = g_id_set_alpha = g_id_set_fill_style = -1;
    g_id_set_shadow_offset_x = g_id_set_shadow_offset_y = -1;
    g_id_set_shadow_blur = g_id_set_shadow_color = -1;
    g_id_get_image_data = g_id_put_image_data = -1;
    g_id_begin_path = -1;
    {
        int i;

        for (i = 0; i < CANVAS_PATH_M_COUNT; i++) g_id_path[i] = -1;
    }
}
