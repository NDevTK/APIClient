/* A delivered reply's body bytes, stored once by content: every reply record whose body is the same byte sequence
   holds the same immutable ArrayBuffer, so a resource the zone answers again (a re-delivery, an answer from its
   cache) costs a reference rather than a copy, and the instance holds each distinct body once. Host-side state
   like the reply record store (solver/reply_record.h): no COW delta captures it, the buffers it holds are never
   written (immutable), and it is released with the frontier. */
#ifndef ENGINE_HOST_SOLVER_REPLY_BYTES_H
#define ENGINE_HOST_SOLVER_REPLY_BYTES_H

#include <stddef.h>
#include <stdint.h>

#include "quickjs.h"

/* The immutable ArrayBuffer holding `bytes[0 .. n)`, a new reference the caller owns: the one already stored for
   that byte sequence, or a copy stored now. `bytes` is borrowed. JS_EXCEPTION when the copy could not be funded. */
JSValue reply_bytes_intern(JSContext *ctx, const uint8_t *bytes, size_t n);

/* Whether `v` is a buffer the store holds: the one reply_bytes_intern answers for its bytes, never a buffer of equal
   bytes made elsewhere. */
int reply_bytes_holds(JSValueConst v);

/* The bytes the store holds (one per distinct body) and the deliveries it answered with a stored buffer. */
size_t reply_bytes_held(void);
long   reply_bytes_shared(void);

/* Releases the store's references. Called at the frontier's teardown, beside reply_record_reset. */
void reply_bytes_reset(JSContext *ctx);

#endif
