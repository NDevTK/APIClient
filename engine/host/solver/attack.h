/* A fire-verified PoC's attack: the attacker's ordered acts with the exact bytes each carries. See attack.c. */
#ifndef ENGINE_HOST_SOLVER_ATTACK_H
#define ENGINE_HOST_SOLVER_ATTACK_H
#include "quickjs.h"

struct Flow;

/* The running candidate world `f`'s attack as a JSON array, malloc'd. Its first step is `{"step":"open",
   "address":A,"name":N,"referrer":R}`: A is the address that the navigation of the document the attacker opens to
   reach `ctx`'s (attacker_window_opened) answered, with every declared address source the world delivered placed in its component, N the window name of a window-name delivery, and R the
   attacker document's address of a referrer delivery, each from the bytes those reads answered. An open step whose
   address has another path than the document's, the witness marker apart, also carries `"serverClaim":"same-document"`, since no fire here
   decides whether the server answers it with this document; `*claimed`, where `claimed` is given, is then that
   address (malloc'd), else NULL. */
/* Each message act follows in act order as `{"step":"post","route":R,"origin":O,"originOwned":W,"data":D,"after":k}`
   (act_list_each_post), posted after the first k of the person's acts, with `"frames":[…]` where the document that
   receives it is framed by the opened one. Each act of the attacker's server precedes the
   open step as `{"step":"serve","method":M,"url":U,"body":B}`: the request M U under the attacker's site
   (solve_attacker_serve_url) answered with the bytes B the world's read of its body source answered. */
/* The record is also a resume recipe across builds: a step names what it delivers by source, component and bytes, and
   an act by a spec-level anchor, never by a task ordinal, a code position or an ordinal over a mutable set. */
char *attack_json(JSContext *ctx, const struct Flow *f, char **claimed);

#endif
