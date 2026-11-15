/* A fire-verified PoC's attack: the attacker's ordered acts with the exact bytes each carries. See attack.c. */
#ifndef ENGINE_HOST_SOLVER_ATTACK_H
#define ENGINE_HOST_SOLVER_ATTACK_H
#include "quickjs.h"

/* The running candidate world's attack as a JSON array, malloc'd: `[{"step":"open","address":A,"name":N,
   "referrer":R}]`, where A is the address `ctx`'s document's navigation answered with every declared address
   source the world delivered placed in its component, N (present only for a window-name delivery) the name the
   victim is opened under, and R (present only for a referrer delivery) the address of the attacker document it
   is opened from, each from the bytes those reads answered (concolic_delivered_each, location_attack_address).
   Asserts a candidate is installed.
   The record is also a resume recipe across builds, so a step names what it delivers by source, component and
   bytes, and an act by a spec-level anchor, never by a task ordinal, a code position or an ordinal over a
   mutable set; a step kind this array does not yet hold is a new `step` value beside `open`. */
char *attack_json(JSContext *ctx);

#endif
