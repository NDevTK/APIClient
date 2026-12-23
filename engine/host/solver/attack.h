/* A fire-verified PoC's attack: the attacker's ordered acts with the exact bytes each carries. See attack.c. */
#ifndef ENGINE_HOST_SOLVER_ATTACK_H
#define ENGINE_HOST_SOLVER_ATTACK_H
#include "quickjs.h"
#include "core/json_buf.h"

struct Flow;

/* What an attacker reaches: a path that runs from the declared attacker sources, at whatever values solving picks for
   them, the victim's ordinary acts and what the page itself does with them, where every other decision goes the way the
   visited page takes it. It is one rule for a sink's fire, a recorded request and a way in, in two readings of one
   path: attack_reaches of a page's own path, and attack_missing of a candidate world, whose delivered sources and
   pins it also asks. */
/* Whether `f`'s path is one an attacker reaches: no function driven that no act calls, no state taken as present or
   environment unknown against its example (the priced slots, an order of events excepted), and nothing else supposed (`path_supposed`). */
int attack_reaches(struct Flow *f);
/* How many things `f`'s path rests on that no attacker does, as attack_missing would list them of a fire on it, and into
   `*inputs` how many arms it took over an attacker's source that no value it pinned decides, each of which a candidate
   may leave undelivered. attack_reaches is no question of these inputs. */
int attack_rests(const struct Flow *f, int *inputs);
/* One thing a fire rests on that no attacker's page does. `kind`, owned, is
     `state`     browser or application state the world put in place, which no code of this path wrote; `by` is then
                 who else could, CookieSetter bits (core/loader/cookie_jar.h), 0 for nobody known;
     `typed`     the payload typed by the person, who would attack themself: typing is an ordinary act, and its bytes
                 are the person's own;
     `caller`    a function no act and no seen code calls, by its locator (quickjs.h's JS_OrphanHash);
     `peer`      a message or call another instance's document made on a path of its own that was forced or driven, by
                 the address of the document that took it;
     `address`   an opened document whose address no attacker opens;
     `input-arm` an attacker's source the path asks something of and the world does not deliver;
   or the word of a priced or noted decision (flow_priced_token, concolic_conditions_each). `name` is owned. */
typedef struct { char *kind, *name; unsigned by; } AttackMissing;
/* What the running fire in candidate world `f`, whose delivery root is `root`, rests on so, `*n` entries, owned
   (attack_missing_free); 0 of them is a fire its record alone performs. */
AttackMissing *attack_missing(JSContext *ctx, struct Flow *f, const char *root, int *n);
void attack_missing_free(AttackMissing *m, int n);
/* `m` as `[{"kind":..,"name":..[,"by":["sibling-subdomain","plain-http"]]},..]`. */
void attack_missing_json(JsonBuf *b, const AttackMissing *m, int n);

/* The steps attack_json states, each naming what it delivers by source, component and bytes, and an act by a spec-level
   anchor, so that the record is also a resume recipe across builds. In order:
     serve  `{"step":"serve","method":M,"url":U,"body":B}`, the request M U under the attacker's site
            (solve_attacker_serve_url) answered with the bytes the world's read of its body source answered;
     open   `{"step":"open","address":A[,"notAsked":[..]][,"name":N][,"referrer":R]}` (below);
     file   `{"step":"file","source":S,"text":V}`, the bytes of a file the attacker's page hands the person, dropped on
            the page or chosen for it;
     post   `{"step":"post","route":R,"origin":O,"originOwned":W,"data":D,"after":k}`, a message act (act_list_each_post)
            posted after the first k of the person's acts, with `"frames"` and `"windows"` (listener_act_frames,
            listener_act_windows) where the document that receives it is framed by the opened one. */
/* The open step: A is the address of the document the attacker opens to reach the fire's (attacker_window_opened,
   window_proxy_opened_address), with every address source the world delivered placed in its component, N the window
   name of a window-name delivery, and R the attacker document's address of a referrer delivery; without R the page is
   opened with no referrer (`no-referrer`), as the world's reads answered. `notAsked` lists what differs between the
   request for A and the one that fetched this document, each `{"what":"path"}`, `{"what":"query"}`, the witness marker
   apart, or `{"what":"headers","headers":[{"name":H,"sent":V,"opened":V}..]}` (attack_set_seen), a null V a header not
   sent: no run asked the server for A so, and that it answers with this document is claimed and not observed. */
/* How the server was seen to tell the root document's load from an attacker's page's, stated by the zone before the
   frontier is seeded, one line for each header: `name<TAB>sent<TAB>opened<TAB>framed`, what the load had and what the
   attacker's page sends when it opens the address and when it frames it, each empty for none. attack_free drops it. */
void attack_set_seen(const char *seen);
/* `,"notAsked":[..]` onto `b` where the headers `seen` (attack_set_seen's lines) names differ for another page the attacker
   opens on the way, nothing where none does. */
void attack_seen_not_asked(JsonBuf *b, const char *seen);
void attack_free(void);
/* The running candidate world `f`'s attack as a JSON array of those steps, malloc'd: what a finding is proven by, so
   the world's attack_missing is empty. `*claimed`, where given, is A where the open step has a `notAsked`, malloc'd,
   else NULL.
   State the page's own code writes from an attacker's value is no missing state: that world delivers the attacker's
   source, and the act of opening the page again (engine.c's engine_open_again), or another page of the origin that uses
   what it stored (state_chain.h), has the second load read what the first stored. */
char *attack_json(JSContext *ctx, const struct Flow *f, char **claimed);

#endif
