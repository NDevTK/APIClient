/* What a candidate run's fire proves: the observation that settles it, one per candidate flow. See
   fire_target.c. */
#ifndef ENGINE_HOST_SOLVER_FIRE_TARGET_H
#define ENGINE_HOST_SOLVER_FIRE_TARGET_H

/* FIRE_SINK: an @S search's sink class settles it by its own oracle (solve.c's js_x9 for the marker).
   FIRE_REQUEST: the request an endpoint record witnesses left the engine (endpoint.c's verification
   observation). FIRE_NONE: an exploring flow, which carries no candidate. */
typedef enum { FIRE_NONE = 0, FIRE_SINK, FIRE_REQUEST } FireKind;

/* `sink` is solve.c's static sink-class name for FIRE_SINK and NULL otherwise; `vfy1` is one more than the
   session's verification (solver/witness_verify.h) a FIRE_REQUEST target watches for, and 0 otherwise, so every
   member carrying one names the queue's one record of it. Held by value on a Flow, zero for FIRE_NONE. */
typedef struct {
    FireKind kind;
    const char *sink;
    int vfy1;
} FireTarget;

/* Make `t` (which is FIRE_NONE) a sink target for `sink`, or a request target for the session's verification
   `vfy` (witness_verify_index's answer). */
void fire_target_sink_set(FireTarget *t, const char *sink);
void fire_target_request(FireTarget *t, int vfy);
/* `dst` (FIRE_NONE) takes a copy of `src`, as a fork's arm continues its parent's candidate. */
void fire_target_copy(FireTarget *dst, const FireTarget *src);
/* Back to FIRE_NONE. */
void fire_target_clear(FireTarget *t);
/* The sink target's class and the request target's key (the verification's, borrowed from the session's queue):
   each asserts the kind it is asked of. */
const char *fire_target_sink(const FireTarget *t);
const char *fire_target_key(const FireTarget *t);

#endif
