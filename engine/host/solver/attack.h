/* A fire-verified PoC's attack: the attacker's ordered acts with the exact bytes each carries. See attack.c. */
#ifndef ENGINE_HOST_SOLVER_ATTACK_H
#define ENGINE_HOST_SOLVER_ATTACK_H
#include "quickjs.h"

/* The running candidate world's attack as a JSON array, malloc'd: `[{"step":"open","address":A}]`, where A is the
   address of `ctx`'s document with every declared address source the world delivered placed in its component,
   from the bytes those reads answered (concolic_delivered_each, location_attack_address). Asserts a candidate
   is installed. */
char *attack_json(JSContext *ctx);

#endif
