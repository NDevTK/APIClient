/* A fire-verified PoC's attack: the attacker's ordered acts with the exact bytes each carries. See attack.c. */
#ifndef ENGINE_HOST_SOLVER_ATTACK_H
#define ENGINE_HOST_SOLVER_ATTACK_H
#include "quickjs.h"

struct Flow;

/* The running candidate world `f`'s attack as a JSON array, malloc'd. Its first step is `{"step":"open",
   "address":A,"name":N,"referrer":R}`, where A is the address `ctx`'s document's navigation answered with every
   declared address source the world delivered placed in its component, N (present only for a window-name
   delivery) the name the victim is opened under, and R (present only for a referrer delivery) the address of the
   attacker document it is opened from, each from the bytes those reads answered (concolic_delivered_each,
   location_attack_address). Each message act follows in act order as `{"step":"post","route":R,"origin":O,
   "originOwned":W,"data":D,"after":k}` (act_list_each_post): the delivered origin and data, posted after the
   first k of the person's acts. Each serve act the attacker's server performs precedes the open step, since the
   server holds its answer before the victim is opened, as `{"step":"serve","method":M,"url":U,"body":B}`: the
   request M U under the attacker's site (the world's serve act, solve_attacker_serve_url) answered with the bytes
   B the world's read of its body source answered. Asserts a candidate is installed and `f` is switched in.
   The record is also a resume recipe across builds, so a step names what it delivers by source, component and
   bytes, and an act by a spec-level anchor, never by a task ordinal, a code position or an ordinal over a
   mutable set; a step kind this array does not yet hold is a new `step` value. */
char *attack_json(JSContext *ctx, const struct Flow *f);

#endif
