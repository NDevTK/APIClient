/* A document's last painted frame — see core/paint/painted_frame.h. */
#include "check.h"
#include "quickjs.h"
#include "core/agent_state.h"
#include "core/frame/viewport.h"
#include "core/input/person_scroll.h"
#include "core/realm.h"
#include "core/paint/document_paint.h"
#include "core/paint/painted_frame.h"

static JSClassID  g_class;                          /* a published frame: its opaque is the DocumentPaintFrame */
static JSClassID  g_slot = JS_INVALID_CLASS_ID;      /* the per-realm record (a baseline object) */
static JSAtom     g_atom_frame = JS_ATOM_NULL;
static JSAtom     g_atom_scroll, g_atom_serial;      /* the scroll positions it is shown at, and its serial */
static JSAtom     g_atom_title;                      /* what its tab shows */
static JSAtom     g_atom_wheels;                     /* the person's wheels it is after */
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

/* The frame of `rec` is shown at `scroll`, an ArrayBuffer of `double (*)[2]` or null, which the record takes. */
static void pf_show(JSContext *docctx, JSValueConst rec, JSValue scroll, uint64_t serial, uint32_t wheels)
{
    CHECK(!JS_IsException(scroll), "a document's scroll positions could not be held beside its painted frame");
    JS_SetProperty(docctx, rec, g_atom_scroll, scroll);
    JS_SetProperty(docctx, rec, g_atom_serial, JS_NewFloat64(docctx, (double)serial));
    JS_SetProperty(docctx, rec, g_atom_wheels, JS_NewUint32(docctx, wheels));
}

/* The frame `rec` holds is of docctx's document as it stands. */
static void pf_show_now(JSContext *docctx, JSValueConst rec, JSValue scroll, uint64_t serial)
{
    pf_show(docctx, rec, scroll, serial, person_scroll_wheels(docctx));
    person_scroll_painted(docctx);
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
    pf_show_now(docctx, rec, JS_NULL, document_paint_serial(f));
    JS_FreeValue(docctx, rec);
}

void painted_frame_scroll(JSContext *docctx, const double (*scroll)[2], size_t n)
{
    JSValue rec = pf_record(docctx);

    DCHECK(painted_frame_last(docctx) != NULL, "a document no frame was painted of was scrolled in its frame's place");
    pf_show_now(docctx, rec, JS_NewArrayBufferCopy(docctx, (const uint8_t *)scroll, n * sizeof *scroll),
                document_paint_serial_next());
    JS_FreeValue(docctx, rec);
}

void painted_frame_titled(JSContext *docctx, const char *title, size_t n)
{
    JSValue rec = pf_record(docctx), v = JS_NewStringLen(docctx, title, n);

    CHECK(!JS_IsException(v), "a document's title could not be held beside its painted frame");
    JS_SetProperty(docctx, rec, g_atom_title, v);
    JS_FreeValue(docctx, rec);
}

const char *painted_frame_title(JSContext *docctx, size_t *n)
{
    JSValue rec = pf_record(docctx), v = JS_GetProperty(docctx, rec, g_atom_title);
    const char *title = JS_ToCStringLen(docctx, n, v);

    CHECK(title != NULL, "a painted-frame record's title could not be read");
    JS_FreeValue(docctx, v);
    JS_FreeValue(docctx, rec);
    return title;
}

bool painted_frame_shown(JSContext *docctx, PaintedFrame *out)
{
    JSValue rec, scroll, serial, wheels;
    double number = 0.0;
    size_t bytes;

    out->frame = painted_frame_last(docctx);
    if (out->frame == NULL) return false;
    rec = pf_record(docctx);
    /* The record still holds the buffer, whose bytes nothing writes again. */
    scroll = JS_GetProperty(docctx, rec, g_atom_scroll);
    out->scroll = JS_IsNull(scroll) ? NULL : (const double (*)[2])JS_GetArrayBuffer(docctx, &bytes, scroll);
    CHECK(JS_IsNull(scroll) || (out->scroll != NULL && bytes == document_paint_scroll_n(out->frame) * sizeof *out->scroll),
          "a painted-frame record's scroll positions are not one for its window and each scroll container of its frame");
    serial = JS_GetProperty(docctx, rec, g_atom_serial);
    CHECK(JS_IsNumber(serial) && JS_ToFloat64(docctx, &number, serial) == 0, "a painted-frame record's serial is no number");
    out->serial = (uint64_t)number;
    out->window_at = document_paint_window_at(out->frame, out->scroll);
    if (person_scroll_ahead(docctx)) out->window_at = viewport_window_scroll(docctx, true);
    /* A wheel that moved nothing paints nothing: where the window stands is after every wheel of it. */
    wheels = JS_GetProperty(docctx, rec, g_atom_wheels);
    CHECK(JS_ToUint32(docctx, &out->wheels, wheels) == 0, "a painted-frame record's wheels are no number");
    JS_FreeValue(docctx, wheels);
    if (out->window_at == viewport_window_scroll(docctx, true))
        out->wheels = person_scroll_wheels(docctx);
    JS_FreeValue(docctx, serial);
    JS_FreeValue(docctx, scroll);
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
    g_atom_scroll = JS_NewAtom(ctx, "scroll");
    g_atom_serial = JS_NewAtom(ctx, "serial");
    g_atom_wheels = JS_NewAtom(ctx, "wheels");
    g_atom_title = JS_NewAtom(ctx, "title");
    CHECK(g_atom_frame != JS_ATOM_NULL && g_atom_scroll != JS_ATOM_NULL &&
              g_atom_serial != JS_ATOM_NULL && g_atom_wheels != JS_ATOM_NULL && g_atom_title != JS_ATOM_NULL,
          "the painted-frame keys could not be interned");
    g_slot = realm_value_declare(ctx, "HTML §8.1.7.3 step 22: a document's last painted frame");
    agent_state_ptr("painted_frame", &g_rt, "the runtime the painted-frame realm-value slot was declared in");
    agent_state_class("painted_frame", &g_class, "the class a published frame is held by");
    agent_state_atom("painted_frame", &g_atom_frame, "the per-realm record's key");
    agent_state_atom("painted_frame", &g_atom_scroll, "the per-realm record's scroll positions");
    agent_state_atom("painted_frame", &g_atom_serial, "the per-realm record's serial");
    agent_state_atom("painted_frame", &g_atom_title, "the per-realm record's title");
    agent_state_atom("painted_frame", &g_atom_wheels, "the per-realm record's wheels");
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
    JS_SetProperty(ctx, rec, g_atom_title, JS_NewString(ctx, ""));
    pf_show(ctx, rec, JS_NULL, 0, 0);
    realm_value_set(ctx, g_slot, rec);
}

void painted_frame_free(JSRuntime *rt)
{
    DCHECK(g_rt != NULL, "the painted frame was released in an agent that never declared it");
    DCHECK(g_rt == rt, "the painted frame was released against a runtime other than the one it was declared in");
    /* The records and the frames they hold are the realms' — each goes with its context. */
    JS_FreeAtomRT(rt, g_atom_frame);
    JS_FreeAtomRT(rt, g_atom_scroll);
    JS_FreeAtomRT(rt, g_atom_serial);
    JS_FreeAtomRT(rt, g_atom_wheels);
    JS_FreeAtomRT(rt, g_atom_title);
    g_atom_title = JS_ATOM_NULL;
    g_atom_frame = g_atom_scroll = g_atom_serial = g_atom_wheels = JS_ATOM_NULL;
    g_slot = JS_INVALID_CLASS_ID;
    g_class = 0;
    g_rt = NULL;
}
