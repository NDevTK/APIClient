/* TextMetrics — see text_metrics.h. */
#include <stddef.h>
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "core/agent_state.h"
#include "core/canvas/text_metrics.h"
#include "core/idl_args.h"

static JSClassID g_class;
static const JSRecordLayout TM_LAYOUT = { sizeof(CanvasTextMetrics), NULL, 0, NULL, 0, NULL };

/* The member's offset in the record is its getter's magic. */
static JSValue js_tm_get(JSContext *ctx, JSValueConst this_val, int magic)
{
    const char *m = JS_GetOpaque(this_val, g_class);
    double v;

    if (m == NULL) return JS_ThrowTypeError(ctx, "a TextMetrics member was read on something that is not one");
    memcpy(&v, m + magic, sizeof v);
    return JS_NewFloat64(ctx, v);
}

JSValue text_metrics_new(JSContext *ctx, const CanvasTextMetrics *m)
{
    JSValue proto = JS_GetClassProto(ctx, g_class), o = JS_NewObjectProtoClass(ctx, proto, g_class);
    CanvasTextMetrics *rec = malloc(sizeof *rec);

    CHECK(!JS_IsException(o) && rec != NULL, "a TextMetrics could not be allocated");
    *rec = *m;
    JS_SetOpaque(o, rec);
    JS_FreeValue(ctx, proto);
    return o;
}

void text_metrics_init(JSContext *ctx)
{
    JSClassDef def = { "TextMetrics", .record = &TM_LAYOUT };

    DCHECK(g_class == 0, "text_metrics_init ran twice in one agent");
    JS_NewClassID(JS_GetRuntime(ctx), &g_class);
    CHECK(JS_NewClass(JS_GetRuntime(ctx), g_class, &def) == 0, "TextMetrics' class could not be registered");
    agent_state_class("canvas_ctx2d", &g_class, "TextMetrics' class");
}

void text_metrics_install_realm(JSContext *ctx)
{
    JSValue proto = JS_NewObject(ctx), global = JS_GetGlobalObject(ctx);

    CHECK(!JS_IsException(proto), "TextMetrics.prototype could not be allocated");
    idl_interface_tag(ctx, proto, "TextMetrics");
#define TM_AT(field) (int)offsetof(CanvasTextMetrics, field)
    idl_install_accessor(ctx, proto, "width", js_tm_get, TM_AT(width), -1);
    idl_install_accessor(ctx, proto, "actualBoundingBoxLeft", js_tm_get, TM_AT(left), -1);
    idl_install_accessor(ctx, proto, "actualBoundingBoxRight", js_tm_get, TM_AT(right), -1);
    idl_install_accessor(ctx, proto, "fontBoundingBoxAscent", js_tm_get, TM_AT(font_ascent), -1);
    idl_install_accessor(ctx, proto, "fontBoundingBoxDescent", js_tm_get, TM_AT(font_descent), -1);
    idl_install_accessor(ctx, proto, "actualBoundingBoxAscent", js_tm_get, TM_AT(ascent), -1);
    idl_install_accessor(ctx, proto, "actualBoundingBoxDescent", js_tm_get, TM_AT(descent), -1);
    idl_install_accessor(ctx, proto, "hangingBaseline", js_tm_get, TM_AT(hanging), -1);
    idl_install_accessor(ctx, proto, "alphabeticBaseline", js_tm_get, TM_AT(alphabetic), -1);
    idl_install_accessor(ctx, proto, "ideographicBaseline", js_tm_get, TM_AT(ideographic), -1);
#undef TM_AT
    idl_define_global_property_reference(ctx, global, "TextMetrics", idl_interface_object(ctx, "TextMetrics", proto));
    JS_FreeValue(ctx, global);
    JS_SetClassProto(ctx, g_class, proto);
}

void text_metrics_free(void)
{
    g_class = 0;
}
