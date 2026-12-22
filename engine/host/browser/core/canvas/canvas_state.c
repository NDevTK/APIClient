/* A 2D context's drawing state — see canvas_state.h. */
#include <stddef.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/canvas/canvas_state.h"

static JSClassID g_class;

static uint32_t cs_dash_count(const void *rec)
{
    return ((const CanvasState *)rec)->dash_n;
}

static uint32_t cs_effect_count(const void *rec)
{
    return ((const CanvasState *)rec)->effects_n;
}

/* A rebuilt record's enumerations are inside their lists. */
static bool cs_valid(const void *rec)
{
    const CanvasState *s = rec;

    return s->op < COMPOSITE_OPERATOR_COUNT && s->cap <= RASTER_LINE_CAP_SQUARE && s->join <= RASTER_LINE_JOIN_BEVEL &&
           s->align <= CANVAS_ALIGN_CENTER && s->baseline <= CANVAS_BASELINE_BOTTOM &&
           s->direction <= CANVAS_DIRECTION_INHERIT && s->smoothing_quality <= CANVAS_SMOOTHING_HIGH;
}

static const uint16_t CS_VALUES[] = {
    offsetof(CanvasState, fill) + offsetof(CanvasStyle, object),
    offsetof(CanvasState, stroke) + offsetof(CanvasStyle, object),
    offsetof(CanvasState, clip), offsetof(CanvasState, filter_text), offsetof(CanvasState, font),
    offsetof(CanvasState, letter_spacing), offsetof(CanvasState, word_spacing), offsetof(CanvasState, lang),
    offsetof(CanvasState, given),
};
static const JSRecordField CS_FIELDS[] = {
    { offsetof(CanvasState, dash), JS_REC_POD_ARRAY, sizeof(double), cs_dash_count },
    { offsetof(CanvasState, effects), JS_REC_POD_ARRAY, sizeof(FilterEffect), cs_effect_count },
};
enum { CS_N_VALUES = sizeof CS_VALUES / sizeof CS_VALUES[0] };
static const JSRecordLayout CS_LAYOUT = { sizeof(CanvasState), CS_VALUES, CS_N_VALUES, CS_FIELDS, 2, NULL,
                                          .valid = cs_valid };

void canvas_state_init(JSContext *ctx)
{
    JSClassDef d = { "CanvasState", .record = &CS_LAYOUT };

    DCHECK(g_class == 0, "canvas_state_init ran twice in one agent");
    JS_NewClassID(JS_GetRuntime(ctx), &g_class);
    CHECK(JS_NewClass(JS_GetRuntime(ctx), g_class, &d) == 0, "the drawing state's class could not be registered");
    agent_state_class("canvas_ctx2d", &g_class, "a drawing state's class");
}

void canvas_state_free(void)
{
    g_class = 0;
}

/* An object holding `s`, which the C allocator made; owned. */
static JSValue cs_object(JSContext *ctx, CanvasState *s)
{
    JSValue o = JS_NewObjectProtoClass(ctx, JS_NULL, g_class);

    CHECK(!JS_IsException(o), "a drawing state's object could not be allocated");
    JS_SetOpaque(o, s);
    return o;
}

const CanvasState *canvas_state_of(JSValueConst state)
{
    const CanvasState *s = JS_GetOpaque(state, g_class);

    DCHECK(s != NULL, "a drawing state was asked of an object that holds none");
    return s;
}

JSValue canvas_state_new(JSContext *ctx)
{
    static const char NONE[] = "none", FONT[] = "10px sans-serif", ZERO[] = "0px", INHERIT[] = "inherit";
    CanvasState *s = calloc(1, sizeof *s);
    CssColor black, clear;

    CHECK(s != NULL, "a drawing state could not be allocated");
    CHECK(css_color_parse("#000000", 7, &black) && css_color_parse("transparent", 11, &clear),
          "a drawing state's initial colours did not parse");
    s->fill.object = s->stroke.object = JS_UNDEFINED;
    s->fill.color = s->stroke.color = black;
    s->shadow_color = clear;
    s->clip = JS_NULL;
    s->given = JS_UNDEFINED;
    s->filter_text = JS_NewString(ctx, NONE);
    s->font = JS_NewString(ctx, FONT);
    s->letter_spacing = JS_NewString(ctx, ZERO);
    s->word_spacing = JS_NewString(ctx, ZERO);
    s->lang = JS_NewString(ctx, INHERIT);
    s->m[0] = s->m[3] = 1;
    s->global_alpha = 1;
    s->line_width = 1;
    s->miter_limit = 10;
    s->op = COMPOSITE_SOURCE_OVER;
    s->baseline = CANVAS_BASELINE_ALPHABETIC;
    s->direction = CANVAS_DIRECTION_INHERIT;
    s->smoothing = 1;
    return cs_object(ctx, s);
}

JSValue canvas_state_edit(JSContext *ctx, JSValueConst state, CanvasState **out)
{
    const CanvasState *from = canvas_state_of(state);
    CanvasState *s = malloc(sizeof *s);
    int i;

    CHECK(s != NULL, "a drawing state could not be allocated");
    *s = *from;
    for (i = 0; i < CS_N_VALUES; i++) JS_DupValue(ctx, *(const JSValue *)((const char *)s + CS_VALUES[i]));
    s->dash = NULL;
    s->effects = NULL;
    if (from->dash_n) {
        s->dash = malloc(sizeof(double) * from->dash_n);
        CHECK(s->dash != NULL, "a dash list could not be allocated");
        memcpy(s->dash, from->dash, sizeof(double) * from->dash_n);
    }
    if (from->effects_n) {
        s->effects = malloc(sizeof *s->effects * from->effects_n);
        CHECK(s->effects != NULL, "a filter's effects could not be allocated");
        memcpy(s->effects, from->effects, sizeof *s->effects * from->effects_n);
    }
    *out = s;
    return cs_object(ctx, s);
}

JSValue canvas_state_given(JSContext *ctx, const CanvasState *s, uint32_t key)
{
    return JS_IsUndefined(s->given) ? JS_UNDEFINED : JS_GetPropertyUint32(ctx, s->given, key);
}

void canvas_state_give(JSContext *ctx, CanvasState *s, uint32_t key, JSValue list)
{
    JSPropertyEnum *tab = NULL;
    uint32_t n = 0, i;
    JSValue next;

    if (JS_IsUndefined(s->given) && JS_IsUndefined(list)) return;
    next = JS_NewObjectProto(ctx, JS_NULL);   /* the states before this one share the lists they hold */
    CHECK(!JS_IsException(next), "a drawing state's unknowns could not be allocated");
    if (!JS_IsUndefined(s->given))
        CHECK(JS_GetOwnPropertyNames(ctx, &tab, &n, s->given, JS_GPN_STRING_MASK) == 0,
              "a drawing state's unknowns could not be listed");
    for (i = 0; i < n; i++)
        JS_DefinePropertyValue(ctx, next, tab[i].atom, JS_GetProperty(ctx, s->given, tab[i].atom), JS_PROP_C_W_E);
    JS_FreePropertyEnum(ctx, tab, n);
    JS_DefinePropertyValueUint32(ctx, next, key, list, JS_PROP_C_W_E);
    JS_FreeValue(ctx, s->given);
    s->given = next;
}
