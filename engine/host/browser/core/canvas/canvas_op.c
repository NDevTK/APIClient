/* A canvas's recorded operations — see canvas_op.h. */
#include <stddef.h>
#include <stdlib.h>

#include "check.h"
#include "core/agent_state.h"
#include "core/canvas/canvas_op.h"
#include "core/graphics/rasterizer.h"

static JSClassID g_class;

static uint32_t op_path_count(const void *rec)
{
    return ((const CanvasOp *)rec)->path_n;
}

/* A rebuilt record's enumerations are inside their lists. */
static bool op_valid(const void *rec)
{
    const CanvasOp *o = rec;

    return o->kind <= CANVAS_OP_CLIP && o->rule <= RASTER_FILL_EVENODD && o->count != 0;
}

static const uint16_t OP_VALUES[] = {
    offsetof(CanvasOp, prev), offsetof(CanvasOp, state), offsetof(CanvasOp, paint), offsetof(CanvasOp, pixels),
};
static const JSRecordField OP_FIELDS[] = {
    { offsetof(CanvasOp, path), JS_REC_POD_ARRAY, sizeof(double), op_path_count },
};
static const JSRecordLayout OP_LAYOUT = { sizeof(CanvasOp), OP_VALUES, sizeof OP_VALUES / sizeof OP_VALUES[0], OP_FIELDS,
                                          1, NULL, .valid = op_valid };

void canvas_op_init(JSContext *ctx)
{
    JSClassDef d = { "CanvasOperation", .record = &OP_LAYOUT };

    DCHECK(g_class == 0, "canvas_op_init ran twice in one agent");
    JS_NewClassID(JS_GetRuntime(ctx), &g_class);
    CHECK(JS_NewClass(JS_GetRuntime(ctx), g_class, &d) == 0, "the canvas operation's class could not be registered");
    agent_state_class("canvas_ctx2d", &g_class, "a canvas operation's class");
}

void canvas_op_free(void)
{
    g_class = 0;
}

const CanvasOp *canvas_op_of(JSValueConst op)
{
    const CanvasOp *o;

    if (JS_IsNull(op)) return NULL;
    o = JS_GetOpaque(op, g_class);
    CHECK(o != NULL, "a canvas's list of operations holds something that is no operation");
    return o;
}

JSValue canvas_op_new(JSContext *ctx, CanvasOpKind kind, JSValueConst prev, RasterPath *path, CanvasOp **out)
{
    const CanvasOp *before = canvas_op_of(prev);
    CanvasOp *o = calloc(1, sizeof *o);
    JSValue obj;
    size_t i;

    CHECK(o != NULL, "a canvas operation could not be allocated");
    DCHECK(before == NULL || (before->kind == CANVAS_OP_CLIP) == (kind == CANVAS_OP_CLIP),
           "a clipping region's list and a bitmap's hold operations of one another");
    o->kind = (uint8_t)kind;
    o->prev = JS_DupValue(ctx, prev);
    o->state = o->paint = o->pixels = JS_UNDEFINED;
    o->count = before ? before->count + 1 : 1;
    o->m[0] = o->m[3] = 1;
    if (path != NULL && path->n != 0) {
        CHECK(path->n <= UINT32_MAX, "a canvas path has more elements than an operation can count");
        o->path = malloc(sizeof(double) * path->n);
        CHECK(o->path != NULL, "a canvas operation's path could not be allocated");
        for (i = 0; i < path->n; i++) o->path[i] = path->v[i];
        o->path_n = (uint32_t)path->n;
        raster_path_free(path);
        raster_path_init(path);
    }
    obj = JS_NewObjectProtoClass(ctx, JS_NULL, g_class);
    CHECK(!JS_IsException(obj), "a canvas operation's object could not be allocated");
    JS_SetOpaque(obj, o);
    *out = o;
    return obj;
}
