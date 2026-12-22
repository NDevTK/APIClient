/* A delivered reply's record, held once by what the zone stated: the digest of its text and its body's shared buffer
   (solver/reply_bytes.h). The zone answers a request identical to one it holds the answer of from that answer, so a
   frontier whose members each ask for one address is stated one reply many times, and each statement is this value
   again. A reply record is read and never written after it is built, except a streamed one, which is not held.
   Host-side state like the body store: no COW delta captures it, and it is released with the frontier. */
#ifndef ENGINE_HOST_SOLVER_REPLY_VALUE_H
#define ENGINE_HOST_SOLVER_REPLY_VALUE_H

#include <stdint.h>

#include "quickjs.h"

#define REPLY_VALUE_DIGEST_LEN 32

/* The value held for the text of this SHA-256 and `body`, the body store's buffer: a new reference, or JS_UNDEFINED. */
JSValue reply_value_held(JSContext *ctx, const uint8_t digest[REPLY_VALUE_DIGEST_LEN], JSValueConst body);

/* Holds `value` for them, where none is held. */
void reply_value_hold(JSContext *ctx, const uint8_t digest[REPLY_VALUE_DIGEST_LEN], JSValueConst body,
                      JSValueConst value);

/* The replies answered with a value already held. */
long reply_value_shared(void);

/* Releases every value. Called at the frontier's teardown, before the body store's. */
void reply_value_reset(JSContext *ctx);

#endif
