/* The acts a run performed, in performance order, as the `acts` a PoC or a recipe states. See act_list.c. */
#ifndef ENGINE_HOST_SOLVER_ACT_LIST_H
#define ENGINE_HOST_SOLVER_ACT_LIST_H

struct Flow;

/* The acts `f` performed, as the envelope's `acts` array in performance order (its drives' acts and its
   modelled user acts), malloc'd, or NULL when `f` has neither. `*no_act` is set where a called member of the
   chain has no act a page user can perform: a browser never makes that call. Members a resumed drive has not
   built a call for yet are not part of the path. A message act states the origin and data `f` delivers for it,
   or else what their domains compose (message_compose_origin, message_compose): then `*unsolved` is raised, the
   compositions are appended to `*dl` (flow_deliveries_text's format, malloc'd, NULL for none) and `*refused`
   takes the first data composition's refusal (malloc'd). */
char *act_list_json(const struct Flow *f, int *no_act, int *unsolved, char **refused, char **dl);
/* How many members of `f`'s chain it has called, the first of `orphan_chain`. */
int act_list_called(const struct Flow *f);
/* How many acts act_list_json states for `f`. */
int act_list_n(const struct Flow *f);
/* act_list_json's acts up to `f`'s member `upto` - 1, which `f` has called: the members before it and the user acts
   performed before it, the acts a run performs to reach that member. */
char *act_list_json_upto(const struct Flow *f, int upto, int *no_act, int *unsolved, char **refused, char **dl);
/* Whether every member of `f`'s chain it has called states an act a page user can perform, so a browser reaches
   what `f` reached through acts a person performs; 1 for a flow that called no drive. act_list_json's `*no_act` is
   its negation. */
int act_list_drivable(const struct Flow *f);
/* Each message act of `f`'s chain, in act_list_json's order, as the post a PoC's attack states: `after` is how
   many of the other acts (the person's) stand before it, `route` the act's route (`opener`, `frame` or `none`),
   `origin` (a JSON String) and `data` (JSON) the values `f` delivered for it, `owned` who holds that origin
   (`attacker-site` or `registered-domain`), and `frames` the act's (listener_act_frames, NULL for a post to the
   opened document itself) and `windows` its listener_act_windows, all borrowed. A PoC's acts are solved, so both values are delivered,
   which is asserted. A flow act_list_json states no acts for (`*no_act`) has no posts either. */
typedef void (*ActPostFn)(void *ud, int after, const char *route, const char *origin, const char *owned,
                          const char *data, const char *frames, const char *windows);
void act_list_each_post(const struct Flow *f, ActPostFn fn, void *ud);
/* The origin and data of every message act `f`'s chain performed, each composed from its domain
   (message_compose_origin, message_compose), with `payload` at `inject` in the message whose data `inject` is or
   is a member of: the deliveries (in flow_deliveries_text's format, malloc'd) a candidate runs under, each origin
   once per candidate as `<origin source>#<v>` for the variant runs to choose among. NULL where the chain has no
   message act or a composition refuses. */
char *act_list_message_deliveries(const struct Flow *f, const char *inject, const char *payload);

#endif
