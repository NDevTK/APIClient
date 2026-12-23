/* A document's last painted frame — see core/paint/painted_frame.h. */
#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/realm.h"
#include "core/paint/document_paint.h"
#include "core/paint/painted_frame.h"

static JSClassID  g_class;                          /* a published frame: its opaque is the DocumentPaintFrame */
static JSClassID  g_slot = JS_INVALID_CLASS_ID;      /* the per-realm record (a baseline object) */
static JSAtom     g_atom_frame = JS_ATOM_NULL;
static JSAtom     g_atom_moved[2], g_atom_serial;     /* how far the frame has moved on each axis, and its serial */
static JSRuntime *g_rt;                              /* the runtime this component was declared in */

/* This realm's record, OWNED. */
static JSValue pf_record(JSContext *docctx)
{
    JSValue rec;

    DCHECK(g_rt != NULL, "a document's painted frame was reached before the component was declared, or after "
                         "painted_frame_free gave its slot back");
    rec = realm_value_get(docctx, g_slot);
    DCHECK(JS_IsObject(rec), "a realm has no painted-frame record — painted_frame_install is on realm.h's one "
                             "list, so this realm skipped it");
    return rec;
}

static void pf_place(JSContext *docctx, JSValueConst rec, const double moved[2], uint64_t serial)
{
    for (int k = 0; k < 2; k++) JS_SetProperty(docctx, rec, g_atom_moved[k], JS_NewFloat64(docctx, moved[k]));
    JS_SetProperty(docctx, rec, g_atom_serial, JS_NewFloat64(docctx, (double)serial));
}

static double pf_number(JSContext *docctx, JSValueConst rec, JSAtom key)
{
    JSValue v = JS_GetProperty(docctx, rec, key);
    double d = 0.0;

    CHECK(JS_IsNumber(v) && JS_ToFloat64(docctx, &d, v) == 0, "a painted-frame record's place is no number");
    JS_FreeValue(docctx, v);
    return d;
}

void painted_frame_publish(JSContext *docctx, DocumentPaintFrame *f)
{
    JSValue rec, obj;

    DCHECK(f != NULL && document_paint_finished(f), "step 22 published no frame, or one whose walk is still open "
                                                    "— a published frame is immutable");
    obj = JS_NewObjectClass(docctx, (int)g_class);
    CHECK(!JS_IsException(obj), "update the rendering step 22 could not allocate the object its frame is held by");
    JS_SetOpaque(obj, f);
    rec = pf_record(docctx);
    JS_SetProperty(docctx, rec, g_atom_frame, obj);
    pf_place(docctx, rec, (const double[2]){ 0.0, 0.0 }, document_paint_serial(f));
    JS_FreeValue(docctx, rec);
}

void painted_frame_move(JSContext *docctx, const double moved[2])
{
    JSValue rec = pf_record(docctx);

    DCHECK(painted_frame_last(docctx) != NULL, "a document no frame was painted of was scrolled in its frame's place");
    pf_place(docctx, rec, moved, document_paint_serial_next());
    JS_FreeValue(docctx, rec);
}

bool painted_frame_shown(JSContext *docctx, PaintedFrame *out)
{
    JSValue rec;

    out->frame = painted_frame_last(docctx);
    if (out->frame == NULL) return false;
    rec = pf_record(docctx);
    for (int k = 0; k < 2; k++) out->moved[k] = pf_number(docctx, rec, g_atom_moved[k]);
    out->serial = (uint64_t)pf_number(docctx, rec, g_atom_serial);
    JS_FreeValue(docctx, rec);
    return true;
}

JSValue painted_frame_object(JSContext *docctx)
{
    JSValue rec = pf_record(docctx), v = JS_GetProperty(docctx, rec, g_atom_frame);

    JS_FreeValue(docctx, rec);
    return v;
}

const DocumentPaintFrame *painted_frame_of(JSValueConst v)
{
    DCHECK(JS_GetClassID(v) == g_class, "a painted frame was asked of an object that is not one");
    return JS_GetOpaque(v, g_class);
}

const DocumentPaintFrame *painted_frame_last(JSContext *docctx)
{
    JSValue v = painted_frame_object(docctx);
    const DocumentPaintFrame *f = NULL;

    if (JS_IsNull(v)) return NULL;
    DCHECK(JS_GetClassID(v) == g_class,
           "a painted-frame record holds something that is not a frame — only painted_frame_publish writes it");
    f = JS_GetOpaque(v, g_class);
    DCHECK(f != NULL, "a frame object on a document's painted-frame record carries no frame, so a world that "
                      "painted would read as one that never did");
    /* The record still holds the object, so the frame outlives this reference until the next publish. */
    JS_FreeValue(docctx, v);
    return f;
}

void painted_frame_init(JSContext *ctx)
{
    JSClassDef def = { "DocumentPaintFrame", .record = &DOCUMENT_PAINT_FRAME_LAYOUT };

    DCHECK(g_rt == NULL, "painted_frame_init ran twice — one declaration per agent");
    g_rt = JS_GetRuntime(ctx);
    JS_NewClassID(g_rt, &g_class);
    CHECK(JS_NewClass(g_rt, g_class, &def) == 0, "the painted frame's class could not be declared");
    g_atom_frame = JS_NewAtom(ctx, "paintedFrame");
    g_atom_moved[0] = JS_NewAtom(ctx, "movedX");
    g_atom_moved[1] = JS_NewAtom(ctx, "movedY");
    g_atom_serial = JS_NewAtom(ctx, "serial");
    CHECK(g_atom_frame != JS_ATOM_NULL && g_atom_moved[0] != JS_ATOM_NULL && g_atom_moved[1] != JS_ATOM_NULL &&
              g_atom_serial != JS_ATOM_NULL,
          "the painted-frame keys could not be interned");
    g_slot = realm_value_declare(ctx, "HTML §8.1.7.3 step 22: a document's last painted frame");
    agent_state_ptr("painted_frame", &g_rt, "the runtime the painted-frame realm-value slot was declared in");
    agent_state_class("painted_frame", &g_class, "the class a published frame is held by");
    agent_state_atom("painted_frame", &g_atom_frame, "the per-realm record's key");
    agent_state_atom("painted_frame", &g_atom_moved[0], "the per-realm record's place on the x axis");
    agent_state_atom("painted_frame", &g_atom_moved[1], "the per-realm record's place on the y axis");
    agent_state_atom("painted_frame", &g_atom_serial, "the per-realm record's serial");
    agent_state_realm_slot("painted_frame", &g_slot, "the per-realm slot a document's last painted frame lives in");
    realm_declare_intrinsic(painted_frame_install);
}

void painted_frame_install(JSContext *ctx)
{
    JSValue rec;

    DCHECK(g_rt != NULL, "a realm asked for its painted-frame record before the component was declared");
    /* Built with the realm, so the record is the pre-boot baseline's and a publish is captured by the running
       flow's COW delta. Null is "no rendering opportunity has painted this document". */
    rec = JS_NewObjectProto(ctx, JS_NULL);
    CHECK(!JS_IsException(rec), "a document's painted-frame record could not be allocated");
    JS_SetProperty(ctx, rec, g_atom_frame, JS_NULL);
    pf_place(ctx, rec, (const double[2]){ 0.0, 0.0 }, 0);
    realm_value_set(ctx, g_slot, rec);
}

void painted_frame_free(JSRuntime *rt)
{
    DCHECK(g_rt != NULL, "the painted frame was released in an agent that never declared it");
    DCHECK(g_rt == rt, "the painted frame was released against a runtime other than the one it was declared in");
    /* The records and the frames they hold are the realms' — each goes with its context. */
    JS_FreeAtomRT(rt, g_atom_frame);
    JS_FreeAtomRT(rt, g_atom_moved[0]);
    JS_FreeAtomRT(rt, g_atom_moved[1]);
    JS_FreeAtomRT(rt, g_atom_serial);
    g_atom_frame = g_atom_moved[0] = g_atom_moved[1] = g_atom_serial = JS_ATOM_NULL;
    g_slot = JS_INVALID_CLASS_ID;
    g_class = 0;
    g_rt = NULL;
}
