/* Streams §4.7, §4.8 and §4.9.5: the operations that readable_stream.c performs on a byte controller where
   §4.9.2 calls [[CancelSteps]], [[PullSteps]] and [[ReleaseSteps]] of either kind. Each asserts it was given a
   byte controller. See readable_byte_stream.c. */
#ifndef ENGINE_HOST_BROWSER_CORE_STREAMS_READABLE_BYTE_STREAM_H
#define ENGINE_HOST_BROWSER_CORE_STREAMS_READABLE_BYTE_STREAM_H
#include <stdbool.h>
#include <stdint.h>

#include "quickjs.h"
#include "quickjs-step.h"
#include "core/streams/stream_work.h"

void readable_byte_stream_init(JSContext *ctx);            /* from readable_stream_init */
/* §4.7's and §4.8's prototypes and interface objects. A realm intrinsic of its own, declared after
   readable_stream_install_protos and so run after it. */
void readable_byte_stream_install_protos(JSContext *ctx);
void readable_byte_stream_free(void);

/* Whether `ctrl` is a §4.7 controller. */
bool readable_byte_ctrl_is(JSValueConst ctrl);

/* §4.9.5's SetUpReadableByteStreamController without its start algorithm, which §4.2's constructor runs. The
   values are borrowed. `auto_alloc` is [[autoAllocateChunkSize]], 0 for undefined. Attaches the controller to
   the stream. Returns 0, or -1 with the exception live. */
int readable_byte_ctrl_setup(JSContext *ctx, JSValueConst stream, JSValueConst pull_fn, JSValueConst cancel_fn,
                             JSValueConst source, double hwm, uint64_t auto_alloc);

/* SetUpReadableByteStreamController's reactions to the start promise. */
int readable_byte_start(JSContext *ctx, JSValueConst stream, JSValueConst start_promise);

/* §4.9.5's ReadableByteStreamControllerCallPullIfNeeded, as a sub-sequence of the calling machine. The caller
   sets `w->pull = P_TEST` and calls until it returns 0. */
int readable_byte_pull_run(JSContext *ctx, StreamWork *w, JSValueConst ctrl, JSValue in,
                           JSValue **out_cb, int *out_argc);

/* The parts of §4.7's [[PullSteps]] that differ from §4.6's. The read machine does the rest.
   - has_chunk: the queue holds bytes.
   - take_chunk: the head entry leaves the queue as a Uint8Array over its bytes.
   - drained: the queue is empty and a close was requested, which HandleQueueDrain asks after a take. */
bool    readable_byte_has_chunk(JSValueConst ctrl);
JSValue readable_byte_take_chunk(JSContext *ctx, JSValueConst ctrl);
bool    readable_byte_drained(JSValueConst ctrl);
/* [[PullSteps]]' automatic allocation, before the read request is parked. JS_UNDEFINED, or JS_EXCEPTION when
   the buffer could not be made, which the caller answers with the read request's error steps. */
JSValue readable_byte_auto_allocate(JSContext *ctx, JSValueConst ctrl);

/* §4.7's [[ReleaseSteps]]: the pull-into in progress is kept with the reader type "none", so what is written to
   it next goes to the queue. */
void readable_byte_release_steps(JSContext *ctx, JSValueConst ctrl);

/* Drops the pending pull-intos and the byte queue, as §4.7's [[CancelSteps]] and §4.9.5's
   ReadableByteStreamControllerError both do. */
void readable_byte_clear(JSContext *ctx, JSValueConst ctrl);

/* §4.9.5's ReadableByteStreamControllerClearAlgorithms, and what ReadableStreamCancel reads before it (borrowed). */
JSValueConst readable_byte_cancel_fn(JSValueConst ctrl);
JSValueConst readable_byte_source(JSValueConst ctrl);
void readable_byte_clear_algorithms(JSContext *ctx, JSValueConst ctrl);

/* §4.5's `read(view, options)`, for the reader's prototype in readable_stream.c. */
int readable_byob_read_stepid(void);

/* What §4.9.1's ReadableByteStreamTee performs on a branch: the abstract operations, captured in each realm before
   a page can replace a member. The two responds are §4.9.5's and not §4.8's members: the tee gives its branch's
   BYOB view to the source read, which detaches the view's buffer, and the member throws over a detached one. */
typedef enum { RBC_ENQUEUE = 0,       /* §4.7 enqueue(chunk) */
               RBC_CLOSE,             /* §4.7 close() */
               RBC_ERROR,             /* §4.7 error(e) */
               RBC_RESPOND,           /* §4.9.5 ReadableByteStreamControllerRespond(controller, bytesWritten) */
               RBC_RESPOND_VIEW,      /* §4.9.5 ReadableByteStreamControllerRespondWithNewView(controller, view) */
               RBC_N } ReadableByteCtrlOp;
/* This realm's function. Owned by the caller. */
JSValue readable_byte_ctrl_op(JSContext *ctx, ReadableByteCtrlOp which);

/* §4.9.5's ReadableByteStreamControllerGetBYOBRequest, answered as the [[view]] of the request. The request is
   made and kept, so a later `byobRequest` is the same object. JS_NULL when there is none, JS_EXCEPTION when the
   view could not be made. */
JSValue readable_byte_byob_view(JSContext *ctx, JSValueConst ctrl);

/* Whether [[pendingPullIntos]] is not empty. */
bool readable_byte_has_pending(JSContext *ctx, JSValueConst ctrl);

/* §8.3 Miscellaneous' CloneAsUint8Array, for a tee's second branch. JS_EXCEPTION is its abrupt completion. */
JSValue readable_byte_clone_as_uint8(JSContext *ctx, JSValueConst view);

#endif
