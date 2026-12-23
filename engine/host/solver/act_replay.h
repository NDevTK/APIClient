/* The acts a solving instance re-executes as recorded inputs. A path performs each at the first task boundary where
 * its due point holds (solver/recipe.h's `after` and `readiness`) and its target exists, in order, so a path performs
 * an act only after every act before it. A re-fire's member performs its recipe's `A` entries, the person's and the
 * tool's; any other path of an instance re-executing the person's presented world performs the person's acts that
 * world performed (solver/act_record.c states each as a `person.act` notice), which the zone relays here in
 * performed order. Where a path performed each is an input of the path (flow.h's PersonPath), so a re-execution of
 * it performs each at that point, whenever the zone relayed it. See act_replay.c. */
#ifndef ENGINE_HOST_SOLVER_ACT_REPLAY_H
#define ENGINE_HOST_SOLVER_ACT_REPLAY_H

#include <stdbool.h>

#include "quickjs.h"
#include "solver/flow.h"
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
/* Whether the person answers path `f`'s unload prompt: it re-executes the person's world relayed to this instance,
   or the next act a resumed park's list states for it is that answer; and it is no re-fire's member. */
bool act_replay_follows_person(const struct Flow *f);
/* Whether a path at rest waits on the zone for the person's next act: the person's world still runs, the path is no
   re-fire's member, and it has performed every act relayed. */
bool act_replay_awaits_person(const struct Flow *f);

/* The running flow `f` performed the next of the person's acts here: its point is logged, or is the one its path
   logged. Nothing for a re-fire's member, whose recipe states its acts, nor in the person's own world. */
void act_replay_took(struct Flow *f);
/* Whether path `f` may perform act `k` of its list at this boundary: a path that took it before takes it at that
   point again, or where it rests (`resting`) if a path sharing its route only in part never stands there, and a
   replay below its recorded coordinate takes no act its path had not taken. */
bool act_replay_point_reached(const struct Flow *f, int k, bool resting);
/* Whether path `f` holds back the answers not yet landed on it: the reply its next act is due on has landed (`after`
   names the last one delivered before the act), so an answer that landed now would come before an act the recorded path took
   first. Where a path held them is logged, so a re-execution of it holds them there. */
bool act_replay_holds_answers(JSContext *ctx, struct Flow *f);
/* Whether path `f` took its next act before, so that its point states where it takes it again. */
bool act_replay_logged(const struct Flow *f);
/* `f`, holding answers back, has nothing left to run and cannot take the act: they land, the act after them. */
void act_replay_yield(struct Flow *f);
/* `dst`, which holds none, takes the points of `src`, with `done` of them performed on its run; and gives them back. */
void act_replay_path_share(PersonPath *dst, const PersonPath *src, int done);
void act_replay_path_release(PersonPath *p);
/* The candidate `f`, at the start of its route's path or at a snapshot of it, owes the points of `route` its run has
   not performed. */
void act_replay_route_owed(struct Flow *f, const PersonPath *route);

/* The person's acts a park writes. A list of them: how many it holds, and act `i` as act_replay_add takes it. */
int act_replay_list_n(int list);
const char *act_replay_list_text(int list, int i);
/* Whether the park states `f`'s person path: its list holds an act and it is no re-fire's member. */
bool act_replay_parked(const struct Flow *f);
/* Point `i` of the points `p` took. */
PathPoint act_replay_point(const PersonPath *p, int i, ActHold *hold);
/* A resumed park's list, of a person's world that ended with its session: opened empty, then each act appended
   (act_replay_add's answer); and the path of a resumed member over it, its points appended in order. */
int act_replay_list_resumed(void);
const char *act_replay_list_add(int list, const char *record);
void act_replay_path_resumed(struct Flow *f, int list, ActHold hold);
void act_replay_point_resumed(struct Flow *f, PathPoint at, ActHold hold);

/* The index of the next act path `f` performs in its list, or -1 when it has performed every act of it. */
int act_replay_next(const struct Flow *f);
/* How many acts of its list path `f` has performed. */
int64_t act_replay_done(const struct Flow *f);
/* Act `k` of path `f`'s list, borrowed for the instance's life. */
const RecipeAct *act_replay_at(const struct Flow *f, int k);
/* Whether `f`'s path has consumed act `k`'s due input: the reply its `after` names was delivered, by its occurrence among
   the observed replies of that method, URL and body; an act's due point naming the act before it or nothing holds.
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
