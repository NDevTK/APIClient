/* The acts a solving instance re-executes as recorded inputs. A path performs each at the first task boundary where
 * its due point holds (solver/recipe.h's `after` and `readiness`) and its target exists, in order, so a path performs
 * an act only after every act before it. A re-fire's member performs its recipe's `A` entries, the person's and the
 * tool's; any other path of an instance re-executing the person's presented world performs the person's acts that
 * world performed (solver/act_record.c states each as a `person.act` notice), which the zone relays here in
 * performed order. See act_replay.c. */
#ifndef ENGINE_HOST_SOLVER_ACT_REPLAY_H
#define ENGINE_HOST_SOLVER_ACT_REPLAY_H

#include <stdbool.h>

#include "quickjs.h"
#include "solver/recipe.h"

struct Flow;

/* This solving instance re-executes the person's presented world, whose acts the zone relays until that world
   ends; stated once, before the frontier is seeded. */
void act_replay_set_person(void);
/* The person's next act, `kind \t document \t target \t detail \t after \t readiness` as the person's world stated
   it (`none` for no due input), appended to the acts every path performs. Answers NULL, or why the record is no
   act of that grammar, appending nothing. */
const char *act_replay_add(const char *record);
/* The person's world ended: no act follows those relayed. */
void act_replay_person_ended(void);
/* Whether this instance re-executes the person's world and that world still runs, so its last timeline may not
   finish (engine.h's engine_held_open). */
bool act_replay_person_live(void);
/* Whether path `f` performs the person's acts this instance relayed: it re-executes the person's world and is no
   re-fire's member. */
bool act_replay_follows_person(const struct Flow *f);
/* Whether a path at rest waits on the zone for the person's next act: the person's world still runs, the path is no
   re-fire's member, and it has performed every act relayed. */
bool act_replay_awaits_person(const struct Flow *f);

/* The index of the next act path `f` performs in its list, or -1 when it has performed every act of it. */
int act_replay_next(const struct Flow *f);
/* Act `k` of path `f`'s list, borrowed for the instance's life. */
const RecipeAct *act_replay_at(const struct Flow *f, int k);
/* Whether `f`'s path has consumed act `k`'s due input: the reply its `after` names, by its occurrence among the
   observed replies of that method, URL and body; an act's due point naming the act before it or nothing holds.
   Answered from the rows of `f`'s reply trail added since its last ask, so a path asks in time linear in the
   replies it consumed in all. */
bool act_replay_input_consumed(JSContext *ctx, struct Flow *f, int k);
/* The rank of HTML §3.1.5's readiness `r` in its order: loading, interactive, complete. */
int act_replay_readiness_rank(const char *r);
/* Whether `f`'s next act is the tool's activation of the Window whose realm is `ctx` and is due: its document is that
   Window's (its target the document), fully active, at the recorded readiness or later, and `f`'s path consumed its
   due input. Asked at a read of that Window's activation state (core/html/user_activation.c), where the act is
   performed. */
bool act_replay_activation_due(JSContext *ctx, struct Flow *f);

#endif
