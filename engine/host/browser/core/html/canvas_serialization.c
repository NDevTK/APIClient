/* toDataURL() and toBlob() — see canvas_serialization.h. */
#include <stdlib.h>
#include <string.h>

#include "check.h"
#include "quickjs-step.h"
#include "core/canvas/canvas_flush.h"
#include "core/canvas/canvas_inputs.h"
#include "core/file/blob.h"
#include "core/graphics/composite_operator.h"
#include "core/html/canvas_serialization.h"
#include "core/html/html_canvas_element.h"
#include "core/idl_args.h"
#include "core/image/png_image_encoder.h"
#include "core/timing/task_source.h"
#include "core/timing/thread_work.h"

enum { CS_TO_DATA_URL, CS_TO_BLOB, CS_N };
static int g_id[CS_N] = { -1, -1 };

typedef struct {
    CanvasFlush     *flush;   /* the walk painting the bitmap */
    PngImageEncoder *png;     /* the file at the rows it has; both are re-derivable from the canvas */
} CanvasSerializationState;

#define CANVAS_SERIALIZATION_STAGES(X) \
    X(CS_ENTER, "HTML §4.12.5 toDataURL steps 1 and 2, and toBlob steps 1 to 3") \
    X(CS_PAINT, "HTML §4.12.5.1.22 Drawing model — the bitmap's recorded operations, a band of rows per step") \
    X(CS_ENCODE, "HTML §4.12.5.6 a serialization of this bitmap's image as a file, rows of it per step")
enum { IDL_STEP_STAGE_BASE(CANVAS_SERIALIZATION_STAGES) CANVAS_SERIALIZATION_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const CANVAS_SERIALIZATION_STEPS[] = { CANVAS_SERIALIZATION_STAGES(JS_STEP_STAGE_LABEL) NULL };

static void cs_png_destroy(JSContext *ctx, void *p)
{
    (void)ctx;
    png_image_encoder_free(p);
}

static void canvas_serialization_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    CanvasSerializationState *s = st;

    v->cache(ctx, (void **)&s->flush, canvas_flush_destroy);
    v->cache(ctx, (void **)&s->png, cs_png_destroy);
}

/* The file, or NULL for a bitmap with no pixels, as the member answers it: toDataURL's data URL (`data:,` for none), and for
   toBlob the task that calls the page's callback with a Blob or null. */
static JSValue cs_answer(JSContext *ctx, int magic, JSValueConst *argv, const uint8_t *file, size_t len)
{
    static const char PREFIX[] = "data:image/png;base64,";
    JSValue v;
    char *url;
    size_t n;

    if (magic == CS_TO_BLOB) {
        v = file != NULL ? blob_new(ctx, (const char *)file, len, "image/png") : JS_NULL;
        if (JS_IsException(v)) return v;
        JS_EnqueueCallTask(ctx, argv[0], 1, (JSValueConst *)&v, TASK_SOURCE_CANVAS_BLOB_SERIALIZATION);
        JS_FreeValue(ctx, v);
        return JS_UNDEFINED;
    }
    if (file == NULL) return JS_NewString(ctx, "data:,");
    n = JS_Base64EncodedSize(len);
    url = malloc(sizeof PREFIX + n + 1);
    CHECK(url != NULL, "a canvas's data URL could not be allocated");
    memcpy(url, PREFIX, sizeof PREFIX - 1);
    n = JS_Base64Encode(url + sizeof PREFIX - 1, n + 1, file, len);
    v = JS_NewStringLen(ctx, url, sizeof PREFIX - 1 + n);
    free(url);
    return v;
}

/* Rows of the painted bitmap into the file, the pixels one step takes. True once it holds them all. */
static bool cs_encode(CanvasSerializationState *s, const CanvasBitmap *b)
{
    uint8_t *row = malloc((size_t)b->width * 4);
    uint32_t y, x, rows = 1 + 4096 / b->width;

    CHECK(row != NULL, "a canvas's row could not be allocated");
    if (s->png == NULL) s->png = png_image_encoder_new(b->width, b->height);
    for (y = png_image_encoder_rows(s->png); rows-- > 0 && y < b->height; y++) {
        for (x = 0; x < b->width; x++) {
            uint8_t *q = row + (size_t)x * 4;

            if (b->premultiplied != NULL)
                composite_unpremultiply(q, b->premultiplied + ((size_t)y * b->width + x) * 4);
            else
                memcpy(q, (const uint8_t[4]){ 0, 0, 0, b->opaque ? 255 : 0 }, 4);
        }
        png_image_encoder_row(s->png, row);
        thread_work_charge(THREAD_WORK_CANVAS_RASTER, b->width);
    }
    free(row);
    return y == b->height;
}

/* toDataURL(type, quality) and toBlob(callback, type, quality). */
static int js_canvas_serialize(JSContext *ctx, JSStepHdr *hdr, void *state, int argc, JSValueConst *argv, JSValue cb_result,
                               JSValue *presult, JSValue **out_cb, int *out_argc)
{
    CanvasSerializationState *s = state;
    int magic = idl_step_magic(hdr);
    CanvasBitmap b;
    uint8_t *file;
    size_t len;

    (void)argc; (void)cb_result; (void)out_cb; (void)out_argc;
    /* A canvas in context mode none has a transparent black bitmap of its attributes' size. */
    if (!canvas_bitmap_get(ctx, hdr->this_val, &b)) {   /* `b` is then clear and origin-clean */
        canvas_element_dimensions(hdr->this_val, &b.width, &b.height);
        b.painted = true;
    }
    if (hdr->stage == CS_ENTER) {
        if (!b.origin_clean) {
            JS_ThrowDOMException(ctx, "SecurityError", "a canvas whose bitmap is not origin-clean may not be exported");
            return JS_STEP_ABRUPT;
        }
        if (!canvas_bitmap_is_backed(&b)) {
            *presult = cs_answer(ctx, magic, argv, NULL, 0);
            return JS_IsException(*presult) ? JS_STEP_ABRUPT : JS_STEP_DONE;
        }
        hdr->stage = CS_PAINT;
        return JS_STEP_YIELD;
    }
    if (hdr->stage == CS_PAINT) {
        if (canvas_bitmap_paint_step(ctx, hdr->this_val, &s->flush)) hdr->stage = CS_ENCODE;
        return JS_STEP_YIELD;
    }
    if (!cs_encode(s, &b)) return JS_STEP_YIELD;
    file = png_image_encoder_take(s->png, &len);
    *presult = cs_answer(ctx, magic, argv, file, len);
    if (magic == CS_TO_DATA_URL) {
        JSValue inputs = canvas_bitmap_inputs(ctx, hdr->this_val);

        *presult = canvas_inputs_derive(ctx, inputs, "toDataURL", file, len, *presult);
        JS_FreeValue(ctx, inputs);
    }
    free(file);
    return JS_IsException(*presult) ? JS_STEP_ABRUPT : JS_STEP_DONE;
}

static const IdlStepDecl CANVAS_SERIALIZATION_DECL = {
    js_canvas_serialize, sizeof(CanvasSerializationState), canvas_serialization_visit, NULL,
    "HTML §4.12.5 HTMLCanvasElement's toDataURL() and toBlob()", CANVAS_SERIALIZATION_STEPS
};

void canvas_serialization_declare(JSContext *ctx)
{
    static const IdlArgType TO_DATA_URL[2] = { IDL_DOMSTRING, IDL_ANY };
    static const IdlArgType TO_BLOB[3] = { IDL_CALLBACK, IDL_DOMSTRING, IDL_ANY };

    DCHECK(g_id[CS_TO_BLOB] < 0, "canvas_serialization_declare ran twice in one agent");
    g_id[CS_TO_DATA_URL] = idl_method_id_step(ctx, TO_DATA_URL, 2, NULL, 0, &CANVAS_SERIALIZATION_DECL, CS_TO_DATA_URL);
    idl_this_iface(canvas_element_is, "HTMLCanvasElement");
    idl_optional_from(0);
    g_id[CS_TO_BLOB] = idl_method_id_step(ctx, TO_BLOB, 3, NULL, 0, &CANVAS_SERIALIZATION_DECL, CS_TO_BLOB);
    idl_this_iface(canvas_element_is, "HTMLCanvasElement");
    idl_optional_from(1);
}

void canvas_serialization_install(JSContext *ctx, JSValueConst canvas_proto)
{
    idl_install_method(ctx, canvas_proto, "toDataURL", g_id[CS_TO_DATA_URL]);
    idl_install_method(ctx, canvas_proto, "toBlob", g_id[CS_TO_BLOB]);
}

void canvas_serialization_free(void)
{
    g_id[CS_TO_DATA_URL] = g_id[CS_TO_BLOB] = -1;
}
