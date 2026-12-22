/* Streams §4.7 ReadableByteStreamController, §4.8 ReadableStreamBYOBRequest, §4.5's `read(view, options)` and
   §4.9.5's abstract operations. The BYOB reader's class is readable_stream.c's, since it and the default reader
   are one record.

   The byte queue holds ranges (a buffer, an offset, a length) and the pending pull-intos the descriptors that
   BYOB reads and automatic allocation make. Both are arrays of null-prototype objects: a flow's writes to them
   are property writes, which its delta captures and a park carries, and a read of one cannot reach a getter of
   the page's.

   Every buffer that enters or leaves is transferred (§8.3), so a page that reads its view after giving it away
   finds it detached. */
#include <math.h>
#include <string.h>

#include "check.h"
#include "quickjs.h"
#include "quickjs-step.h"
#include "core/idl_args.h"
#include "core/realm.h"
#include "solver/cow.h"
#include "solver/c_alloc.h"
#include "solver/concolic.h"   /* §4.5's `min` may be an unknown, which forks (BR_STEP4_OP) */
#include "core/streams/stream_work.h"
#include "core/streams/readable_stream.h"
#include "core/streams/readable_stream_impl.h"
#include "core/agent_state.h"
#include "core/streams/readable_byte_stream.h"

/* §4.7's controller, with the standard's four flags. */
typedef struct {
    JSValue stream;
    JSValue pull_fn;          /* the page's `pull`, or JS_UNDEFINED */
    JSValue cancel_fn;        /* the page's `cancel`, or JS_UNDEFINED */
    JSValue source;           /* the receiver §4.9.5 invokes them on */
    JSValue queue;            /* an Array of readable byte stream queue entries */
    JSValue pending;          /* an Array of pull-into descriptors */
    JSValue byob_request;     /* §4.8's object, or JS_UNDEFINED for the spec's null */
    double  hwm;              /* [[strategyHWM]] */
    double  queue_total;      /* [[queueTotalSize]], in bytes */
    uint64_t auto_alloc;      /* [[autoAllocateChunkSize]], 0 meaning undefined */
    uint32_t qhead;           /* how many queue entries have left */
    uint32_t phead;           /* how many pull-into descriptors have been shifted */
    uint8_t started;
    uint8_t pulling;
    uint8_t pull_again;
    uint8_t close_requested;
} ByteCtrlData;

/* §4.8's BYOB request. Once invalidated, `controller` is undefined and `view` null. */
typedef struct {
    JSValue controller;
    JSValue view;
} ByobReqData;

static JSClassID g_bctrl_class, g_byobreq_class;
static JSRuntime *g_bs_rt;
static int g_bctrl_stepids[3] = { -1, -1, -1 };
static int g_byobreq_stepids[4] = { -1, -1, -1, -1 };
/* The operations of ReadableByteCtrlOp as functions, one set per realm, since a function runs in the realm that
   made it. */
static JSClassID g_byte_ctrl_fn_slot[RBC_N];
static int g_byte_rxn_stepids[4] = { -1, -1, -1, -1 };
static int g_byob_read_stepid = -1;

/* The finalizers and marks take the record by JS_GetAnyOpaque: the agent's release zeroes the class ids before
   the last collection, which would then find no record by class. The accessors below ask by class, which is the
   brand check. */
static void bctrl_finalizer(JSRuntime *rt, JSValue val)
{
    JSClassID id;
    ByteCtrlData *c = JS_GetAnyOpaque(val, &id);
    if (!c) return;
    JS_FreeValueRT(rt, c->stream);
    JS_FreeValueRT(rt, c->pull_fn);
    JS_FreeValueRT(rt, c->cancel_fn);
    JS_FreeValueRT(rt, c->source);
    JS_FreeValueRT(rt, c->queue);
    JS_FreeValueRT(rt, c->pending);
    JS_FreeValueRT(rt, c->byob_request);
    c_free_record(c);
}

static void bctrl_gc_mark(JSRuntime *rt, JSValueConst val, JS_MarkFunc *mark_func)
{
    JSClassID id;
    ByteCtrlData *c = JS_GetAnyOpaque(val, &id);
    if (!c) return;
    JS_MarkValue(rt, c->stream, mark_func);
    JS_MarkValue(rt, c->pull_fn, mark_func);
    JS_MarkValue(rt, c->cancel_fn, mark_func);
    JS_MarkValue(rt, c->source, mark_func);
    JS_MarkValue(rt, c->queue, mark_func);
    JS_MarkValue(rt, c->pending, mark_func);
    JS_MarkValue(rt, c->byob_request, mark_func);
}

static void byobreq_finalizer(JSRuntime *rt, JSValue val)
{
    JSClassID id;
    ByobReqData *q = JS_GetAnyOpaque(val, &id);
    if (!q) return;
    JS_FreeValueRT(rt, q->controller);
    JS_FreeValueRT(rt, q->view);
    c_free_record(q);
}

static void byobreq_gc_mark(JSRuntime *rt, JSValueConst val, JS_MarkFunc *mark_func)
{
    JSClassID id;
    ByobReqData *q = JS_GetAnyOpaque(val, &id);
    if (!q) return;
    JS_MarkValue(rt, q->controller, mark_func);
    JS_MarkValue(rt, q->view, mark_func);
}

/* The owned values of each record, the ones its finalizer frees. The capture is in the accessor, so a flow that
   has reached a record may write it. */
#define BS_OFF(T, f) (uint16_t)offsetof(T, f)
#define BS_NVAL(a)   (int)(sizeof(a) / sizeof((a)[0]))
static const uint16_t BCTRL_VALS[] = {
    BS_OFF(ByteCtrlData, stream), BS_OFF(ByteCtrlData, pull_fn), BS_OFF(ByteCtrlData, cancel_fn),
    BS_OFF(ByteCtrlData, source), BS_OFF(ByteCtrlData, queue), BS_OFF(ByteCtrlData, pending),
    BS_OFF(ByteCtrlData, byob_request),
};
static const CowRecord BCTRL_REC = { sizeof(ByteCtrlData), BCTRL_VALS, BS_NVAL(BCTRL_VALS) };

static const uint16_t BYOBREQ_VALS[] = {
    BS_OFF(ByobReqData, controller), BS_OFF(ByobReqData, view),
};
static const CowRecord BYOBREQ_REC = { sizeof(ByobReqData), BYOBREQ_VALS, BS_NVAL(BYOBREQ_VALS) };

static ByteCtrlData *bctrl_of(JSValueConst v)
{
    ByteCtrlData *c = g_bctrl_class ? JS_GetOpaque(v, g_bctrl_class) : NULL;
    if (c) cow_capture_host_record(v, c, &BCTRL_REC);
    return c;
}

static ByobReqData *byobreq_of(JSValueConst v)
{
    ByobReqData *q = g_byobreq_class ? JS_GetOpaque(v, g_byobreq_class) : NULL;
    if (q) cow_capture_host_record(v, q, &BYOBREQ_REC);
    return q;
}

/* An owned slot is written through these: the new value is stored before the old one is freed, so a collection
   never sees a freed slot. A mint fills its record directly, before JS_SetOpaque makes it reachable. */
/* The caller's file and line go down, so that a failed assert names the write. */
static void bc_set_at(JSContext *ctx, JSValueConst owner, ByteCtrlData *c, JSValue *slot, JSValue v,
                      const char *file, int line)
{
    cow_record_set_at(ctx, owner, c, &BCTRL_REC, slot, v, file, line);
}
static void bq_set_at(JSContext *ctx, JSValueConst owner, ByobReqData *q, JSValue *slot, JSValue v,
                      const char *file, int line)
{
    cow_record_set_at(ctx, owner, q, &BYOBREQ_REC, slot, v, file, line);
}
#define bc_set(ctx_, owner_, c_, slot_, v_) bc_set_at((ctx_), (owner_), (c_), (slot_), (v_), __FILE__, __LINE__)
#define bq_set(ctx_, owner_, q_, slot_, v_) bq_set_at((ctx_), (owner_), (q_), (slot_), (v_), __FILE__, __LINE__)

bool readable_byte_ctrl_is(JSValueConst v)
{
    return g_bctrl_class != 0 && JS_GetOpaque(v, g_bctrl_class) != NULL;
}

/* The fields of the two structs: a queue entry has the first three, a pull-into descriptor all of them. */

static const char *const Q_BUFFER = "buffer";
static const char *const Q_OFFSET = "byteOffset";
static const char *const Q_LENGTH = "byteLength";
static const char *const D_BUFLEN = "bufferByteLength";
static const char *const D_FILLED = "bytesFilled";
static const char *const D_MINFILL = "minimumFill";
static const char *const D_ELEM   = "elementSize";
static const char *const D_VIEW   = "viewType";
static const char *const D_READER = "readerType";

/* A pull-into descriptor's reader type. A released reader leaves "none", and what is then written goes to the
   queue. */
enum { RT_DEFAULT = 0, RT_BYOB, RT_NONE };

static double rec_num(JSContext *ctx, JSValueConst rec, const char *name)
{
    JSValue v = JS_GetPropertyStr(ctx, rec, name);
    double x = 0;
    JS_ToFloat64(ctx, &x, v);
    JS_FreeValue(ctx, v);
    return x;
}

static void rec_set(JSContext *ctx, JSValueConst rec, const char *name, double x)
{
    JS_SetPropertyStr(ctx, rec, name, JS_NewFloat64(ctx, x));
}

static JSValue rec_obj(JSContext *ctx, JSValueConst rec, const char *name)   /* owned */
{
    return JS_GetPropertyStr(ctx, rec, name);
}

static uint32_t arr_len(JSContext *ctx, JSValueConst a)
{
    JSValue v = JS_GetPropertyStr(ctx, a, "length");
    uint32_t n = 0;
    JS_ToUint32(ctx, &n, v);
    JS_FreeValue(ctx, v);
    return n;
}

static void arr_push(JSContext *ctx, JSValueConst a, JSValue v)   /* takes `v` */
{
    JS_DefinePropertyValueUint32(ctx, a, arr_len(ctx, a), v, JS_PROP_C_W_E);
}

/* §8.3's TransferArrayBuffer: detaches `buf` (borrowed) and answers a new buffer with its bytes, or throws the
   TypeError of one that is shared or detached. */

/* Named residual. Not covered: the unknown bytes of a buffer. The engine records which bytes are unknown input
   beside the storage (js_ab_spans in engine/qjs), and here, in byte_enqueue_cloned, in byte_fill_from_queue and
   in readable_byte_clone_as_uint8 only the example bytes are copied. Next diff builds: an entry of
   quickjs-step.h that moves a buffer's storage with its spans, and one that copies a range with them
   (js_ab_spans_copy). Absence shows as: the output of TextEncoder.encode over an unknown, read back through a
   byte stream, is a known string, so nothing the page does with it forks. */
static JSValue byte_transfer(JSContext *ctx, JSValueConst buf)
{
    size_t len = 0;
    uint8_t *p;
    JSValue nb;

    if (!JS_IsArrayBuffer(buf))
        return JS_ThrowTypeError(ctx, "a byte stream's buffer must be a transferable ArrayBuffer");
    p = JS_GetArrayBuffer(ctx, &len, buf);
    if (!p) return JS_EXCEPTION;
    nb = JS_NewArrayBufferCopy(ctx, p, len);
    if (JS_IsException(nb)) return nb;
    JS_DetachArrayBuffer(ctx, buf);
    return nb;
}

/* step_construct_run's operands: the constructor and « buffer, byteOffset, length ». */
#define BYTE_VIEW_CB_SLOTS (1 + 3)
typedef JSValue ByteViewCb[BYTE_VIEW_CB_SLOTS];

/* ! Construct(ctor, « buffer, byteOffset, length ») with the realm's intrinsic constructor. `view_type` is a
   JSTypedArrayEnum, whose view is built at once, or negative for %DataView%, a step machine, which is built by
   a construct request. `phase` and `cb` are the calling machine's. Returns JS_STEP_CONSTRUCT (return it), or 0
   with *pout set, JS_EXCEPTION for a failure. */
static int byte_view_run(JSContext *ctx, uint8_t *phase, JSValue *cb, int cb_cap, int view_type,
                         JSValueConst buffer, double offset, double len, JSValue in,
                         JSValue *pout, JSValue **out_cb, int *out_argc)
{
    JSValueConst argv[3];
    JSValue o, l, ctor;
    int r;

    DCHECK(cb_cap >= BYTE_VIEW_CB_SLOTS,
           "a view construction was handed a buffer narrower than « buffer, byteOffset, length » — declare it "
           "ByteViewCb rather than counting the slots");

    /* The operands crossed the suspension in `cb`. */
    if (*phase != 0) {
        DCHECK(view_type < 0,
               "a typed-array view construction resumed — only the %DataView% arm has a request to park on");
        r = step_construct_run(ctx, phase, cb, cb_cap, JS_UNDEFINED, 3, NULL, in, pout, out_cb, out_argc);
        DCHECK(r == 0, "a %DataView% construct request resumed into something other than its answer");
        return r;
    }
    if (view_type >= 0) {
        JS_FreeValue(ctx, in);
        o = JS_NewFloat64(ctx, offset);
        l = JS_NewFloat64(ctx, len);
        argv[0] = buffer;
        argv[1] = o;
        argv[2] = l;
        *pout = JS_NewTypedArray(ctx, 3, argv, (JSTypedArrayEnum)view_type);
        JS_FreeValue(ctx, o);
        JS_FreeValue(ctx, l);
        return 0;
    }
    ctor = JS_GetClassCtor(ctx, JS_CLASS_DATAVIEW);
    o = JS_NewFloat64(ctx, offset);
    l = JS_NewFloat64(ctx, len);
    argv[0] = buffer;
    argv[1] = o;
    argv[2] = l;
    /* The request buffer holds its own references. */
    r = step_construct_run(ctx, phase, cb, cb_cap, ctor, 3, argv, in, pout, out_cb, out_argc);
    JS_FreeValue(ctx, ctor);
    JS_FreeValue(ctx, o);
    JS_FreeValue(ctx, l);
    DCHECK(r == JS_STEP_CONSTRUCT, "the %DataView% construct request answered without parking");
    return r;
}

/* The same for a site that names %Uint8Array%, which never parks. */
static JSValue byte_uint8_view(JSContext *ctx, JSValueConst buffer, double offset, double len)
{
    uint8_t phase = 0;
    ByteViewCb cb;
    JSValue out = JS_UNDEFINED, *ocb = NULL;
    int oargc = 0, i, r;

    STEP_CB_FOREACH(cb, i) cb[i] = JS_UNDEFINED;
    r = byte_view_run(ctx, &phase, STEP_CB(cb), (int)JS_TYPED_ARRAY_UINT8, buffer, offset, len,
                      JS_UNDEFINED, &out, &ocb, &oargc);
    DCHECK(r == 0, "a %Uint8Array% view construction parked — only the %DataView% arm has a request to park on");
    return out;
}

/* An ArrayBufferView's buffer (owned), byte offset, byte length, element size, and type as a JSTypedArrayEnum
   or -1 for a DataView. A TypeError for any other value and for a view whose buffer is detached or too short. */
static JSValue byte_view_parts(JSContext *ctx, JSValueConst view, double *poff, double *plen,
                               double *pelem, int *pview_type)
{
    size_t off = 0, len = 0, bpe = 1;
    JSValue buf;
    int vt = JS_GetTypedArrayType(view);

    if (vt >= 0) {
        buf = JS_GetTypedArrayBuffer(ctx, view, &off, &len, &bpe);
    } else if (JS_IsDataView(view)) {
        buf = JS_GetArrayBufferView(ctx, view, &off, &len);
        bpe = 1;
    } else {
        return JS_ThrowTypeError(ctx, "not an ArrayBufferView");
    }
    if (JS_IsException(buf)) return buf;
    *poff = (double)off;
    *plen = (double)len;
    *pelem = (double)bpe;
    *pview_type = vt;
    return buf;
}

/* §4.9.5's ReadableByteStreamControllerInvalidateBYOBRequest. */
static void byte_invalidate_byob(JSContext *ctx, JSValueConst ctrl, ByteCtrlData *c)
{
    ByobReqData *q;

    if (JS_IsUndefined(c->byob_request)) return;
    q = byobreq_of(c->byob_request);
    DCHECK(q != NULL, "a byte controller held something that is not a ReadableStreamBYOBRequest");
    if (q) {
        bq_set(ctx, c->byob_request, q, &q->controller, JS_UNDEFINED);
        bq_set(ctx, c->byob_request, q, &q->view, JS_NULL);
    }
    bc_set(ctx, ctrl, c, &c->byob_request, JS_UNDEFINED);
}

/* §4.9.5's ReadableByteStreamControllerClearPendingPullIntos. */
static void byte_clear_pending(JSContext *ctx, JSValueConst ctrl, ByteCtrlData *c)
{
    JSValue list;

    byte_invalidate_byob(ctx, ctrl, c);
    list = JS_NewArray(ctx);
    CHECK(!JS_IsException(list), "a byte stream's pull-into list could not be allocated");
    bc_set(ctx, ctrl, c, &c->pending, list);
    c->phead = 0;
}

/* §8.1's ResetQueue. */
static void byte_reset_queue(JSContext *ctx, JSValueConst ctrl, ByteCtrlData *c)
{
    JSValue q = JS_NewArray(ctx);

    CHECK(!JS_IsException(q), "a byte stream's queue could not be allocated");
    bc_set(ctx, ctrl, c, &c->queue, q);
    c->qhead = 0;
    c->queue_total = 0;
}

/* §4.9.5's ReadableByteStreamControllerShiftPendingPullInto. The caller owns the descriptor. */
static JSValue byte_shift_pending(JSContext *ctx, ByteCtrlData *c)
{
    JSValue d;

    DCHECK(JS_IsUndefined(c->byob_request), "a pull-into was shifted while a BYOB request still named it");
    DCHECK(c->phead < arr_len(ctx, c->pending), "a pull-into was shifted off an empty list");
    d = JS_GetPropertyUint32(ctx, c->pending, c->phead);
    JS_DefinePropertyValueUint32(ctx, c->pending, c->phead, JS_UNDEFINED, JS_PROP_C_W_E);
    c->phead++;
    return d;
}

static uint32_t byte_pending_n(JSContext *ctx, ByteCtrlData *c)
{
    return arr_len(ctx, c->pending) - c->phead;
}

static uint32_t byte_queue_n(JSContext *ctx, ByteCtrlData *c)
{
    return arr_len(ctx, c->queue) - c->qhead;
}

/* Owned by the caller; it stays in the list. */
static JSValue byte_first_pending(JSContext *ctx, ByteCtrlData *c)
{
    DCHECK(byte_pending_n(ctx, c) > 0, "the first pull-into of an empty list was asked for");
    return JS_GetPropertyUint32(ctx, c->pending, c->phead);
}

/* §4.9.5's ReadableByteStreamControllerEnqueueChunkToQueue. Takes `buffer`. */
static int byte_enqueue_chunk(JSContext *ctx, ByteCtrlData *c, JSValue buffer, double off, double len)
{
    JSValue e = JS_NewObjectProto(ctx, JS_NULL);

    if (JS_IsException(e)) { JS_FreeValue(ctx, buffer); return -1; }
    JS_DefinePropertyValueStr(ctx, e, Q_BUFFER, buffer, JS_PROP_C_W_E);
    JS_DefinePropertyValueStr(ctx, e, Q_OFFSET, JS_NewFloat64(ctx, off), JS_PROP_C_W_E);
    JS_DefinePropertyValueStr(ctx, e, Q_LENGTH, JS_NewFloat64(ctx, len), JS_PROP_C_W_E);
    arr_push(ctx, c->queue, e);
    c->queue_total += len;
    return 0;
}

/* §4.9.5's ReadableByteStreamControllerEnqueueClonedChunkToQueue, over a copy of the range. Returns -1 with the
   exception live, and the caller errors the controller with it. */
static int byte_enqueue_cloned(JSContext *ctx, ByteCtrlData *c, JSValueConst buffer, double off, double len)
{
    size_t blen = 0;
    uint8_t *p = JS_GetArrayBuffer(ctx, &blen, buffer);
    JSValue nb;

    if (!p) return -1;
    CHECK(off >= 0 && len >= 0 && off + len <= (double)blen,
          "a byte stream cloned a range that is not inside its buffer");
    nb = JS_NewArrayBufferCopy(ctx, p + (size_t)off, (size_t)len);
    if (JS_IsException(nb)) return -1;
    return byte_enqueue_chunk(ctx, c, nb, 0, len);
}

/* §4.9.5's ReadableByteStreamControllerEnqueueDetachedPullIntoToQueue: the bytes already written for a released
   reader become queue bytes. */
static int byte_enqueue_detached(JSContext *ctx, ByteCtrlData *c, JSValueConst dsc)
{
    double filled = rec_num(ctx, dsc, D_FILLED);
    int r = 0;

    DCHECK((int)rec_num(ctx, dsc, D_READER) == RT_NONE,
           "a pull-into with a live reader was enqueued to the queue as detached");
    if (filled > 0) {
        JSValue buf = rec_obj(ctx, dsc, Q_BUFFER);
        r = byte_enqueue_cloned(ctx, c, buf, rec_num(ctx, dsc, Q_OFFSET), filled);
        JS_FreeValue(ctx, buf);
    }
    if (r == 0) JS_FreeValue(ctx, byte_shift_pending(ctx, c));
    return r;
}

/* §4.9.5's ReadableByteStreamControllerFillPullIntoDescriptorFromQueue. `*pready` is its `ready`. */
static int byte_fill_from_queue(JSContext *ctx, ByteCtrlData *c, JSValueConst dsc, bool *pready)
{
    double filled = rec_num(ctx, dsc, D_FILLED);
    double blen   = rec_num(ctx, dsc, Q_LENGTH);
    double elem   = rec_num(ctx, dsc, D_ELEM);
    double minf   = rec_num(ctx, dsc, D_MINFILL);
    double doff   = rec_num(ctx, dsc, Q_OFFSET);
    double room   = blen - filled;
    double maxcopy = c->queue_total < room ? c->queue_total : room;
    double maxfilled = filled + maxcopy;
    double remain = maxcopy;
    double maxaligned = maxfilled - fmod(maxfilled, elem);
    JSValue dbuf;
    uint8_t *dp;
    size_t dcap = 0;

    DCHECK(JS_IsUndefined(c->byob_request), "a pull-into was filled while a BYOB request still named it");
    DCHECK(filled < minf, "a pull-into already past its minimum fill was filled again");
    *pready = false;
    if (maxaligned >= minf) {
        /* A descriptor short of its minimum fill stays at the head of the list for the source to go on filling. */
        remain = maxaligned - filled;
        *pready = true;
    }
    dbuf = rec_obj(ctx, dsc, Q_BUFFER);
    dp = JS_GetArrayBuffer(ctx, &dcap, dbuf);
    if (!dp) { JS_FreeValue(ctx, dbuf); return -1; }
    /* The descriptor may be from before a fork, so the flow's delta records its buffer before the copies below
       write it. */
    cow_capture_buffer(ctx, dbuf);
    while (remain > 0) {
        JSValue head = JS_GetPropertyUint32(ctx, c->queue, c->qhead);
        double hoff = rec_num(ctx, head, Q_OFFSET);
        double hlen = rec_num(ctx, head, Q_LENGTH);
        double n = remain < hlen ? remain : hlen;
        double dest = doff + filled;
        JSValue hbuf = rec_obj(ctx, head, Q_BUFFER);
        size_t scap = 0;
        uint8_t *sp = JS_GetArrayBuffer(ctx, &scap, hbuf);

        /* §8.3's CanCopyDataBlockBytes, which §4.9.5 tells a user agent to check always. */
        CHECK(sp != NULL && sp != dp, "a byte stream copied a queue entry into the buffer it came from");
        CHECK(dest >= 0 && n >= 0 && dest + n <= (double)dcap && hoff >= 0 && hoff + n <= (double)scap,
              "a byte stream's queue copy left the bounds of one of its buffers");
        memcpy(dp + (size_t)dest, sp + (size_t)hoff, (size_t)n);
        JS_FreeValue(ctx, hbuf);
        if (hlen == n) {
            JS_DefinePropertyValueUint32(ctx, c->queue, c->qhead, JS_UNDEFINED, JS_PROP_C_W_E);
            c->qhead++;
        } else {
            rec_set(ctx, head, Q_OFFSET, hoff + n);
            rec_set(ctx, head, Q_LENGTH, hlen - n);
        }
        JS_FreeValue(ctx, head);
        c->queue_total -= n;
        filled += n;
        rec_set(ctx, dsc, D_FILLED, filled);
        remain -= n;
    }
    JS_FreeValue(ctx, dbuf);
    if (!*pready) {
        DCHECK(c->queue_total == 0, "a pull-into stopped short of its minimum fill with bytes still queued");
        DCHECK(filled < minf, "a pull-into reported not-ready past its minimum fill");
    }
    return 0;
}

/* §4.9.5's ReadableByteStreamControllerProcessPullIntoDescriptorsUsingQueue. Answers an array of the
   descriptors that filled, in order, for the caller to commit. */
static JSValue byte_process_pending(JSContext *ctx, ByteCtrlData *c)
{
    JSValue filled = JS_NewArray(ctx);

    if (JS_IsException(filled)) return filled;
    DCHECK(!c->close_requested, "pending pull-intos were filled from the queue of a closing byte stream");
    while (byte_pending_n(ctx, c) > 0) {
        JSValue dsc;
        bool ready = false;

        if (c->queue_total == 0) break;
        dsc = byte_first_pending(ctx, c);
        if (byte_fill_from_queue(ctx, c, dsc, &ready) < 0) {
            JS_FreeValue(ctx, dsc);
            JS_FreeValue(ctx, filled);
            return JS_EXCEPTION;
        }
        if (!ready) { JS_FreeValue(ctx, dsc); break; }
        JS_FreeValue(ctx, byte_shift_pending(ctx, c));
        arr_push(ctx, filled, dsc);
    }
    return filled;
}

/* §4.9.5's ReadableByteStreamControllerConvertPullIntoDescriptor: transfers the descriptor's buffer and answers a
   view of its own type over the bytes written. As byte_view_run, which it parks in for a DataView. `phase` must
   be a byte the caller uses for nothing else: it is what stops a resume from transferring the buffer again. */
static int byte_convert_pull_into_run(JSContext *ctx, uint8_t *phase, JSValue *cb, int cb_cap,
                                      JSValueConst dsc, JSValue in, JSValue *pout,
                                      JSValue **out_cb, int *out_argc)
{
    int vt = (int)rec_num(ctx, dsc, D_VIEW);
    double filled, elem;
    JSValue buf, nb;
    int r;

    if (*phase != 0)
        return byte_view_run(ctx, phase, cb, cb_cap, vt, JS_UNDEFINED, 0, 0, in, pout, out_cb, out_argc);

    filled = rec_num(ctx, dsc, D_FILLED);
    elem   = rec_num(ctx, dsc, D_ELEM);
    buf    = rec_obj(ctx, dsc, Q_BUFFER);
    DCHECK(filled <= rec_num(ctx, dsc, Q_LENGTH), "a pull-into was filled past the room it declared");
    DCHECK(fmod(filled, elem) == 0, "a pull-into was converted at a fill that is not a whole number of elements");
    nb = byte_transfer(ctx, buf);
    JS_FreeValue(ctx, buf);
    if (JS_IsException(nb)) {
        JS_FreeValue(ctx, in);
        *pout = JS_EXCEPTION;
        return 0;
    }
    JS_SetPropertyStr(ctx, dsc, Q_BUFFER, JS_DupValue(ctx, nb));
    r = byte_view_run(ctx, phase, cb, cb_cap, vt, nb, rec_num(ctx, dsc, Q_OFFSET), filled / elem, in, pout,
                      out_cb, out_argc);
    JS_FreeValue(ctx, nb);
    return r;
}

/* The empty view of §4.9.5's ReadableByteStreamControllerPullInto on a closed stream, which gives the caller
   its memory back. It parks as byte_view_run does. */
static int byte_empty_view_run(JSContext *ctx, uint8_t *phase, JSValue *cb, int cb_cap, JSValueConst dsc,
                               JSValue in, JSValue *pout, JSValue **out_cb, int *out_argc)
{
    int vt = (int)rec_num(ctx, dsc, D_VIEW);
    JSValue buf;
    int r;

    if (*phase != 0)
        return byte_view_run(ctx, phase, cb, cb_cap, vt, JS_UNDEFINED, 0, 0, in, pout, out_cb, out_argc);
    buf = rec_obj(ctx, dsc, Q_BUFFER);
    r = byte_view_run(ctx, phase, cb, cb_cap, vt, buf, rec_num(ctx, dsc, Q_OFFSET), 0, in, pout,
                      out_cb, out_argc);
    JS_FreeValue(ctx, buf);
    return r;
}

/* §4.9.5's ReadableByteStreamControllerGetBYOBRequest. */
static JSValue byte_get_byob_request(JSContext *ctx, ByteCtrlData *c, JSValueConst ctrl)
{
    JSValue dsc, buf, view, obj;
    ByobReqData *q;

    if (!JS_IsUndefined(c->byob_request)) return JS_DupValue(ctx, c->byob_request);
    if (byte_pending_n(ctx, c) == 0) return JS_NULL;
    dsc = byte_first_pending(ctx, c);
    buf = rec_obj(ctx, dsc, Q_BUFFER);
    view = byte_uint8_view(ctx, buf,
                           rec_num(ctx, dsc, Q_OFFSET) + rec_num(ctx, dsc, D_FILLED),
                           rec_num(ctx, dsc, Q_LENGTH) - rec_num(ctx, dsc, D_FILLED));
    JS_FreeValue(ctx, buf);
    JS_FreeValue(ctx, dsc);
    if (JS_IsException(view)) return view;
    {
        JSValue proto = JS_GetClassProto(ctx, g_byobreq_class);
        DCHECK(!JS_IsNull(proto), "a BYOB request was minted in a realm that never ran its install");
        obj = JS_NewObjectProtoClass(ctx, proto, g_byobreq_class);
        JS_FreeValue(ctx, proto);
    }
    if (JS_IsException(obj)) { JS_FreeValue(ctx, view); return obj; }
    q = c_alloc_record(sizeof *q);   /* a component record (solver/c_alloc.h) */
    q->controller = JS_DupValue(ctx, ctrl);
    q->view = view;
    JS_SetOpaque(obj, q);
    c->byob_request = JS_DupValue(ctx, obj);
    return obj;
}

/* §4.9.5's ReadableByteStreamControllerGetDesiredSize. */
static JSValue byte_desired_size(JSContext *ctx, ByteCtrlData *c)
{
    StreamData *d = rs_stream_data(c->stream);

    DCHECK(d != NULL, "a byte controller's stream stopped being a ReadableStream");
    if (d->state == RS_ERRORED) return JS_NULL;
    if (d->state == RS_CLOSED) return JS_NewInt32(ctx, 0);
    return JS_NewFloat64(ctx, c->hwm - c->queue_total);
}

/* §4.9.5's ReadableByteStreamControllerShouldCallPull. */
static bool byte_should_pull(JSContext *ctx, ByteCtrlData *c)
{
    StreamData *d = rs_stream_data(c->stream);

    DCHECK(d != NULL, "a byte controller's stream stopped being a ReadableStream");
    if (d->state != RS_READABLE) return false;
    if (c->close_requested) return false;
    if (!c->started) return false;
    /* Read requests and read-into requests are parked in the same arrays, since a stream has one reader. */
    if (!JS_IsUndefined(d->reader) && rs_read_pending(ctx, d) > 0) return true;
    return c->hwm - c->queue_total > 0;
}

enum { BRX_START_OK = 0, BRX_START_ERR, BRX_PULL_OK, BRX_PULL_ERR };

#define BRX_STAGES(X) \
    X(BRX_DECIDE, "Streams §4.9.5 SetUpReadableByteStreamController steps 15-16 / " \
                  "ReadableByteStreamControllerCallPullIfNeeded steps 7-8 (which reaction this is: the " \
                  "controller is started, a pull may repeat, or an error is to be reported)") \
    X(BRX_RUN, "Streams §4.9.5 ReadableByteStreamControllerCallPullIfNeeded steps 2-8 / §4.9.1 " \
               "ReadableStreamError (the pull the reaction asks for, or the error it reports)")
enum { BRX_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const BRX_STEPS[] = { BRX_STAGES(JS_STEP_STAGE_LABEL) NULL };

static int byte_react(JSContext *ctx, JSValueConst promise, JSValueConst ctrl, int ok, int err)
{
    JSValueConst data[1];

    data[0] = ctrl;
    return stream_react(ctx, promise, g_byte_rxn_stepids[ok], g_byte_rxn_stepids[err], data, 1);
}

/* §4.9.5's ReadableByteStreamControllerCallPullIfNeeded. The caller sets `w->pull = P_TEST` and calls until it
   returns 0. */
int readable_byte_pull_run(JSContext *ctx, StreamWork *w, JSValueConst ctrl_v, JSValue in,
                           JSValue **out_cb, int *out_argc)
{
    ByteCtrlData *c = bctrl_of(ctrl_v);
    int r;

    DCHECK(c != NULL, "the byte pull sequence ran on a value that is not a ReadableByteStreamController");
    if (w->pull == P_TEST) {
        if (JS_IsUndefined(c->pull_fn) || !byte_should_pull(ctx, c)) {
            JS_FreeValue(ctx, in);
            w->pull = P_IDLE;
            return 0;
        }
        if (c->pulling) {
            c->pull_again = 1;
            JS_FreeValue(ctx, in);
            w->pull = P_IDLE;
            return 0;
        }
        DCHECK(!c->pull_again, "a byte controller carried pullAgain while it was not pulling at all");
        c->pulling = 1;
        w->pull = P_CALL;
    }
    if (w->pull == P_CALL) {
        JSValueConst arg = ctrl_v;
        JSValue res;
        r = step_call_run(ctx, &w->phase, STEP_CB(w->cb), c->pull_fn, c->source, 1, &arg, in, &res,
                          out_cb, out_argc);
        if (r > 0) return r;
        JS_FreeValue(ctx, w->value);
        /* A `pull` that throws gives a rejected promise, and the reaction to that errors the controller. */
        w->pull = JS_IsException(res) ? P_REJECT : P_RESOLVE;
        w->value = JS_IsException(res) ? JS_GetException(ctx) : res;
        in = JS_UNDEFINED;
    }
    if (w->pull == P_RESOLVE || w->pull == P_REJECT) {
        r = stream_promise_of_run(ctx, w, w->pull == P_REJECT, in, out_cb, out_argc);
        if (r != 0) return r;
        w->pull = P_THEN;
    }
    DCHECK(w->pull == P_THEN, "the byte pull sequence resumed in a state it never parks in");
    r = byte_react(ctx, w->func, ctrl_v, BRX_PULL_OK, BRX_PULL_ERR);
    JS_FreeValue(ctx, w->func);
    w->func = JS_UNDEFINED;
    w->pull = P_IDLE;
    return r;
}

typedef struct {
    JSStepHdr hdr;
    StreamWork w;
} JSByteRxnState;

static void js_byte_rxn_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSByteRxnState *s = st;
    stream_work_visit(ctx, &s->w, v);
}

static int js_byte_rxn_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    JSByteRxnState *s = st;
    JSValueConst ctrl = JS_StepClosureData(&s->hdr, 0);
    ByteCtrlData *c = bctrl_of(ctrl);
    StreamData *d;
    int r;

    DCHECK(c != NULL, "a byte reaction captured something that is not a ReadableByteStreamController");
    d = rs_stream_data(c->stream);
    DCHECK(d != NULL, "a byte controller's stream stopped being a ReadableStream");

    if (s->hdr.stage == BRX_DECIDE) {
        int op = s->hdr.arg;
        stream_work_start(&s->w);
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        s->hdr.stage = BRX_RUN;
        if (op == BRX_START_OK) {
            c->started = 1;
            DCHECK(!c->pulling && !c->pull_again, "a byte controller pulled before its start promise fulfilled");
            s->w.pull = P_TEST;
        } else if (op == BRX_PULL_OK) {
            c->pulling = 0;
            if (!c->pull_again) return JS_STEP_DONE;
            c->pull_again = 0;
            s->w.pull = P_TEST;
        } else {
            DCHECK(op == BRX_START_ERR || op == BRX_PULL_ERR, "a byte reaction ran with no operation");
            if (op == BRX_PULL_ERR) c->pulling = 0;
            /* §4.9.5's ReadableByteStreamControllerError. */

            /* Named residual. Not covered: its step that returns when the stream is not readable. rs_settle_run
               is entered anyway, and rejects the read-into requests that a closed byte stream still holds. Next
               diff builds: the return, here. Absence shows as: `pull(c) { c.close(); throw e }` under a BYOB
               read, whose promise rejects with undefined, where in Chrome 159 it waits for `respond(0)`. */
            if (d->state == RS_READABLE) {
                byte_clear_pending(ctx, ctrl, c);
                byte_reset_queue(ctx, ctrl, c);
                readable_byte_clear_algorithms(ctx, ctrl);
            }
            s->w.err = JS_DupValue(ctx, s->hdr.argc > 0 ? s->hdr.argv[0] : JS_UNDEFINED);
            s->w.settle = S_ERR_SET;
        }
    }
    r = s->w.pull != P_IDLE ? readable_byte_pull_run(ctx, &s->w, ctrl, cb_result, out_cb, out_argc)
                            : rs_settle_run(ctx, &s->w, c->stream, d, cb_result, out_cb, out_argc);
    if (r > 0) return r;
    if (r < 0) return JS_STEP_ABRUPT;
    return JS_STEP_DONE;
}

#define BRX_DEF(i, alg) { sizeof(JSByteRxnState), js_byte_rxn_step, NULL, (i), \
                          .catches_abrupt = 1, .visit = js_byte_rxn_visit, \
                          .algorithm = (alg), .steps = BRX_STEPS }
static const JSTrampStepDef js_byte_rxn_defs[4] = {
    BRX_DEF(BRX_START_OK,
            "Streams §4.9.5 SetUpReadableByteStreamController step 15's onFulfilled"),
    BRX_DEF(BRX_START_ERR,
            "Streams §4.9.5 SetUpReadableByteStreamController step 16's onRejected"),
    BRX_DEF(BRX_PULL_OK,
            "Streams §4.9.5 ReadableByteStreamControllerCallPullIfNeeded step 7's onFulfilled"),
    BRX_DEF(BRX_PULL_ERR,
            "Streams §4.9.5 ReadableByteStreamControllerCallPullIfNeeded step 8's onRejected"),
};
#undef BRX_DEF

/* §4.9.5's ReadableByteStreamControllerCommitPullIntoDescriptor for each descriptor in `filled`. Answering a
   request may run the page's code (a `then` getter), so each answer is a suspension point. */

/* Named residual. Not covered: that code erroring the stream, or releasing its reader, between two commits. The
   asserts below then stop a dev build, and a release build calls a missing request. Next diff builds: the loop
   ending when the stream is no longer the one it began on. Absence shows as: `controller.enqueue` that throws a
   TypeError where a `then` getter on Object.prototype calls `controller.error`, which Chrome 159 lets pass. */
typedef struct {
    JSValue filled;   /* the pull-into descriptors */
    JSValue func;     /* the read's resolving function */
    JSValue value;    /* its argument */
    /* The descriptor being converted, and what that conversion parks on. Its phase byte is not StreamWork's,
       which the answering call uses. */
    JSValue dsc;
    ByteViewCb view_cb;
    uint32_t fi;      /* how many have been taken */
    uint8_t view_phase;
    /* The commit's `done`, decided before the convert, since the state may change while that is parked. */
    uint8_t done;
} ByteCommit;

static void byte_commit_start(ByteCommit *cm)
{
    int i;
    cm->filled = cm->func = cm->value = cm->dsc = JS_UNDEFINED;
    STEP_CB_FOREACH(cm->view_cb, i) cm->view_cb[i] = JS_UNDEFINED;
    cm->fi = 0;
    cm->view_phase = 0;
    cm->done = 0;
}

static void byte_commit_visit(JSContext *ctx, ByteCommit *cm, JSStepVisit *v)
{
    int i;
    v->val(ctx, &cm->filled);
    v->val(ctx, &cm->func);
    v->val(ctx, &cm->value);
    v->val(ctx, &cm->dsc);
    STEP_CB_FOREACH(cm->view_cb, i) v->val(ctx, &cm->view_cb[i]);
}

static int byte_commit_run(JSContext *ctx, StreamWork *w, ByteCommit *cm, StreamData *d,
                           JSValue in, JSValue **out_cb, int *out_argc)
{
    for (;;) {
        JSValueConst arg;
        JSValue out;
        int r;

        /* With w->phase set, an answer is parked in its call. Otherwise this starts a descriptor or resumes its
           convert. */
        if (w->phase == 0) {
            JSValue view = JS_UNDEFINED;

            if (cm->view_phase == 0) {
                DCHECK(JS_IsUndefined(cm->dsc), "a commit took a second pull-into while it still held one");
                if (JS_IsUndefined(cm->filled) || cm->fi >= arr_len(ctx, cm->filled)) {
                    JS_FreeValue(ctx, in);
                    return 0;
                }
                cm->dsc = JS_GetPropertyUint32(ctx, cm->filled, cm->fi++);
                DCHECK(d->state != RS_ERRORED, "a pull-into was committed into an errored stream");
                DCHECK((int)rec_num(ctx, cm->dsc, D_READER) != RT_NONE,
                       "a pull-into whose reader was released reached the commit");
                cm->done = d->state == RS_CLOSED;
                DCHECK(!cm->done ||
                           fmod(rec_num(ctx, cm->dsc, D_FILLED), rec_num(ctx, cm->dsc, D_ELEM)) == 0,
                       "a closed byte stream committed a pull-into at a fill that is not a whole number of "
                       "elements");
            }
            /* A DataView's convert parks. */
            r = byte_convert_pull_into_run(ctx, &cm->view_phase, STEP_CB(cm->view_cb), cm->dsc, in, &view,
                                           out_cb, out_argc);
            if (r > 0) return r;
            in = JS_UNDEFINED;
            JS_FreeValue(ctx, cm->dsc);
            cm->dsc = JS_UNDEFINED;
            if (JS_IsException(view)) return -1;
            JS_FreeValue(ctx, cm->func);
            cm->func = rs_take_read(ctx, d, 0);
            DCHECK(!JS_IsUndefined(cm->func), "a filled pull-into had no parked request to answer");
            JS_FreeValue(ctx, cm->value);
            cm->value = rs_read_result(ctx, view, cm->done);
            if (JS_IsException(cm->value)) { cm->value = JS_UNDEFINED; return -1; }
        }
        arg = cm->value;
        r = step_call_run(ctx, &w->phase, STEP_CB(w->cb), cm->func, JS_UNDEFINED, 1, &arg, in, &out,
                          out_cb, out_argc);
        if (r > 0) return r;
        if (JS_IsException(out)) return -1;
        JS_FreeValue(ctx, out);
        in = JS_UNDEFINED;
    }
}

bool readable_byte_has_chunk(JSValueConst ctrl)
{
    ByteCtrlData *c = bctrl_of(ctrl);

    DCHECK(c != NULL, "a byte [[PullSteps]] ran on a value that is not a ReadableByteStreamController");
    return c->queue_total > 0;
}

bool readable_byte_drained(JSValueConst ctrl)
{
    ByteCtrlData *c = bctrl_of(ctrl);

    DCHECK(c != NULL, "a byte HandleQueueDrain ran on a value that is not a ReadableByteStreamController");
    return c->queue_total == 0 && c->close_requested;
}

/* §4.9.5's ReadableByteStreamControllerFillReadRequestFromQueue up to its chunk steps. */
JSValue readable_byte_take_chunk(JSContext *ctx, JSValueConst ctrl)
{
    ByteCtrlData *c = bctrl_of(ctrl);
    JSValue e, buf, view;
    double off, len;

    DCHECK(c != NULL, "a byte [[PullSteps]] ran on a value that is not a ReadableByteStreamController");
    DCHECK(c->queue_total > 0, "a byte read took a chunk from an empty queue");
    e = JS_GetPropertyUint32(ctx, c->queue, c->qhead);
    JS_DefinePropertyValueUint32(ctx, c->queue, c->qhead, JS_UNDEFINED, JS_PROP_C_W_E);
    c->qhead++;
    off = rec_num(ctx, e, Q_OFFSET);
    len = rec_num(ctx, e, Q_LENGTH);
    buf = rec_obj(ctx, e, Q_BUFFER);
    JS_FreeValue(ctx, e);
    c->queue_total -= len;
    if (c->queue_total < 0) c->queue_total = 0;
    view = byte_uint8_view(ctx, buf, off, len);
    JS_FreeValue(ctx, buf);
    return view;
}

JSValue readable_byte_auto_allocate(JSContext *ctx, JSValueConst ctrl)
{
    ByteCtrlData *c = bctrl_of(ctrl);
    JSValue buf, dsc;

    DCHECK(c != NULL, "a byte [[PullSteps]] ran on a value that is not a ReadableByteStreamController");
    if (c->auto_alloc == 0) return JS_UNDEFINED;
    buf = JS_NewArrayBufferCopy(ctx, NULL, (size_t)c->auto_alloc);
    if (JS_IsException(buf)) return buf;
    dsc = JS_NewObjectProto(ctx, JS_NULL);
    if (JS_IsException(dsc)) { JS_FreeValue(ctx, buf); return dsc; }
    JS_DefinePropertyValueStr(ctx, dsc, Q_BUFFER, buf, JS_PROP_C_W_E);
    JS_DefinePropertyValueStr(ctx, dsc, D_BUFLEN, JS_NewFloat64(ctx, (double)c->auto_alloc), JS_PROP_C_W_E);
    JS_DefinePropertyValueStr(ctx, dsc, Q_OFFSET, JS_NewInt32(ctx, 0), JS_PROP_C_W_E);
    JS_DefinePropertyValueStr(ctx, dsc, Q_LENGTH, JS_NewFloat64(ctx, (double)c->auto_alloc), JS_PROP_C_W_E);
    JS_DefinePropertyValueStr(ctx, dsc, D_FILLED, JS_NewInt32(ctx, 0), JS_PROP_C_W_E);
    JS_DefinePropertyValueStr(ctx, dsc, D_MINFILL, JS_NewInt32(ctx, 1), JS_PROP_C_W_E);
    JS_DefinePropertyValueStr(ctx, dsc, D_ELEM, JS_NewInt32(ctx, 1), JS_PROP_C_W_E);
    JS_DefinePropertyValueStr(ctx, dsc, D_VIEW, JS_NewInt32(ctx, (int)JS_TYPED_ARRAY_UINT8), JS_PROP_C_W_E);
    JS_DefinePropertyValueStr(ctx, dsc, D_READER, JS_NewInt32(ctx, RT_DEFAULT), JS_PROP_C_W_E);
    arr_push(ctx, c->pending, dsc);
    return JS_UNDEFINED;
}

void readable_byte_release_steps(JSContext *ctx, JSValueConst ctrl)
{
    ByteCtrlData *c = bctrl_of(ctrl);
    JSValue first, list;

    DCHECK(c != NULL, "a byte [[ReleaseSteps]] ran on a value that is not a ReadableByteStreamController");
    if (byte_pending_n(ctx, c) == 0) return;
    /* The pull-into in progress stays, for whatever the source has yet to write into it, and the later ones go. */
    first = byte_first_pending(ctx, c);
    rec_set(ctx, first, D_READER, RT_NONE);
    list = JS_NewArray(ctx);
    CHECK(!JS_IsException(list), "a byte stream's pull-into list could not be allocated");
    JS_DefinePropertyValueUint32(ctx, list, 0, first, JS_PROP_C_W_E);
    bc_set(ctx, ctrl, c, &c->pending, list);
    c->phead = 0;
    byte_invalidate_byob(ctx, ctrl, c);
}

void readable_byte_clear(JSContext *ctx, JSValueConst ctrl)
{
    ByteCtrlData *c = bctrl_of(ctrl);

    DCHECK(c != NULL, "a byte [[CancelSteps]] ran on a value that is not a ReadableByteStreamController");
    byte_clear_pending(ctx, ctrl, c);
    byte_reset_queue(ctx, ctrl, c);
}

JSValueConst readable_byte_cancel_fn(JSValueConst ctrl)
{
    ByteCtrlData *c = bctrl_of(ctrl);

    DCHECK(c != NULL, "a byte [[CancelSteps]] ran on a value that is not a ReadableByteStreamController");
    return c->cancel_fn;
}

JSValueConst readable_byte_source(JSValueConst ctrl)
{
    ByteCtrlData *c = bctrl_of(ctrl);

    DCHECK(c != NULL, "a byte [[CancelSteps]] ran on a value that is not a ReadableByteStreamController");
    return c->source;
}

void readable_byte_clear_algorithms(JSContext *ctx, JSValueConst ctrl)
{
    ByteCtrlData *c = bctrl_of(ctrl);

    DCHECK(c != NULL, "a byte ClearAlgorithms ran on a value that is not a ReadableByteStreamController");
    bc_set(ctx, ctrl, c, &c->pull_fn, JS_UNDEFINED);
    bc_set(ctx, ctrl, c, &c->cancel_fn, JS_UNDEFINED);
}

JSValue readable_byte_ctrl_op(JSContext *ctx, ReadableByteCtrlOp which)   /* owned */
{
    DCHECK(which >= 0 && which < RBC_N,
           "a §4.7 controller operation was asked for by a name this component does not map");
    return realm_value_get(ctx, g_byte_ctrl_fn_slot[which]);
}

JSValue readable_byte_byob_view(JSContext *ctx, JSValueConst ctrl)
{
    ByteCtrlData *c = bctrl_of(ctrl);
    JSValue req, view;
    ByobReqData *q;

    DCHECK(c != NULL, "§4.9.5's GetBYOBRequest ran on a value that is not a ReadableByteStreamController");
    if (!c) return JS_ThrowTypeError(ctx, "not a ReadableByteStreamController");
    req = byte_get_byob_request(ctx, c, ctrl);
    if (JS_IsException(req) || JS_IsNull(req)) return req;
    q = byobreq_of(req);
    DCHECK(q != NULL, "§4.9.5's GetBYOBRequest answered something that is not a ReadableStreamBYOBRequest");
    /* The slot, never the `view` accessor, which a page can replace. */
    view = q ? JS_DupValue(ctx, q->view) : JS_NULL;
    JS_FreeValue(ctx, req);
    return view;
}

bool readable_byte_has_pending(JSContext *ctx, JSValueConst ctrl)
{
    ByteCtrlData *c = bctrl_of(ctrl);

    DCHECK(c != NULL,
           "\"[[pendingPullIntos]] is not empty\" was asked of a value that is not a "
           "ReadableByteStreamController");
    return c != NULL && byte_pending_n(ctx, c) > 0;
}

JSValue readable_byte_clone_as_uint8(JSContext *ctx, JSValueConst view)
{
    double off = 0, len = 0, elem = 1;
    int vt = 0;
    size_t blen = 0;
    uint8_t *p;
    JSValue buf, out;

    /* A detached buffer throws at the read below, which the tee handles. */
    DCHECK(JS_GetTypedArrayType(view) >= 0 || JS_IsDataView(view),
           "§8.3's CloneAsUint8Array was handed something that is not an ArrayBufferView — §4.9.1's tee clones "
           "what a §4.7 controller delivered, and a byte stream delivers views");
    buf = byte_view_parts(ctx, view, &off, &len, &elem, &vt);
    if (JS_IsException(buf)) return buf;
    p = JS_GetArrayBuffer(ctx, &blen, buf);
    if (!p) { JS_FreeValue(ctx, buf); return JS_EXCEPTION; }
    CHECK(off >= 0 && len >= 0 && off + len <= (double)blen,
          "§8.3's CloneAsUint8Array was asked for a range that is not inside its own view's buffer");
    /* CloneArrayBuffer over the view's range, and the intrinsic %Uint8Array% over the copy. */
    out = JS_NewUint8ArrayCopy(ctx, p + (size_t)off, (size_t)len);
    JS_FreeValue(ctx, buf);
    return out;
}

int readable_byte_ctrl_setup(JSContext *ctx, JSValueConst stream, JSValueConst pull_fn, JSValueConst cancel_fn,
                             JSValueConst source, double hwm, uint64_t auto_alloc)
{
    StreamData *d = rs_stream_data(stream);
    ByteCtrlData *c;
    JSValue obj;

    DCHECK(d != NULL, "a byte controller was set up on a value that is not a ReadableStream");
    {
        JSValue proto = JS_GetClassProto(ctx, g_bctrl_class);
        DCHECK(!JS_IsNull(proto), "a §4.7 controller was minted in a realm that never ran its install");
        obj = JS_NewObjectProtoClass(ctx, proto, g_bctrl_class);
        JS_FreeValue(ctx, proto);
    }
    if (JS_IsException(obj)) return -1;
    c = c_alloc_record(sizeof *c);   /* a component record (solver/c_alloc.h) */
    c->pull_fn = c->cancel_fn = c->source = c->byob_request = JS_UNDEFINED;
    c->stream = JS_DupValue(ctx, stream);
    c->queue = JS_NewArray(ctx);
    c->pending = JS_NewArray(ctx);
    JS_SetOpaque(obj, c);
    if (JS_IsException(c->queue) || JS_IsException(c->pending)) { JS_FreeValue(ctx, obj); return -1; }
    c->pull_fn = JS_DupValue(ctx, pull_fn);
    c->cancel_fn = JS_DupValue(ctx, cancel_fn);
    c->source = JS_DupValue(ctx, source);
    c->hwm = hwm;
    c->auto_alloc = auto_alloc;
    /* §4.2's constructor made the stream with a §4.6 controller, which this one replaces. */
    rs_stream_set(ctx, stream, d, &d->controller, obj);
    return 0;
}

int readable_byte_start(JSContext *ctx, JSValueConst stream, JSValueConst start_promise)
{
    StreamData *d = rs_stream_data(stream);

    DCHECK(d != NULL, "a byte controller's start ran on a value that is not a ReadableStream");
    return byte_react(ctx, start_promise, d->controller, BRX_START_OK, BRX_START_ERR);
}

enum { BC_ENQUEUE = 0, BC_CLOSE, BC_ERROR };

#define BS_STAGES(X) \
    X(BS_START, "Streams §4.7 enqueue(chunk) / close() / error(e) steps 1-5 and the §4.9.5 operation each " \
                "performs, up to its first run of the page's code") \
    X(BS_DRAIN, "Streams §4.9.5 ReadableByteStreamControllerProcessReadRequestsUsingQueue (each queued entry " \
                "answers one parked read request, and the HandleQueueDrain between them may pull)") \
    X(BS_FEED, "Streams §4.9.5 ReadableByteStreamControllerEnqueue step 9.3.4 (the transferred chunk answers " \
               "the waiting reader directly rather than being queued)") \
    X(BS_COMMIT, "Streams §4.9.5 ReadableByteStreamControllerCommitPullIntoDescriptor (each filled pull-into " \
                 "answers one parked read-into request)") \
    X(BS_SETTLE, "Streams §4.9.2 ReadableStreamClose / ReadableStreamError (the reader's `closed` promise and " \
                 "every parked request)") \
    X(BS_RETHROW, "Streams §4.9.5 ReadableByteStreamControllerClose steps 4.2.2-4.2.3 (a close at a " \
                  "misaligned fill errors the stream and then throws the same TypeError at its caller)") \
    X(BS_PULL, "Streams §4.9.5 ReadableByteStreamControllerCallPullIfNeeded")
enum { BS_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const BS_STEPS[] = { BS_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* Where the drain loop is, within its stage. */
enum { L_NEXT = 0, L_DRAIN, L_CALL };

typedef struct {
    JSStepHdr hdr;
    StreamWork w;
    ByteCommit cm;
    JSValue chunk_buf;      /* the transferred buffer that an enqueue is placing */
    JSValue rethrow;
    double  chunk_off, chunk_len;
    uint8_t sub;
} JSByteCtrlState;

static void js_byte_ctrl_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSByteCtrlState *s = st;
    stream_work_visit(ctx, &s->w, v);
    byte_commit_visit(ctx, &s->cm, v);
    v->val(ctx, &s->chunk_buf);
    v->val(ctx, &s->rethrow);
}

static int js_byte_ctrl_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    JSByteCtrlState *s = st;
    ByteCtrlData *c = bctrl_of(s->hdr.this_val);
    StreamData *d;
    int r;

    if (!c) {
        JS_FreeValue(ctx, cb_result);
        JS_ThrowTypeError(ctx, "not a ReadableByteStreamController");
        return JS_STEP_ABRUPT;
    }
    d = rs_stream_data(c->stream);
    DCHECK(d != NULL, "a byte controller's stream stopped being a ReadableStream");

    if (s->hdr.stage == BS_START) {
        int op = s->hdr.arg;
        JSValueConst a0 = s->hdr.argc > 0 ? s->hdr.argv[0] : JS_UNDEFINED;

        stream_work_start(&s->w);
        byte_commit_start(&s->cm);
        s->chunk_buf = s->rethrow = JS_UNDEFINED;
        s->sub = L_NEXT;
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;

        if (op == BC_ENQUEUE) {
            double off = 0, len = 0, elem = 1;
            int vt = 0;
            size_t blen = 0;
            JSValue buf = byte_view_parts(ctx, a0, &off, &len, &elem, &vt);

            if (JS_IsException(buf)) return JS_STEP_ABRUPT;
            if (!JS_GetArrayBuffer(ctx, &blen, buf)) { JS_FreeValue(ctx, buf); return JS_STEP_ABRUPT; }
            if (len == 0 || blen == 0) {
                JS_FreeValue(ctx, buf);
                JS_ThrowTypeError(ctx, "a byte stream cannot be given an empty chunk");
                return JS_STEP_ABRUPT;
            }
            if (c->close_requested) {
                JS_FreeValue(ctx, buf);
                JS_ThrowTypeError(ctx, "this stream can no longer be enqueued to");
                return JS_STEP_ABRUPT;
            }
            if (d->state != RS_READABLE) {
                JS_FreeValue(ctx, buf);
                JS_ThrowTypeError(ctx, "this stream is no longer readable");
                return JS_STEP_ABRUPT;
            }
            /* §4.9.5's ReadableByteStreamControllerEnqueue. The page's view is detached from here on. */
            s->chunk_buf = byte_transfer(ctx, buf);
            JS_FreeValue(ctx, buf);
            if (JS_IsException(s->chunk_buf)) { s->chunk_buf = JS_UNDEFINED; return JS_STEP_ABRUPT; }
            s->chunk_off = off;
            s->chunk_len = len;
            if (byte_pending_n(ctx, c) > 0) {
                JSValue first = byte_first_pending(ctx, c);
                JSValue fbuf = rec_obj(ctx, first, Q_BUFFER);
                size_t flen = 0;
                JSValue nb;

                if (!JS_GetArrayBuffer(ctx, &flen, fbuf)) {
                    JS_FreeValue(ctx, fbuf);
                    JS_FreeValue(ctx, first);
                    return JS_STEP_ABRUPT;
                }
                byte_invalidate_byob(ctx, s->hdr.this_val, c);
                nb = byte_transfer(ctx, fbuf);
                JS_FreeValue(ctx, fbuf);
                if (JS_IsException(nb)) { JS_FreeValue(ctx, first); return JS_STEP_ABRUPT; }
                JS_SetPropertyStr(ctx, first, Q_BUFFER, nb);
                if ((int)rec_num(ctx, first, D_READER) == RT_NONE &&
                    byte_enqueue_detached(ctx, c, first) < 0) {
                    JS_FreeValue(ctx, first);
                    return JS_STEP_ABRUPT;
                }
                JS_FreeValue(ctx, first);
            }
            if (!JS_IsUndefined(d->reader) && !rs_reader_data(d->reader)->byob) {
                STEP_GOTO(s->hdr.stage, BS_DRAIN, &s->w.phase, NULL);
            } else if (!JS_IsUndefined(d->reader)) {
                if (byte_enqueue_chunk(ctx, c, s->chunk_buf, s->chunk_off, s->chunk_len) < 0) {
                    s->chunk_buf = JS_UNDEFINED;
                    return JS_STEP_ABRUPT;
                }
                s->chunk_buf = JS_UNDEFINED;
                s->cm.filled = byte_process_pending(ctx, c);
                if (JS_IsException(s->cm.filled)) { s->cm.filled = JS_UNDEFINED; return JS_STEP_ABRUPT; }
                STEP_GOTO(s->hdr.stage, BS_COMMIT, &s->w.phase, NULL);
            } else {
                DCHECK(JS_IsUndefined(d->reader), "an unlocked byte stream reached the locked enqueue arm");
                if (byte_enqueue_chunk(ctx, c, s->chunk_buf, s->chunk_off, s->chunk_len) < 0) {
                    s->chunk_buf = JS_UNDEFINED;
                    return JS_STEP_ABRUPT;
                }
                s->chunk_buf = JS_UNDEFINED;
                STEP_GOTO(s->hdr.stage, BS_PULL, &s->w.phase, NULL);
                s->w.pull = P_TEST;
            }
        } else if (op == BC_CLOSE) {
            if (c->close_requested) {
                JS_ThrowTypeError(ctx, "this stream can no longer be closed");
                return JS_STEP_ABRUPT;
            }
            if (d->state != RS_READABLE) {
                JS_ThrowTypeError(ctx, "this stream is no longer readable");
                return JS_STEP_ABRUPT;
            }
            /* §4.9.5's ReadableByteStreamControllerClose. */
            if (c->queue_total > 0) {
                c->close_requested = 1;
                return JS_STEP_DONE;
            }
            if (byte_pending_n(ctx, c) > 0) {
                JSValue first = byte_first_pending(ctx, c);
                double filled = rec_num(ctx, first, D_FILLED);
                double elem = rec_num(ctx, first, D_ELEM);
                JS_FreeValue(ctx, first);
                if (fmod(filled, elem) != 0) {
                    /* A close over a partly written element errors the stream and throws the same TypeError at
                       the caller. */
                    JS_ThrowTypeError(ctx, "this byte stream was closed with a partial element written into a "
                                           "pending pull-into");
                    s->w.err = JS_GetException(ctx);
                    s->rethrow = JS_DupValue(ctx, s->w.err);
                    byte_clear_pending(ctx, s->hdr.this_val, c);
                    byte_reset_queue(ctx, s->hdr.this_val, c);
                    readable_byte_clear_algorithms(ctx, s->hdr.this_val);
                    s->w.settle = S_ERR_SET;
                    STEP_GOTO(s->hdr.stage, BS_RETHROW, &s->w.phase, NULL);
                }
            }
            if (s->hdr.stage == BS_RETHROW) goto stages;
            readable_byte_clear_algorithms(ctx, s->hdr.this_val);
            s->w.settle = S_CLOSE_SET;
            STEP_GOTO(s->hdr.stage, BS_SETTLE, &s->w.phase, NULL);
        } else {
            DCHECK(op == BC_ERROR, "a byte controller member ran with an operation this component does not have");
            if (d->state != RS_READABLE) return JS_STEP_DONE;
            byte_clear_pending(ctx, s->hdr.this_val, c);
            byte_reset_queue(ctx, s->hdr.this_val, c);
            readable_byte_clear_algorithms(ctx, s->hdr.this_val);
            s->w.err = JS_DupValue(ctx, a0);
            s->w.settle = S_ERR_SET;
            STEP_GOTO(s->hdr.stage, BS_SETTLE, &s->w.phase, NULL);
        }
    }
stages:
    while (s->hdr.stage == BS_DRAIN) {
        /* §4.9.5's ReadableByteStreamControllerProcessReadRequestsUsingQueue. HandleQueueDrain runs between
           taking an entry and answering the read with it. */
        if (s->sub == L_NEXT) {
            JSValue view;

            if (rs_read_pending(ctx, d) == 0 || c->queue_total == 0) break;
            view = readable_byte_take_chunk(ctx, s->hdr.this_val);
            if (JS_IsException(view)) return JS_STEP_ABRUPT;
            JS_FreeValue(ctx, s->cm.func);
            s->cm.func = rs_take_read(ctx, d, 0);
            JS_FreeValue(ctx, s->cm.value);
            s->cm.value = rs_read_result(ctx, view, false);
            if (JS_IsException(s->cm.value)) { s->cm.value = JS_UNDEFINED; return JS_STEP_ABRUPT; }
            if (readable_byte_drained(s->hdr.this_val)) {
                readable_byte_clear_algorithms(ctx, s->hdr.this_val);
                s->w.settle = S_CLOSE_SET;
            } else {
                s->w.pull = P_TEST;
            }
            s->sub = L_DRAIN;
        }
        if (s->sub == L_DRAIN) {
            r = s->w.settle != S_IDLE ? rs_settle_run(ctx, &s->w, c->stream, d, cb_result, out_cb, out_argc)
                                      : readable_byte_pull_run(ctx, &s->w, s->hdr.this_val, cb_result,
                                                               out_cb, out_argc);
            if (r > 0) return r;
            if (r < 0) return JS_STEP_ABRUPT;
            cb_result = JS_UNDEFINED;
            s->sub = L_CALL;
        }
        if (s->sub == L_CALL) {
            JSValueConst arg = s->cm.value;
            JSValue out;

            r = step_call_run(ctx, &s->w.phase, STEP_CB(s->w.cb), s->cm.func, JS_UNDEFINED, 1, &arg,
                              cb_result, &out, out_cb, out_argc);
            if (r > 0) return r;
            if (JS_IsException(out)) return JS_STEP_ABRUPT;
            JS_FreeValue(ctx, out);
            cb_result = JS_UNDEFINED;
            s->sub = L_NEXT;
        }
    }
    if (s->hdr.stage == BS_DRAIN) {
        /* With no read waiting the chunk is queued. Otherwise it answers one, and the pull-into made for that
           read goes. */
        if (rs_read_pending(ctx, d) == 0) {
            DCHECK(byte_pending_n(ctx, c) == 0,
                   "a byte enqueue queued its chunk while a pull-into was still pending");
            if (byte_enqueue_chunk(ctx, c, s->chunk_buf, s->chunk_off, s->chunk_len) < 0) {
                s->chunk_buf = JS_UNDEFINED;
                return JS_STEP_ABRUPT;
            }
            s->chunk_buf = JS_UNDEFINED;
            STEP_GOTO(s->hdr.stage, BS_PULL, &s->w.phase, NULL);
            s->w.pull = P_TEST;
        } else {
            JSValue view;

            DCHECK(byte_queue_n(ctx, c) == 0, "a byte enqueue answered a reader with bytes still queued");
            if (byte_pending_n(ctx, c) > 0) {
                JSValue first = byte_first_pending(ctx, c);
                DCHECK((int)rec_num(ctx, first, D_READER) == RT_DEFAULT,
                       "a default reader's enqueue found a pull-into that is not its own");
                JS_FreeValue(ctx, first);
                JS_FreeValue(ctx, byte_shift_pending(ctx, c));
            }
            view = byte_uint8_view(ctx, s->chunk_buf, s->chunk_off, s->chunk_len);
            JS_FreeValue(ctx, s->chunk_buf);
            s->chunk_buf = JS_UNDEFINED;
            if (JS_IsException(view)) return JS_STEP_ABRUPT;
            JS_FreeValue(ctx, s->cm.func);
            s->cm.func = rs_take_read(ctx, d, 0);
            JS_FreeValue(ctx, s->cm.value);
            s->cm.value = rs_read_result(ctx, view, false);
            if (JS_IsException(s->cm.value)) { s->cm.value = JS_UNDEFINED; return JS_STEP_ABRUPT; }
            STEP_GOTO(s->hdr.stage, BS_FEED, &s->w.phase, NULL);
        }
    }

    if (s->hdr.stage == BS_FEED) {
        JSValueConst arg = s->cm.value;
        JSValue out;

        r = step_call_run(ctx, &s->w.phase, STEP_CB(s->w.cb), s->cm.func, JS_UNDEFINED, 1, &arg,
                          cb_result, &out, out_cb, out_argc);
        if (r > 0) return r;
        if (JS_IsException(out)) return JS_STEP_ABRUPT;
        JS_FreeValue(ctx, out);
        cb_result = JS_UNDEFINED;
        STEP_GOTO(s->hdr.stage, BS_PULL, &s->w.phase, NULL);
        s->w.pull = P_TEST;
    }

    if (s->hdr.stage == BS_COMMIT) {
        r = byte_commit_run(ctx, &s->w, &s->cm, d, cb_result, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        cb_result = JS_UNDEFINED;
        STEP_GOTO(s->hdr.stage, BS_PULL, &s->w.phase, NULL);
        s->w.pull = P_TEST;
    }

    if (s->hdr.stage == BS_SETTLE) {
        r = rs_settle_run(ctx, &s->w, c->stream, d, cb_result, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        return JS_STEP_DONE;
    }
    if (s->hdr.stage == BS_RETHROW) {
        r = rs_settle_run(ctx, &s->w, c->stream, d, cb_result, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        JS_Throw(ctx, s->rethrow);
        s->rethrow = JS_UNDEFINED;
        return JS_STEP_ABRUPT;
    }

    DCHECK(s->hdr.stage == BS_PULL, "a byte controller member resumed in a stage it never parks in");
    r = readable_byte_pull_run(ctx, &s->w, s->hdr.this_val, cb_result, out_cb, out_argc);
    if (r > 0) return r;
    if (r < 0) return JS_STEP_ABRUPT;
    return JS_STEP_DONE;
}

#define BC_DEF(i) { sizeof(JSByteCtrlState), js_byte_ctrl_step, NULL, (i), \
                    .catches_abrupt = 1, .visit = js_byte_ctrl_visit, \
                    .algorithm = "Streams §4.7 enqueue(chunk) / close() / error(e)", .steps = BS_STEPS }
static const JSTrampStepDef js_byte_ctrl_defs[3] = {
    BC_DEF(BC_ENQUEUE), BC_DEF(BC_CLOSE), BC_DEF(BC_ERROR),
};
#undef BC_DEF

static JSValue js_bctrl_byob_request(JSContext *ctx, JSValueConst this_val, int magic)
{
    ByteCtrlData *c = bctrl_of(this_val);
    (void)magic;
    if (!c) return JS_ThrowTypeError(ctx, "not a ReadableByteStreamController");
    return byte_get_byob_request(ctx, c, this_val);
}

static JSValue js_bctrl_desired(JSContext *ctx, JSValueConst this_val, int magic)
{
    ByteCtrlData *c = bctrl_of(this_val);
    (void)magic;
    if (!c) return JS_ThrowTypeError(ctx, "not a ReadableByteStreamController");
    return byte_desired_size(ctx, c);
}

static JSValue js_byobreq_view(JSContext *ctx, JSValueConst this_val, int magic)
{
    ByobReqData *q = byobreq_of(this_val);
    (void)magic;
    if (!q) return JS_ThrowTypeError(ctx, "not a ReadableStreamBYOBRequest");
    return JS_DupValue(ctx, q->view);
}

/* §4.8's two members and the two §4.9.5 operations they perform, over one body. A member's receiver is the BYOB
   request and runs its own steps first. An operation's is the controller (see ReadableByteCtrlOp). */
enum { BQ_RESPOND = 0, BQ_RESPOND_VIEW, BQ_OP_RESPOND, BQ_OP_RESPOND_VIEW, BQ_N };
#define BQ_IS_MEMBER(a)   ((a) == BQ_RESPOND || (a) == BQ_RESPOND_VIEW)
#define BQ_IS_WITH_VIEW(a) ((a) == BQ_RESPOND_VIEW || (a) == BQ_OP_RESPOND_VIEW)

#define BQ_STAGES(X) \
    X(BQ_ENTER, "Web IDL §3.7.7 Operations (the ReadableStreamBYOBRequest brand — \"If jsValue does not " \
                "implement the interface target, throw a TypeError.\" — before either argument is converted; " \
                "the operation forms have no brand to test, their receiver being this engine's own)") \
    X(BQ_NUM, "Web IDL §3.2.4.8 ([EnforceRange] unsigned long long bytesWritten — ToNumber is the page's code; " \
              "respondWithNewView's ArrayBufferView needs none, and neither does the operation form, whose " \
              "bytesWritten this engine computed)") \
    X(BQ_START, "Streams §4.8 respond(bytesWritten) / respondWithNewView(view) steps 1-3 and §4.9.5's " \
                "ReadableByteStreamControllerRespond / …RespondWithNewView and …RespondInternal, up to the " \
                "first run of the page's code") \
    X(BQ_COMMIT, "Streams §4.9.5 ReadableByteStreamControllerCommitPullIntoDescriptor (each filled pull-into " \
                 "answers one parked read-into request)") \
    X(BQ_SETTLE, "Streams §4.9.2 ReadableStreamError (a respond whose remainder could not be cloned errors " \
                 "the stream before it throws)") \
    X(BQ_PULL, "Streams §4.9.5 ReadableByteStreamControllerRespondInternal step 6 (CallPullIfNeeded)")
enum { BQ_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const BQ_STEPS[] = { BQ_STAGES(JS_STEP_STAGE_LABEL) NULL };

typedef struct {
    JSStepHdr hdr;
    StreamWork w;
    ByteCommit cm;
    JSValue rethrow;
    /* The controller. RespondInternal invalidates the BYOB request, which clears the request's own pointer to it. */
    JSValue ctrl;
    double n;               /* bytesWritten */
} JSByobReqState;

static void js_byobreq_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSByobReqState *s = st;
    stream_work_visit(ctx, &s->w, v);
    byte_commit_visit(ctx, &s->cm, v);
    v->val(ctx, &s->rethrow);
    v->val(ctx, &s->ctrl);
}

/* §4.9.5's ReadableByteStreamControllerRespondInClosedState: the pull-into of every waiting BYOB read is
   committed with no bytes. Takes `first`. */
static int byte_respond_closed(JSContext *ctx, ByteCtrlData *c, StreamData *d, ByteCommit *cm, JSValue first)
{
    DCHECK(fmod(rec_num(ctx, first, D_FILLED), rec_num(ctx, first, D_ELEM)) == 0,
           "a closed byte stream responded at a fill that is not a whole number of elements");
    if ((int)rec_num(ctx, first, D_READER) == RT_NONE)
        JS_FreeValue(ctx, byte_shift_pending(ctx, c));
    JS_FreeValue(ctx, first);
    if (JS_IsUndefined(d->reader) || !rs_reader_data(d->reader)->byob) return 0;
    cm->filled = JS_NewArray(ctx);
    if (JS_IsException(cm->filled)) { cm->filled = JS_UNDEFINED; return -1; }
    while (arr_len(ctx, cm->filled) < rs_read_pending(ctx, d))
        arr_push(ctx, cm->filled, byte_shift_pending(ctx, c));
    return 0;
}

/* §4.9.5's ReadableByteStreamControllerRespondInReadableState. Takes `first`. */
static int byte_respond_readable(JSContext *ctx, ByteCtrlData *c, StreamData *d, ByteCommit *cm,
                                 JSValue first, double written)
{
    double filled = rec_num(ctx, first, D_FILLED) + written;
    double elem, remainder;
    JSValue rest;

    DCHECK(filled <= rec_num(ctx, first, Q_LENGTH), "a byte stream responded past the room its pull-into had");
    DCHECK(JS_IsUndefined(c->byob_request), "a pull-into was filled while a BYOB request still named it");
    rec_set(ctx, first, D_FILLED, filled);
    if ((int)rec_num(ctx, first, D_READER) == RT_NONE) {
        int r = byte_enqueue_detached(ctx, c, first);
        JS_FreeValue(ctx, first);
        if (r < 0) return -1;
        cm->filled = byte_process_pending(ctx, c);
        if (JS_IsException(cm->filled)) { cm->filled = JS_UNDEFINED; return -1; }
        return 0;
    }
    if (filled < rec_num(ctx, first, D_MINFILL)) {
        /* It stays at the head of the list for the source to go on filling. */
        JS_FreeValue(ctx, first);
        return 0;
    }
    JS_FreeValue(ctx, byte_shift_pending(ctx, c));
    elem = rec_num(ctx, first, D_ELEM);
    remainder = fmod(filled, elem);
    if (remainder > 0) {
        JSValue buf = rec_obj(ctx, first, Q_BUFFER);
        double end = rec_num(ctx, first, Q_OFFSET) + filled;
        int r = byte_enqueue_cloned(ctx, c, buf, end - remainder, remainder);
        JS_FreeValue(ctx, buf);
        if (r < 0) { JS_FreeValue(ctx, first); return -1; }
    }
    rec_set(ctx, first, D_FILLED, filled - remainder);
    rest = byte_process_pending(ctx, c);
    if (JS_IsException(rest)) { JS_FreeValue(ctx, first); return -1; }
    cm->filled = JS_NewArray(ctx);
    if (JS_IsException(cm->filled)) {
        cm->filled = JS_UNDEFINED;
        JS_FreeValue(ctx, rest);
        JS_FreeValue(ctx, first);
        return -1;
    }
    /* The descriptor this respond filled is committed before those the leftover bytes filled. */
    arr_push(ctx, cm->filled, first);
    {
        uint32_t i, n = arr_len(ctx, rest);
        for (i = 0; i < n; i++) arr_push(ctx, cm->filled, JS_GetPropertyUint32(ctx, rest, i));
    }
    JS_FreeValue(ctx, rest);
    return 0;
}

/* §4.9.5's ReadableByteStreamControllerRespondInternal. Returns 0, or -1 with the exception live, and the
   caller errors the stream with it before throwing it. */
static int byte_respond_internal(JSContext *ctx, JSValueConst ctrl, ByteCtrlData *c, StreamData *d, ByteCommit *cm,
                                 double written)
{
    JSValue first;

    byte_invalidate_byob(ctx, ctrl, c);
    first = byte_first_pending(ctx, c);
    if (d->state == RS_CLOSED) {
        DCHECK(written == 0, "a closed byte stream was told bytes had been written into its pull-into");
        return byte_respond_closed(ctx, c, d, cm, first);
    }
    DCHECK(d->state == RS_READABLE, "a byte stream responded to a pull-into while it was errored");
    DCHECK(written > 0, "a readable byte stream was told that nothing had been written into its pull-into");
    return byte_respond_readable(ctx, c, d, cm, first, written);
}

static int js_byobreq_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    JSByobReqState *s = st;
    int member = BQ_IS_MEMBER(s->hdr.arg);
    ByobReqData *q = member ? byobreq_of(s->hdr.this_val) : NULL;
    ByteCtrlData *c;
    StreamData *d;
    int r;

    /* A member's receiver is the page's; an operation's is this engine's own. */
    DCHECK(member || readable_byte_ctrl_is(s->hdr.this_val),
           "a §4.9.5 respond operation ran on a receiver that is not a ReadableByteStreamController — the "
           "operation forms are reached from §4.9.1's ReadableByteStreamTee, which passes a branch's own "
           "controller, and never from a page");
    if (member ? (q == NULL) : !readable_byte_ctrl_is(s->hdr.this_val)) {
        JS_FreeValue(ctx, cb_result);
        JS_ThrowTypeError(ctx, member ? "not a ReadableStreamBYOBRequest"
                                      : "not a ReadableByteStreamController");
        return JS_STEP_ABRUPT;
    }

    if (s->hdr.stage == BQ_ENTER) {
        stream_work_start(&s->w);
        byte_commit_start(&s->cm);
        s->rethrow = s->ctrl = JS_UNDEFINED;
        s->n = 0;
        s->hdr.stage = BQ_NUM;
    }

    if (s->hdr.stage == BQ_NUM) {
        if (s->hdr.arg == BQ_OP_RESPOND) {
            /* An abstract operation converts nothing: its caller computed the number. */
            JSValueConst a0 = s->hdr.argc > 0 ? s->hdr.argv[0] : JS_UNDEFINED;
            DCHECK(JS_IsNumber(a0),
                   "§4.9.5's ReadableByteStreamControllerRespond was handed a bytesWritten that is not a "
                   "number — the coercion is §4.8's member's, and this entry's callers are this engine's own");
            if (JS_IsNumber(a0)) JS_ToFloat64(ctx, &s->n, a0);
        }
        if (s->hdr.arg == BQ_RESPOND) {
            /* Web IDL's `[EnforceRange] unsigned long long`, converted before the member's own steps. */

            /* Named residual. Not covered: Web IDL §3.2.4.9's ConvertToInt, which takes the integer part first
               and refuses what is over 2^53 - 1; here a fraction is refused and the bound is 2^64. An unknown
               bytesWritten is taken as its example. Next diff builds: idl_number_of over the converted value,
               as BR_INTO has it, with the two forks over 0 and the room left; readable_stream.c's
               autoAllocateChunkSize needs the same. Absence shows as: `respond(1.5)` throws, where Chrome 159
               responds with 1. */
            double x = 0;
            r = step_todouble_run(ctx, &s->hdr, s->hdr.argc > 0 ? s->hdr.argv[0] : JS_UNDEFINED,
                                  cb_result, &x, out_cb, out_argc);
            if (r > 0) return r;
            if (r < 0) return JS_STEP_ABRUPT;
            cb_result = JS_UNDEFINED;
            if (!isfinite(x) || x != trunc(x) || x < 0 || x > 18446744073709551615.0) {
                JS_ThrowTypeError(ctx, "bytesWritten is outside the range of an unsigned long long");
                return JS_STEP_ABRUPT;
            }
            s->n = x;
        }
        s->hdr.stage = BQ_START;
    }

    if (s->hdr.stage == BQ_START) {
        JSValue first;
        double filled, blen, off, elem;
        int vt;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        if (member && JS_IsUndefined(q->controller)) {
            JS_ThrowTypeError(ctx, "this BYOB request has already been responded to");
            return JS_STEP_ABRUPT;
        }
        s->ctrl = JS_DupValue(ctx, member ? q->controller : s->hdr.this_val);
        c = bctrl_of(s->ctrl);
        DCHECK(c != NULL, "a BYOB request held something that is not a ReadableByteStreamController");
        d = rs_stream_data(c->stream);
        DCHECK(d != NULL, "a byte controller's stream stopped being a ReadableStream");
        DCHECK(byte_pending_n(ctx, c) > 0, "a BYOB request outlived the pull-into it was made for");

        if (!BQ_IS_WITH_VIEW(s->hdr.arg)) {
            if (member) {
                /* §4.8 respond's step 2: the page may have transferred the view's buffer away. §4.9.5's
                   operation does not ask, because §4.9.1's tee gives its branch's view to the source read,
                   which transfers it. */
                JSValue vb = byte_view_parts(ctx, q->view, &off, &blen, &elem, &vt);
                if (JS_IsException(vb)) return JS_STEP_ABRUPT;
                JS_FreeValue(ctx, vb);
                DCHECK(blen > 0, "a BYOB request was made over an empty view");
            }
            first = byte_first_pending(ctx, c);
            filled = rec_num(ctx, first, D_FILLED);
            if (d->state == RS_CLOSED) {
                if (s->n != 0) {
                    JS_FreeValue(ctx, first);
                    JS_ThrowTypeError(ctx, "a closed byte stream can only be responded to with 0 bytes");
                    return JS_STEP_ABRUPT;
                }
            } else {
                DCHECK(d->state == RS_READABLE, "a BYOB request was responded to on an errored stream");
                if (s->n == 0) {
                    JS_FreeValue(ctx, first);
                    JS_ThrowTypeError(ctx, "a readable byte stream cannot be responded to with 0 bytes");
                    return JS_STEP_ABRUPT;
                }
                if (filled + s->n > rec_num(ctx, first, Q_LENGTH)) {
                    JS_FreeValue(ctx, first);
                    JS_ThrowRangeError(ctx, "more bytes were written than the pull-into had room for");
                    return JS_STEP_ABRUPT;
                }
            }
            {
                JSValue buf = rec_obj(ctx, first, Q_BUFFER);
                JSValue nb = byte_transfer(ctx, buf);
                JS_FreeValue(ctx, buf);
                if (JS_IsException(nb)) { JS_FreeValue(ctx, first); return JS_STEP_ABRUPT; }
                JS_SetPropertyStr(ctx, first, Q_BUFFER, nb);
            }
            JS_FreeValue(ctx, first);
        } else {
            /* §4.9.5's ReadableByteStreamControllerRespondWithNewView: the descriptor takes the new view's buffer. */
            JSValueConst nv = s->hdr.argc > 0 ? s->hdr.argv[0] : JS_UNDEFINED;
            JSValue vb = byte_view_parts(ctx, nv, &off, &blen, &elem, &vt);
            size_t vbuflen = 0;

            if (JS_IsException(vb)) return JS_STEP_ABRUPT;
            if (!JS_GetArrayBuffer(ctx, &vbuflen, vb)) { JS_FreeValue(ctx, vb); return JS_STEP_ABRUPT; }
            first = byte_first_pending(ctx, c);
            filled = rec_num(ctx, first, D_FILLED);
            if (d->state == RS_CLOSED) {
                if (blen != 0) goto view_type_error;
            } else {
                DCHECK(d->state == RS_READABLE, "a BYOB request was responded to on an errored stream");
                if (blen == 0) goto view_type_error;
            }
            if (rec_num(ctx, first, Q_OFFSET) + filled != off ||
                rec_num(ctx, first, D_BUFLEN) != (double)vbuflen ||
                filled + blen > rec_num(ctx, first, Q_LENGTH)) {
                JS_FreeValue(ctx, first);
                JS_FreeValue(ctx, vb);
                JS_ThrowRangeError(ctx, "the view responded with does not describe the region the pull-into "
                                        "asked to be filled");
                return JS_STEP_ABRUPT;
            }
            {
                JSValue nb = byte_transfer(ctx, vb);
                JS_FreeValue(ctx, vb);
                if (JS_IsException(nb)) { JS_FreeValue(ctx, first); return JS_STEP_ABRUPT; }
                JS_SetPropertyStr(ctx, first, Q_BUFFER, nb);
            }
            JS_FreeValue(ctx, first);
            s->n = blen;
            goto responded;
        view_type_error:
            JS_FreeValue(ctx, first);
            JS_FreeValue(ctx, vb);
            JS_ThrowTypeError(ctx, d->state == RS_CLOSED
                                   ? "a closed byte stream can only be responded to with an empty view"
                                   : "a readable byte stream cannot be responded to with an empty view");
            return JS_STEP_ABRUPT;
        }
    responded:
        if (byte_respond_internal(ctx, s->ctrl, c, d, &s->cm, s->n) < 0) {
            /* A remainder that could not be cloned errors the controller, and the member throws the same exception. */
            s->w.err = JS_GetException(ctx);
            s->rethrow = JS_DupValue(ctx, s->w.err);
            byte_clear_pending(ctx, s->ctrl, c);
            byte_reset_queue(ctx, s->ctrl, c);
            readable_byte_clear_algorithms(ctx, s->ctrl);
            s->w.settle = S_ERR_SET;
            s->hdr.stage = BQ_SETTLE;
        } else {
            s->hdr.stage = BQ_COMMIT;
        }
    }

    c = bctrl_of(s->ctrl);
    DCHECK(c != NULL, "a BYOB request member resumed without the controller it had responded to");
    d = rs_stream_data(c->stream);
    DCHECK(d != NULL, "a byte controller's stream stopped being a ReadableStream");

    if (s->hdr.stage == BQ_COMMIT) {
        r = byte_commit_run(ctx, &s->w, &s->cm, d, cb_result, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        cb_result = JS_UNDEFINED;
        s->hdr.stage = BQ_PULL;
        s->w.pull = P_TEST;
    }
    if (s->hdr.stage == BQ_SETTLE) {
        r = rs_settle_run(ctx, &s->w, c->stream, d, cb_result, out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        JS_Throw(ctx, s->rethrow);
        s->rethrow = JS_UNDEFINED;
        return JS_STEP_ABRUPT;
    }

    DCHECK(s->hdr.stage == BQ_PULL, "a BYOB request member resumed in a stage it never parks in");
    r = readable_byte_pull_run(ctx, &s->w, s->ctrl, cb_result, out_cb, out_argc);
    if (r > 0) return r;
    if (r < 0) return JS_STEP_ABRUPT;
    return JS_STEP_DONE;
}

#define BQ_DEF(i) { sizeof(JSByobReqState), js_byobreq_step, NULL, (i), \
                    .catches_abrupt = 1, .visit = js_byobreq_visit, \
                    .algorithm = "Streams §4.8 respond(bytesWritten) / respondWithNewView(view), and the two " \
                                 "§4.9.5 operations they perform", \
                    .steps = BQ_STEPS }
static const JSTrampStepDef js_byobreq_defs[BQ_N] = {
    BQ_DEF(BQ_RESPOND), BQ_DEF(BQ_RESPOND_VIEW), BQ_DEF(BQ_OP_RESPOND), BQ_DEF(BQ_OP_RESPOND_VIEW),
};
#undef BQ_DEF

/* §4.5.1's dictionary. `read` is a step machine, so it drives the conversion itself (idl_dict_walk_run). */
static const IdlDictMember BYOB_READ_OPTIONS[] = {
    { "min", IDL_UNSIGNED_LONG_LONG_ENFORCE, false, NULL, 0, NULL, IDL_DEFAULT_ONE },
};
static const IdlDictDecl BYOB_READ_OPTIONS_DECL = {
    "ReadableStreamBYOBReaderReadOptions", BYOB_READ_OPTIONS,
    (int)(sizeof BYOB_READ_OPTIONS / sizeof BYOB_READ_OPTIONS[0])
};
/* Its member's atom, for the length of the runtime. */
static const JSAtom *g_byob_read_options_atoms;

#define BR_STAGES(X) \
    X(BR_START, "Streams §4.5 read(view, options) — Web IDL §3.7.7 Operations' brand and §3.2.26 Buffer " \
                "source types' ArrayBufferView, before the dictionary is read") \
    X(BR_OPTIONS, "Web IDL §3.2.17 Dictionary types over ReadableStreamBYOBReaderReadOptions (the `min` " \
                  "[[Get]] and §3.2.4.8's ToNumber are both the page's code)") \
    X(BR_INTO, "Streams §4.5 read() steps 1-11 and §4.9.5's ReadableByteStreamControllerPullInto") \
    X(BR_EMPTYVIEW, "Streams §4.9.5 ReadableByteStreamControllerPullInto's closed branch (constructing the " \
                    "EMPTY view that gives the caller its memory back — %DataView% is a step machine)") \
    X(BR_QUEUEVIEW, "Streams §4.9.5 ReadableByteStreamControllerConvertPullIntoDescriptor, for a pull-into the " \
                    "QUEUE filled outright (the same construct, over the bytes that were written)") \
    X(BR_DRAIN, "Streams §4.9.5 ReadableByteStreamControllerHandleQueueDrain / ReadableByteStreamControllerError " \
                "(what the pull-into's outcome does to the stream before the promise is settled)") \
    X(BR_SETTLE, "Streams §4.5 read()'s read-into request steps (its chunk, close or error steps — settling " \
                 "the promise is the page's code)")
enum { BR_STAGES(JS_STEP_STAGE_ENUM) };
static const char *const BR_STEPS[] = { BR_STAGES(JS_STEP_STAGE_LABEL) NULL };

/* The two questions §4.5's `read` asks of `min`, each a fork over an unknown. A fork's constraint is keyed by
   the source and this string, so the two differ, or one answer would decide both. The driver reads the string
   after the machine has returned, so it is static. */
static const char BR_STEP4_OP[] =
    "Streams §4.5 read(view, options) step 4 (options[\"min\"] is 0)";
static const char BR_STEP56_OP[] =
    "Streams §4.5 read(view, options) steps 5.1/6.1 (options[\"min\"] > the view's element count)";

/* Which question a resume stands at, since both are asked in one stage and an answer must reach the ask that
   made it. */
enum { BR_MIN_STEP4 = 0, BR_MIN_STEP56, BR_MIN_PULL };

typedef struct {
    JSStepHdr hdr;
    StreamWork w;
    JSValue promise;
    JSValue settle;    /* its resolve or reject function, or JS_UNDEFINED once the request is parked */
    JSValue result;    /* what to settle it with */
    JSValue stream;
    /* The descriptor whose view is being built, and what that parks on. A read builds one view at most. */
    JSValue dsc;
    ByteViewCb view_cb;
    /* The dictionary conversion in flight. It has no frames, since no member is a sequence. */
    IdlDictWalk dw;
    /* `min` as converted, which may be an unknown. A value and not a number, because it is the operand of both
       forks. */
    JSValue min_v;
    /* BR_MIN_STEP4 and the rest. */
    uint8_t min_phase;
    uint8_t view_phase;
} JSByobReadState;

static void js_byob_read_visit(JSContext *ctx, void *st, JSStepVisit *v)
{
    JSByobReadState *s = st;
    int i;
    stream_work_visit(ctx, &s->w, v);
    idl_dict_walk_visit(ctx, &s->dw, /*frames*/ NULL, /*frames_cap*/ 0, v);
    v->val(ctx, &s->promise);
    v->val(ctx, &s->settle);
    v->val(ctx, &s->result);
    v->val(ctx, &s->stream);
    v->val(ctx, &s->dsc);
    v->val(ctx, &s->min_v);
    STEP_CB_FOREACH(s->view_cb, i) v->val(ctx, &s->view_cb[i]);
}

static JSValue js_byob_read_fini(JSContext *ctx, void *st, bool take_result)
{
    JSByobReadState *s = st;
    JSValue r = take_result ? s->promise : JS_UNDEFINED;
    (void)ctx;
    if (take_result) s->promise = JS_UNDEFINED;
    return r;
}

/* A failure of `read` is a rejected promise and never a throw (Web IDL §3.7.7 Operations). Settles with the
   live exception. */
static int byob_read_reject(JSContext *ctx, JSByobReadState *s)
{
    JSValue funcs[2];

    JS_FreeValue(ctx, s->result);
    s->result = JS_GetException(ctx);
    DCHECK(JS_IsUndefined(s->promise), "a BYOB read rejected after it had already made its promise");
    s->promise = JS_NewPromiseCapability(ctx, funcs);
    if (JS_IsException(s->promise)) return -1;
    s->settle = funcs[1];
    JS_FreeValue(ctx, funcs[0]);
    s->hdr.stage = BR_SETTLE;
    return 0;
}

static int js_byob_read_step(JSContext *ctx, void *st, JSValue cb_result, JSValue **out_cb, int *out_argc)
{
    JSByobReadState *s = st;
    JSValueConst view = s->hdr.argc > 0 ? s->hdr.argv[0] : JS_UNDEFINED;
    JSValueConst opts = s->hdr.argc > 1 ? s->hdr.argv[1] : JS_UNDEFINED;
    JSValueConst arg;
    JSValue out;
    int r;

    if (s->hdr.stage == BR_START) {
        ReaderData *rd = rs_reader_data(s->hdr.this_val);
        double off = 0, len = 0, elem = 1;
        int vt = 0, i;
        JSValue buf;

        stream_work_start(&s->w);
        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        /* Every owned field is set before anything can fail, because the teardown frees them all. */
        s->promise = s->settle = s->result = s->stream = s->dsc = s->min_v = JS_UNDEFINED;
        STEP_CB_FOREACH(s->view_cb, i) s->view_cb[i] = JS_UNDEFINED;
        s->view_phase = 0;
        s->min_phase = BR_MIN_STEP4;
        if (!rd || !rd->byob) {
            JS_ThrowTypeError(ctx, "not a ReadableStreamBYOBReader");
            { if (byob_read_reject(ctx, s) < 0) return JS_STEP_ABRUPT; goto settle; }
        }
        /* Web IDL §3.2.26 Buffer source types' ArrayBufferView, and §4.5 step 3: a detached view throws the
           same TypeError. */
        buf = byte_view_parts(ctx, view, &off, &len, &elem, &vt);
        if (JS_IsException(buf)) { if (byob_read_reject(ctx, s) < 0) return JS_STEP_ABRUPT; goto settle; }
        JS_FreeValue(ctx, buf);
        STEP_GOTO(s->hdr.stage, BR_OPTIONS, &s->w.phase, &s->view_phase, &s->hdr.get_phase,
                  &s->hdr.num_phase, NULL);
    }

    if (s->hdr.stage == BR_OPTIONS) {
        /* Web IDL §3.2.17 Dictionary types over `options`: the `min` read and its coercion are both the page's
           code. */
        if (!s->dw.started) {
            /* Step 1, which is the caller's. undefined and null are allowed and give `min` its default. */
            if (!JS_IsObject(opts) && !JS_IsUndefined(opts) && !JS_IsNull(opts)) {
                JS_ThrowTypeError(ctx, "the read options are not a ReadableStreamBYOBReaderReadOptions "
                                       "dictionary");
                { if (byob_read_reject(ctx, s) < 0) return JS_STEP_ABRUPT; goto settle; }
            }
            if (idl_dict_walk_start(ctx, &s->dw, opts, BYOB_READ_OPTIONS, BYOB_READ_OPTIONS_DECL.n,
                                    g_byob_read_options_atoms, BYOB_READ_OPTIONS_DECL.name,
                                    /*iface*/ 0, /*narrow*/ NULL, /*frames*/ NULL, /*frames_cap*/ 0) < 0)
                return JS_STEP_ABRUPT;
        }
        r = idl_dict_walk_run(ctx, &s->hdr, &s->dw, /*frames*/ NULL, /*frames_cap*/ 0, cb_result,
                              out_cb, out_argc);
        cb_result = JS_UNDEFINED;
        if (r > 0) return r;   /* parked in the read of `min` or in its ToNumber */
        if (r < 0) { if (byob_read_reject(ctx, s) < 0) return JS_STEP_ABRUPT; goto settle; }
        {
            JSValue o = idl_dict_walk_take(ctx, &s->dw);
            JSValue mv = idl_dict_get(ctx, o, "min");

            JS_FreeValue(ctx, o);
            DCHECK(!JS_IsUndefined(mv),
                   "§3.2.17 answered with a ReadableStreamBYOBReaderReadOptions carrying no `min` — the IDL "
                   "writes `= 1`, so step 4.1.5 places it for a member the page omitted and this dictionary "
                   "never has a hole where §4.5's steps 4-6 read one");
            /* Taken as a value: an unknown stays one here, and the stage below forks over it. */
            DCHECK(JS_IsUndefined(s->min_v),
                   "§3.2.17's member value was taken twice into one read — BR_OPTIONS reaches this block once "
                   "per read and hands the value to the state, so a second take would overwrite the operand "
                   "the two forks below borrow and leak the reference a sibling still holds");
            s->min_v = mv;
        }
        STEP_GOTO(s->hdr.stage, BR_INTO, &s->w.phase, &s->view_phase, &s->hdr.get_phase,
                  &s->hdr.num_phase, NULL);
    }

    if (s->hdr.stage == BR_INTO) {
        ReaderData *rd = rs_reader_data(s->hdr.this_val);
        StreamData *d;
        ByteCtrlData *c;
        JSValue funcs[2], buf, nb, dsc;
        double off = 0, len = 0, elem = 1, minfill;
        /* `min` as a number, and whether this flow has one. */
        double mnum = 0;
        int have = 0, vt = 0;

        JS_FreeValue(ctx, cb_result);
        cb_result = JS_UNDEFINED;
        DCHECK(rd != NULL && rd->byob, "a BYOB read resumed on something that is not a BYOB reader");
        buf = byte_view_parts(ctx, view, &off, &len, &elem, &vt);
        if (JS_IsException(buf)) { if (byob_read_reject(ctx, s) < 0) return JS_STEP_ABRUPT; goto settle; }
        {
            size_t blen = 0;
            if (!JS_GetArrayBuffer(ctx, &blen, buf)) {
                JS_FreeValue(ctx, buf);
                { if (byob_read_reject(ctx, s) < 0) return JS_STEP_ABRUPT; goto settle; }
            }
            /* §4.5 steps 1 and 2, which come before the questions over `min`. */
            if (len == 0 || blen == 0) {
                JS_FreeValue(ctx, buf);
                JS_ThrowTypeError(ctx, "a BYOB read cannot be given an empty view");
                { if (byob_read_reject(ctx, s) < 0) return JS_STEP_ABRUPT; goto settle; }
            }
        }
        /* The buffer goes back before the forks: the sibling's snapshot is this state, and a reference held in
           a local would leak once for each fork. */
        JS_FreeValue(ctx, buf);
        buf = JS_UNDEFINED;

        /* §4.5 steps 4 to 6 over an unknown `min`: both answers of each question are possible, so each forks,
           whether or not the unknown has an example. The example says only which arm a real session takes. */
        if (concolic_is(s->min_v)) {
            int arm = 0, rc, real;

            /* The example, converted, or none. Read again at every entry, since it runs none of the page's code. */
            have = idl_number_of(ctx, IDL_UNSIGNED_LONG_LONG_ENFORCE, s->min_v, &mnum);

            if (s->min_phase == BR_MIN_STEP4) {
                /* Step 4. Outcome 0 is a `min` that is not 0. */
                real = have ? (mnum == 0 ? 1 : 0) : JS_OUTCOME_REAL_UNSTATED;
                rc = step_fork_run(ctx, &s->hdr, s->min_v, BR_STEP4_OP, 2, real, &arm);
                if (rc) return rc;
                DCHECK(arm == 0 || arm == 1,
                       "a two-armed outcome fork answered with an arm that is neither of them");
                if (arm == 1) {
                    JS_ThrowTypeError(ctx, "a BYOB read's min must not be 0");
                    { if (byob_read_reject(ctx, s) < 0) return JS_STEP_ABRUPT; goto settle; }
                }
                s->min_phase = BR_MIN_STEP56;   /* after the return, so that a sibling's copy still stands at
                                                   the ask */
            }
            /* An example of 0 is not of this flow's world, which answered that `min` is not 0. */
            if (have && mnum == 0) have = 0;

            if (s->min_phase == BR_MIN_STEP56) {
                /* Steps 5.1 and 6.1. `min * elem > len` is both, a DataView's element size being 1. Outcome 0
                   is a `min` that fits. */
                real = have ? (mnum * elem > len ? 1 : 0) : JS_OUTCOME_REAL_UNSTATED;
                rc = step_fork_run(ctx, &s->hdr, s->min_v, BR_STEP56_OP, 2, real, &arm);
                if (rc) return rc;
                DCHECK(arm == 0 || arm == 1,
                       "a two-armed outcome fork answered with an arm that is neither of them");
                if (arm == 1) {
                    JS_ThrowRangeError(ctx, "a BYOB read's min is larger than the view it was given");
                    { if (byob_read_reject(ctx, s) < 0) return JS_STEP_ABRUPT; goto settle; }
                }
                s->min_phase = BR_MIN_PULL;
            }
            /* Nor is an example that does not fit. */
            if (have && mnum * elem > len) have = 0;
            DCHECK(s->min_phase == BR_MIN_PULL,
                   "§4.5's steps 4-6 fell through to the pull-into with a cursor that says one of their two "
                   "asks was never made — every path out of an ask either rejects the read or advances this "
                   "cursor, so a value here means an arm returned without doing either");

            if (!have) {
                DFAIL("§4.5's read reached its pull-into arm with a `min` that has no number: an UNKNOWN "
                      "carrying no example, or one whose example named a world this flow was forced out of. "
                      "Steps 4 and 5.1/6.1 have both been asked, so the value is constrained to [1, the "
                      "view's element count] and no further — §4.9.5's PullInto step 5 (\"Let minimumFill be "
                      "min × elementSize\") then wants a number that only §4.9.5's own "
                      "FillPullIntoDescriptorFromQueue step 9 (\"If maxAlignedBytes ≥ pullIntoDescriptor's "
                      "minimum fill,\") distinguishes, against a queue that does not exist yet at this step. "
                      "So the minimum fill must reach the descriptor AS THE CONCOLIC `min × elementSize` and "
                      "that step 9 must ask step_fork_run over it there, where its other operand is live");
            /* A release build takes 1, the least number this arm allows and the dictionary's default. It
               narrows the unknown. */
                mnum = 1;
            }
        } else {
            have = idl_number_of(ctx, IDL_UNSIGNED_LONG_LONG_ENFORCE, s->min_v, &mnum);
            DCHECK(have,
                   "§3.2.4.8's conversion produced no number for a `min` this arm has already established is "
                   "NOT unknown external input — idl_number_of answers 0 only for an unknown carrying no "
                   "example, so a 0 here is a member value that is neither a Number nor a concolic reaching a "
                   "body whose dictionary declares IDL_UNSIGNED_LONG_LONG_ENFORCE for it");
            DCHECK(mnum >= 0 && mnum <= 9007199254740991.0 && mnum == floor(mnum),
                   "§4.5's `min` reached its steps with a value outside an [EnforceRange] unsigned long long — "
                   "§3.2.4.9's ConvertToInt takes the integer part first and then refuses anything outside "
                   "[0, 2**53-1], so a fraction or an out-of-range magnitude here means nothing converted it");
            if (mnum == 0) {
                JS_ThrowTypeError(ctx, "a BYOB read's min must not be 0");
                { if (byob_read_reject(ctx, s) < 0) return JS_STEP_ABRUPT; goto settle; }
            }
            if (mnum * elem > len) {
                JS_ThrowRangeError(ctx, "a BYOB read's min is larger than the view it was given");
                { if (byob_read_reject(ctx, s) < 0) return JS_STEP_ABRUPT; goto settle; }
            }
        }
        DCHECK(mnum >= 1 && mnum * elem <= len,
               "§4.5's steps 4-6 let a `min` through that §4.9.5's PullInto step 6 asserts against — every arm "
               "of those steps either rejects the read or establishes 1 ≤ min and min × elementSize ≤ the "
               "view's byte length, so a value outside that means an arm returned without deciding");

        /* The buffer again, for the steps below. Nothing of the page's ran since the read above. */
        buf = byte_view_parts(ctx, view, &off, &len, &elem, &vt);
        DCHECK(!JS_IsException(buf),
               "Web IDL §3.2.26 Buffer source types' ArrayBufferView parts answered differently on a second "
               "read inside one stage — step_fork_run runs none of the page's code and byte_view_parts only "
               "reads internal slots, so a change here means the view moved under a flow that was merely "
               "forked");
        if (JS_IsException(buf)) { if (byob_read_reject(ctx, s) < 0) return JS_STEP_ABRUPT; goto settle; }
        if (JS_IsUndefined(rd->stream)) {
            JS_FreeValue(ctx, buf);
            JS_ThrowTypeError(ctx, "this reader has been released");
            { if (byob_read_reject(ctx, s) < 0) return JS_STEP_ABRUPT; goto settle; }
        }
        s->promise = JS_NewPromiseCapability(ctx, funcs);
        if (JS_IsException(s->promise)) { JS_FreeValue(ctx, buf); return JS_STEP_ABRUPT; }
        s->stream = JS_DupValue(ctx, rd->stream);
        d = rs_stream_data(s->stream);
        DCHECK(d != NULL, "a reader's stream stopped being a ReadableStream while it held the lock");
        c = bctrl_of(d->controller);
        DCHECK(c != NULL, "a BYOB reader was holding a stream whose controller is not a byte one");
        /* §4.9.3's ReadableStreamBYOBReaderRead. */
        d->disturbed = 1;
        if (d->state == RS_ERRORED) {
            JS_FreeValue(ctx, buf);
            s->result = JS_DupValue(ctx, d->stored_error);
            s->settle = funcs[1];
            JS_FreeValue(ctx, funcs[0]);
            STEP_GOTO(s->hdr.stage, BR_SETTLE, &s->w.phase, &s->view_phase, &s->hdr.get_phase, NULL);
            goto into_done;
        }
        /* §4.9.5's ReadableByteStreamControllerPullInto step 5: "Let minimumFill be min × elementSize." */
        minfill = mnum * elem;
        nb = byte_transfer(ctx, buf);
        JS_FreeValue(ctx, buf);
        if (JS_IsException(nb)) {
            s->result = JS_GetException(ctx);
            s->settle = funcs[1];
            JS_FreeValue(ctx, funcs[0]);
            STEP_GOTO(s->hdr.stage, BR_SETTLE, &s->w.phase, &s->view_phase, &s->hdr.get_phase, NULL);
            goto into_done;
        }
        dsc = JS_NewObjectProto(ctx, JS_NULL);
        if (JS_IsException(dsc)) {
            JS_FreeValue(ctx, nb);
            JS_FreeValue(ctx, funcs[0]);
            JS_FreeValue(ctx, funcs[1]);
            return JS_STEP_ABRUPT;
        }
        {
            size_t nblen = 0;
            uint8_t *np = JS_GetArrayBuffer(ctx, &nblen, nb);
            CHECK(np != NULL, "a freshly transferred buffer was already detached");
            JS_DefinePropertyValueStr(ctx, dsc, D_BUFLEN, JS_NewFloat64(ctx, (double)nblen), JS_PROP_C_W_E);
        }
        JS_DefinePropertyValueStr(ctx, dsc, Q_BUFFER, nb, JS_PROP_C_W_E);
        JS_DefinePropertyValueStr(ctx, dsc, Q_OFFSET, JS_NewFloat64(ctx, off), JS_PROP_C_W_E);
        JS_DefinePropertyValueStr(ctx, dsc, Q_LENGTH, JS_NewFloat64(ctx, len), JS_PROP_C_W_E);
        JS_DefinePropertyValueStr(ctx, dsc, D_FILLED, JS_NewInt32(ctx, 0), JS_PROP_C_W_E);
        JS_DefinePropertyValueStr(ctx, dsc, D_MINFILL, JS_NewFloat64(ctx, minfill), JS_PROP_C_W_E);
        JS_DefinePropertyValueStr(ctx, dsc, D_ELEM, JS_NewFloat64(ctx, elem), JS_PROP_C_W_E);
        JS_DefinePropertyValueStr(ctx, dsc, D_VIEW, JS_NewInt32(ctx, vt), JS_PROP_C_W_E);
        JS_DefinePropertyValueStr(ctx, dsc, D_READER, JS_NewInt32(ctx, RT_BYOB), JS_PROP_C_W_E);

        if (byte_pending_n(ctx, c) > 0) {
            /* The source is already filling the head of the list, so nothing is pulled. */
            arr_push(ctx, c->pending, dsc);
            rs_park_read(ctx, d, funcs);
            STEP_GOTO(s->hdr.stage, BR_SETTLE, &s->w.phase, &s->view_phase, &s->hdr.get_phase, NULL);
            goto into_done;
        }
        if (d->state == RS_CLOSED) {
            /* The view to answer with may park, so the state takes the descriptor and the function first. */
            s->dsc = dsc;
            s->settle = funcs[0];
            JS_FreeValue(ctx, funcs[1]);
            STEP_GOTO(s->hdr.stage, BR_EMPTYVIEW, &s->w.phase, &s->view_phase, &s->hdr.get_phase, NULL);
            goto into_done;
        }
        if (c->queue_total > 0) {
            bool ready = false;
            if (byte_fill_from_queue(ctx, c, dsc, &ready) < 0) {
                JS_FreeValue(ctx, dsc);
                JS_FreeValue(ctx, funcs[0]);
                JS_FreeValue(ctx, funcs[1]);
                return JS_STEP_ABRUPT;
            }
            if (ready) {
                s->dsc = dsc;
                s->settle = funcs[0];
                JS_FreeValue(ctx, funcs[1]);
                STEP_GOTO(s->hdr.stage, BR_QUEUEVIEW, &s->w.phase, &s->view_phase, &s->hdr.get_phase, NULL);
                goto into_done;
            }
            if (c->close_requested) {
                JS_FreeValue(ctx, dsc);
                JS_ThrowTypeError(ctx, "this byte stream closed with a partial element left in the queue");
                s->w.err = JS_GetException(ctx);
                s->result = JS_DupValue(ctx, s->w.err);
                s->settle = funcs[1];
                JS_FreeValue(ctx, funcs[0]);
                byte_clear_pending(ctx, d->controller, c);
                byte_reset_queue(ctx, d->controller, c);
                readable_byte_clear_algorithms(ctx, d->controller);
                s->w.settle = S_ERR_SET;
                STEP_GOTO(s->hdr.stage, BR_DRAIN, &s->w.phase, &s->view_phase, &s->hdr.get_phase, NULL);
                goto into_done;
            }
        }
        arr_push(ctx, c->pending, dsc);
        rs_park_read(ctx, d, funcs);
        s->w.pull = P_TEST;
        STEP_GOTO(s->hdr.stage, BR_DRAIN, &s->w.phase, &s->view_phase, &s->hdr.get_phase, NULL);
    into_done:;
    }

    if (s->hdr.stage == BR_EMPTYVIEW) {
        JSValue empty = JS_UNDEFINED;

        r = byte_empty_view_run(ctx, &s->view_phase, STEP_CB(s->view_cb), s->dsc, cb_result, &empty,
                                out_cb, out_argc);
        if (r > 0) return r;
        cb_result = JS_UNDEFINED;
        JS_FreeValue(ctx, s->dsc);
        s->dsc = JS_UNDEFINED;
        if (JS_IsException(empty)) return JS_STEP_ABRUPT;
        s->result = rs_read_result(ctx, empty, true);
        if (JS_IsException(s->result)) { s->result = JS_UNDEFINED; return JS_STEP_ABRUPT; }
        STEP_GOTO(s->hdr.stage, BR_SETTLE, &s->w.phase, &s->view_phase, &s->hdr.get_phase, NULL);
    }

    if (s->hdr.stage == BR_QUEUEVIEW) {
        StreamData *qd = rs_stream_data(s->stream);
        JSValue filled_view = JS_UNDEFINED;

        DCHECK(qd != NULL, "the BYOB read machine's stream stopped being a ReadableStream");
        r = byte_convert_pull_into_run(ctx, &s->view_phase, STEP_CB(s->view_cb), s->dsc, cb_result,
                                       &filled_view, out_cb, out_argc);
        if (r > 0) return r;
        cb_result = JS_UNDEFINED;
        JS_FreeValue(ctx, s->dsc);
        s->dsc = JS_UNDEFINED;
        if (JS_IsException(filled_view)) return JS_STEP_ABRUPT;
        s->result = rs_read_result(ctx, filled_view, false);
        if (JS_IsException(s->result)) { s->result = JS_UNDEFINED; return JS_STEP_ABRUPT; }
        /* HandleQueueDrain comes before the chunk steps. */
        if (readable_byte_drained(qd->controller)) {
            readable_byte_clear_algorithms(ctx, qd->controller);
            s->w.settle = S_CLOSE_SET;
        } else {
            s->w.pull = P_TEST;
        }
        STEP_GOTO(s->hdr.stage, BR_DRAIN, &s->w.phase, &s->view_phase, &s->hdr.get_phase, NULL);
    }

    if (s->hdr.stage == BR_DRAIN) {
        StreamData *d = rs_stream_data(s->stream);
        DCHECK(d != NULL, "the BYOB read machine's stream stopped being a ReadableStream");
        r = s->w.settle != S_IDLE ? rs_settle_run(ctx, &s->w, s->stream, d, cb_result, out_cb, out_argc)
                                  : readable_byte_pull_run(ctx, &s->w, d->controller, cb_result,
                                                           out_cb, out_argc);
        if (r > 0) return r;
        if (r < 0) return JS_STEP_ABRUPT;
        cb_result = JS_UNDEFINED;
        STEP_GOTO(s->hdr.stage, BR_SETTLE, &s->w.phase, &s->view_phase, &s->hdr.get_phase, NULL);
    }

settle:
    DCHECK(s->hdr.stage == BR_SETTLE, "the BYOB read machine resumed in a stage it never parks in");
    if (JS_IsUndefined(s->settle)) {
        /* The request is parked, and the controller will answer it. */
        JS_FreeValue(ctx, cb_result);
        return JS_STEP_DONE;
    }
    arg = s->result;
    r = step_call_run(ctx, &s->w.phase, STEP_CB(s->w.cb), s->settle, JS_UNDEFINED, 1, &arg, cb_result, &out,
                      out_cb, out_argc);
    if (r > 0) return r;
    if (JS_IsException(out)) return JS_STEP_ABRUPT;
    JS_FreeValue(ctx, out);
    return JS_STEP_DONE;
}

static const JSTrampStepDef js_byob_read_def = {
    sizeof(JSByobReadState), js_byob_read_step, js_byob_read_fini, 0, .catches_abrupt = 1,
    .visit = js_byob_read_visit,
    .algorithm = "Streams §4.5 read(view, options), through §4.9.5 ReadableByteStreamControllerPullInto",
    .steps = BR_STEPS
};

int readable_byob_read_stepid(void)
{
    return g_byob_read_stepid;
}

void readable_byte_stream_init(JSContext *ctx)
{
    JSRuntime *rt = JS_GetRuntime(ctx);
    JSClassDef cd = { "ReadableByteStreamController", .finalizer = bctrl_finalizer, .gc_mark = bctrl_gc_mark };
    JSClassDef qd = { "ReadableStreamBYOBRequest", .finalizer = byobreq_finalizer, .gc_mark = byobreq_gc_mark };
    int i;

    DCHECK(g_bs_rt == NULL || g_bs_rt == rt, "ReadableByteStreamController was installed into a second runtime");
    if (g_bs_rt == rt) return;
    g_bs_rt = rt;
    /* Declared under readable_stream's row, whose release reaches this file (core/agent_state.h). */
    agent_state_ptr("readable_stream", &g_bs_rt,
                    "the runtime §4.7's and §4.8's classes and their machines were declared in");
    JS_NewClassID(rt, &g_bctrl_class);
    JS_NewClass(rt, g_bctrl_class, &cd);
    agent_state_class("readable_stream", &g_bctrl_class,
                      "§4.7 The ReadableByteStreamController class's class, and this component's declaration latch's brand");
    JS_NewClassID(rt, &g_byobreq_class);
    JS_NewClass(rt, g_byobreq_class, &qd);
    agent_state_class("readable_stream", &g_byobreq_class, "§4.8 The ReadableStreamBYOBRequest class's class");

    for (i = 0; i < 3; i++) {
        g_bctrl_stepids[i] = JS_RegisterStepDef(rt, &js_byte_ctrl_defs[i]);
        CHECK(g_bctrl_stepids[i] >= 0, "streams: no step id for a byte controller member");
        agent_state_id("readable_stream", &g_bctrl_stepids[i], "one of §4.7's three member step machines");
    }
    for (i = 0; i < BQ_N; i++) {
        g_byobreq_stepids[i] = JS_RegisterStepDef(rt, &js_byobreq_defs[i]);
        CHECK(g_byobreq_stepids[i] >= 0, "streams: no step id for a BYOB request member");
        agent_state_id("readable_stream", &g_byobreq_stepids[i], "one of §4.8's member step machines");
    }
    for (i = 0; i < 4; i++) {
        g_byte_rxn_stepids[i] = JS_RegisterStepDef(rt, &js_byte_rxn_defs[i]);
        CHECK(g_byte_rxn_stepids[i] >= 0, "streams: no step id for a §4.9.5 reaction");
        agent_state_id("readable_stream", &g_byte_rxn_stepids[i], "one of §4.9.5's four reaction step machines");
    }
    g_byob_read_stepid = JS_RegisterStepDef(rt, &js_byob_read_def);
    CHECK(g_byob_read_stepid >= 0, "streams: no step id for the BYOB reader's read");
    agent_state_id("readable_stream", &g_byob_read_stepid, "§4.5's read step machine");
    /* idl_dict_declare also checks that the members are listed in the order §3.2.17 reads them. */
    g_byob_read_options_atoms = idl_dict_declare(ctx, &BYOB_READ_OPTIONS_DECL);
    agent_state_ptr("readable_stream", &g_byob_read_options_atoms,
                    "§4.5.1's ReadableStreamBYOBReaderReadOptions member-name handle into the IDL atom pool");
    {
        static const char *const RBC_NAME[RBC_N] = {
            "byteController.enqueue", "byteController.close", "byteController.error",
            "§4.9.5 ReadableByteStreamControllerRespond", "§4.9.5 ReadableByteStreamControllerRespondWithNewView",
        };
        for (i = 0; i < RBC_N; i++) {
            g_byte_ctrl_fn_slot[i] = realm_value_declare(ctx, RBC_NAME[i]);
            agent_state_realm_slot("readable_stream", &g_byte_ctrl_fn_slot[i],
                                   "one of §4.7's and §4.9.5's five captured operations' per-realm value slots");
        }
    }
}

void readable_byte_stream_install_protos(JSContext *ctx)
{
    static const char *const BC_NAMES[3] = { "enqueue", "close", "error" };
    static const char *const BQ_NAMES[2] = { "respond", "respondWithNewView" };
    JSValue global = JS_GetGlobalObject(ctx);
    JSValue ctrl_p, req_p, prev;
    int i;

    DCHECK(g_bctrl_class != 0, "a realm asked for ReadableByteStreamController.prototype before its class");
    prev = JS_GetClassProto(ctx, g_bctrl_class);
    DCHECK(JS_IsNull(prev), "readable_byte_stream_install_protos ran twice in one realm");
    JS_FreeValue(ctx, prev);

    ctrl_p = JS_NewObject(ctx);
    CHECK(!JS_IsException(ctrl_p), "ReadableByteStreamController.prototype could not be allocated");
    idl_interface_tag(ctx, ctrl_p, "ReadableByteStreamController");
    idl_install_accessor(ctx, ctrl_p, "byobRequest", js_bctrl_byob_request, 0, -1);
    idl_install_accessor(ctx, ctrl_p, "desiredSize", js_bctrl_desired, 0, -1);
    for (i = 0; i < 3; i++)
        idl_install_step_method(ctx, ctrl_p, BC_NAMES[i], i == 0 ? 1 : 0, g_bctrl_stepids[i]);
    /* Taken off the prototype before a page can replace them. */
    for (i = 0; i < 3; i++) {
        JSValue fn = JS_GetPropertyStr(ctx, ctrl_p, BC_NAMES[i]);
        CHECK(JS_IsFunction(ctx, fn),
              "streams: a §4.7 controller member §4.9.1's byte tee performs was not installed before capture");
        realm_value_set(ctx, g_byte_ctrl_fn_slot[i], fn);
    }
    {
        JSValue ctor = idl_interface_object(ctx, "ReadableByteStreamController", ctrl_p);
        CHECK(!JS_IsException(ctor), "the byte controller interface object could not be allocated");
        idl_define_global_property_reference(ctx, global, "ReadableByteStreamController", ctor);
    }
    JS_SetClassProto(ctx, g_bctrl_class, ctrl_p);

    req_p = JS_NewObject(ctx);
    CHECK(!JS_IsException(req_p), "ReadableStreamBYOBRequest.prototype could not be allocated");
    idl_interface_tag(ctx, req_p, "ReadableStreamBYOBRequest");
    idl_install_accessor(ctx, req_p, "view", js_byobreq_view, 0, -1);
    for (i = 0; i < 2; i++)
        idl_install_step_method(ctx, req_p, BQ_NAMES[i], 1, g_byobreq_stepids[i]);
    {
        JSValue ctor = idl_interface_object(ctx, "ReadableStreamBYOBRequest", req_p);
        CHECK(!JS_IsException(ctor), "the BYOB request interface object could not be allocated");
        idl_define_global_property_reference(ctx, global, "ReadableStreamBYOBRequest", ctor);
    }
    JS_SetClassProto(ctx, g_byobreq_class, req_p);

    /* The two responds are abstract operations, which no prototype holds. */
    for (i = 0; i < 2; i++) {
        JSValue fn = JS_NewCFunction2(ctx, NULL, i ? "respondWithNewView" : "respond", 1, JS_CFUNC_step,
                                      g_byobreq_stepids[i ? BQ_OP_RESPOND_VIEW : BQ_OP_RESPOND]);
        CHECK(JS_IsFunction(ctx, fn), "streams: a §4.9.5 respond operation could not be minted");
        realm_value_set(ctx, g_byte_ctrl_fn_slot[i ? RBC_RESPOND_VIEW : RBC_RESPOND], fn);
    }
    JS_FreeValue(ctx, global);
}

void readable_byte_stream_free(void)
{
    if (!g_bs_rt) return;
    /* Declares that the release reached this file. The undo at the end of readable_stream_free resets what it
       declared (core/agent_state.h). */
    agent_state_reached("readable_stream");
}
