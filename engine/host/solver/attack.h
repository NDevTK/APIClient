/* A fire-verified PoC's attack: the attacker's ordered acts with the exact bytes each carries. See attack.c. */
#ifndef ENGINE_HOST_SOLVER_ATTACK_H
#define ENGINE_HOST_SOLVER_ATTACK_H
#include "quickjs.h"

struct Flow;

/* The running candidate world `f`'s attack as a JSON array, malloc'd. Its first step is `{"step":"open",
   "address":A,"name":N,"referrer":R}`: A is the address of the document the attacker opens to reach `ctx`'s
   (attacker_window_opened, window_proxy_opened_address), with every declared address source the world delivered placed in its component, N the window name of a window-name delivery, and R the
   attacker document's address of a referrer delivery, each from the bytes those reads answered. A step without R opens
   the page with no referrer (`no-referrer`), which is what the world's reads of it answered. An open step whose
   address has another path than the document's, the witness marker apart, also carries `"serverClaim":"same-document"`, since no fire here
   decides whether the server answers it with this document; `*claimed`, where `claimed` is given, is then that
   address (malloc'd), else NULL. */
/* Each message act follows in act order as `{"step":"post","route":R,"origin":O,"originOwned":W,"data":D,"after":k}`
   (act_list_each_post), posted after the first k of the person's acts, with `"frames":[…]` and `"windows":[…]` (listener_act_frames,
   listener_act_windows) where the document that receives it is framed by the opened one. Each act of the attacker's server precedes the
   open step as `{"step":"serve","method":M,"url":U,"body":B}`: the request M U under the attacker's site
   (solve_attacker_serve_url) answered with the bytes B the world's read of its body source answered. */
/* Browser state the world delivered precedes those as `{"step":"state","source":S,"value":V,"by":[…]}`: S the state
   as the engine names it (`document.cookie`, `localStorage["k"]`, a member of the state the application puts in the page), V the whole value it must hold when the page opens
   (for `document.cookie` its cookies as the page reads them, joined by "; "), and `by` who but the site's own pages can
   put it there: `sibling-subdomain` (a page of another host under the site's registrable domain) and `plain-http`
   (whoever answers the site's plain HTTP) for a cookie, and nobody, an empty list, for any other.
   A payload a person hands the page is `{"step":"type","source":S,"text":V}` or `{"step":"file",…}`, after the open.

   State the page's own code writes from an attacker's value is no state step: that world delivers the attacker's source,
   and the act of opening the page again (engine.c's engine_open_again) has the second load read what the first stored.

   Named residual. Not covered: that chain where the write and the read stand in two pages of one origin. Next diff
   builds: the open act at another address of the origin. Absence shows as: a state step nobody sets, for an item another
   page of the site writes from its address. */
/* A path that took a check another way than this visit is no such attack's fault: the finding states it as a condition
   (concolic_conditions_each). Why the attack of the running fire, whose delivery root is `root`, cannot be performed from its record alone, a token of search_why's, or NULL where it
   can: `state-not-stated`, a state the payload stands in at a value no step sets whole, or that its store cannot hold;
   `input-not-stated`, an attacker's source the path asks something of that no step sets; and `address-not-openable`, an opened document whose address no attacker opens. `*what` names the state or the address,
   malloc'd. */
/* The root document's load was not an attack's own open of its address, which every open step then says (`"opening":"untried"`).
   `seen` is how the server was seen to tell the two apart, in the zone's lines: `H<TAB>name<TAB>sent<TAB>opened<TAB>framed`,
   a header the load had as `sent` and the attacker's page sends as `opened` when it opens the address and as `framed` when it
   frames it, each empty for none; and `O` where the zone asks the server for the attack's open. An attack that sends such a
   header otherwise, or that the zone asks for, claims that the server sends the document there too, with those headers as
   `answeredTo`. Stated before the frontier is seeded; attack_free drops it. */
void attack_set_seen(const char *seen);
void attack_free(void);
const char *attack_unstated(JSContext *ctx, const struct Flow *f, const char *root, char **what);
/* The record is also a resume recipe across builds: a step names what it delivers by source, component and bytes, and
   an act by a spec-level anchor, never by a task ordinal, a code position or an ordinal over a mutable set. */
char *attack_json(JSContext *ctx, const struct Flow *f, char **claimed);

#endif
