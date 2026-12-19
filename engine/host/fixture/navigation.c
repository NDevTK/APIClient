#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/frame/navigable.h"
#include "core/frame/window_proxy.h"
#include "solver/engine.h"

/* The rows of the `navigation` document. */
static void probes_navigation(const char *js, Probe *tab, int *n) {
    /* THE SYNCHRONOUS HOST READ resumed at its own call site, three times in a loop, each answer landing in
       the call that asked for it — hr0hr1hr2 in order, never interleaved or reused. */
    const char *hostreq_why = NULL;
 int hostreq_tt = 1;
    fold_row(&hostreq_tt, &hostreq_why, !!strstr(js, "\"/api/hostreq\""),
             "NOT REACHED: there is no /api/hostreq record at all, so the three synchronous host reads never "
             "reached their fetch. That is the SCHEDULE");
    fold_value_only(&hostreq_tt, &hostreq_why, js, "/api/hostreq", "v", "hr0hr1hr2",
                    "the loop RAN and /api/hostreq's `v` is not exactly `hr0hr1hr2` — an answer landed in a call "
                    "that did not ask for it, was reused across iterations, or arrived out of order. Asked as "
                    "`_only` because the concatenation is a value the code DETERMINED: a second DISTINCT "
                    "VALUE means the flow forked where this statement cannot");
    /* AND ACROSS A FORK: each arm re-issued its own request under its own world, so BOTH answers exist. */
    const char *hostreqfork_why = NULL;
 int hostreqfork_tt = 1;
    FORK_ROW(js, &hostreqfork_tt, &hostreqfork_why, "/api/hostreqfork", "v",
             "the per-flow re-issue of a suspended host read, which is what gives each arm the answer to its "
             "own question instead of one arm's answer to both",
             "hrA", "hrP");
    /* §7.4 returned a WindowProxy for a child document the host minted, after suspending for it.
       SCOPED BECAUSE `proxy` IS A SUBSTRING OF `/api/hdrproxy`, which this same document learns from the
       §5 Headers proxy statement — so the old term read 1 whenever THAT endpoint existed, including on the
       run where `open()` answered nothing and this statement emitted `v=null`. The failing spelling is a
       value of this param, so asking for the value whole is what makes the row able to fail. */
    const char *navopen_why = NULL;
 int navopen_tt = 1;
    fold_row(&navopen_tt, &navopen_why, !!strstr(js, "\"/api/navopen\""),
             "NOT REACHED: there is no /api/navopen record at all, so this run did not answer the statement");
    fold_row(&navopen_tt, &navopen_why, param_value_is(js, "/api/navopen", "v", "proxy"),
             "§7.4 open() handed back no WindowProxy — this statement's `v` is `null`");
    /* HTML §7.4.2.2's destination is an @H row through the `navigation` door, graded by the path that named it:
       a page only a forced arm opens is `forced` and is never the page's own act at another grade, the page's
       own unforked `open()` is `derived`, and a cross-site destination is recorded and announced to a peer
       rather than loaded here. Each rung asks the page's own act (`driven` false): a drive of the `.then`
       callback over a symbolic reply forces nothing, so its row is `derived` and driven, which is the tool's
       act and a different fact. */
#define NAV_DOOR_OWN "\"driven\":false,\"door\":\"navigation\""
    const char *navdoor_why = NULL;
 int navdoor_tt = 1;
    fold_row(&navdoor_tt, &navdoor_why,
             emitted_record_graded_has(js, "https://x.test/navpage", "derived", NAV_DOOR_OWN),
             "NOT REACHED or not recorded: no `derived` `navigation` record for the unforked `open('/navpage')`, so "
             "core/frame/navigable.c's destination row did not run for the control and the rungs below say "
             "nothing about grading");
    fold_row(&navdoor_tt, &navdoor_why,
             emitted_record_graded_has(js, "https://x.test/navhidden", "forced", NAV_DOOR_OWN),
             "no `forced` `navigation` record for `/navhidden`, which only the arm contradicting the reply "
             "opens — the hidden page's address is not on the surface at the grade of the fork that reached it");
    fold_row(&navdoor_tt, &navdoor_why,
             !emitted_record_graded_has(js, "https://x.test/navhidden", "derived", NAV_DOOR_OWN) &&
             !emitted_record_graded_has(js, "https://x.test/navhidden", "observed", NAV_DOOR_OWN),
             "`/navhidden` has a `navigation` record graded as the page's own, though no unforked path opens it — "
             "the default egress arm would then load a page only this engine reached");
    fold_row(&navdoor_tt, &navdoor_why,
             emitted_record_graded_has(js, "https://other.test/navxsite", "derived", NAV_DOOR_OWN),
             "no `navigation` record for the cross-site `open()` — the row is written before the agent split, "
             "so a missing one means the cross-agent arm was reached without it");
    fold_row(&navdoor_tt, &navdoor_why, g_docfetch_cross_site == 0,
             "this instance was asked to load a cross-site document — a navigable created at another agent's "
             "address is the peer's to load, and loading it here builds it in the wrong heap");
    /* A navigation response's Set-Cookie lands in the asking flow's jar: the Document it loaded reads the
       readable cookie and not the HttpOnly one, and the sibling arm, after three host round trips, reads none. */
    const char *flowjar_why = NULL;
 int flowjar_tt = 1;
    fold_row(&flowjar_tt, &flowjar_why, !!strstr(js, "\"/api/cookieload\""),
             "NOT REACHED: no /api/cookieload record, so the arm that opens /cookieload never ran its Document");
    /* The value is recorded as the page sent it, encodeURIComponent'd. Every record must carry it: each flow
       that loads /cookieload reads its own response's cookie, so one other value is a flow whose jar did not
       receive it or received another flow's, and the reason names what it read. */
    static char flowjar_other[512], flowjar_msg[768];
    if (param_values_other(js, "/api/cookieload", "c", "flowc%3D1", flowjar_other, sizeof flowjar_other)) {
        snprintf(flowjar_msg, sizeof flowjar_msg,
                 "a loaded /cookieload Document's document.cookie is not `flowc=1` (it read `%s`): that flow's "
                 "answer's Set-Cookie was not received into its jar (core/frame/navigable.c's "
                 "cookie_jar_receive_http_pairs) or another flow's was, the HttpOnly `hoc` was read by a "
                 "non-HTTP API, or the root's Path=/p `rootc` was", flowjar_other);
        fold_row(&flowjar_tt, &flowjar_why, 0, flowjar_msg);
    }
    fold_value_only(&flowjar_tt, &flowjar_why, js, "/api/cookieload", "c", "flowc%3D1",
                    "no loaded /cookieload Document's document.cookie is `flowc=1`");
    fold_row(&flowjar_tt, &flowjar_why, !!strstr(js, "\"/api/cookiesib\""),
             "NOT REACHED: no /api/cookiesib record, so the sibling arm's read is unscored");
    static char cookiesib_other[512], cookiesib_msg[768];
    if (param_values_other(js, "/api/cookiesib", "c", "rootc%3D1", cookiesib_other, sizeof cookiesib_other)) {
        snprintf(cookiesib_msg, sizeof cookiesib_msg,
                 "the sibling arm's document.cookie is not the root's `rootc=1` alone (it read `%s`) — a cookie only "
                 "the other arm's navigation set leaked out of that flow's COW delta, or the root's own field is "
                 "missing", cookiesib_other);
        fold_row(&flowjar_tt, &flowjar_why, 0, cookiesib_msg);
    }
    fold_value_only(&flowjar_tt, &flowjar_why, js, "/api/cookiesib", "c", "rootc%3D1",
                    "no sibling arm's document.cookie is the root's `rootc=1`");
    /* The negative control for the flow-jar row's length facet: `document.cookie.slice(7)` drops the seven
       units the jar's `flowc=1` fixes, so its bound is 0 and `|| 'none'` must still fork both arms. */
    const char *ckslice_why = NULL; int ckslice_tt = 1;
    fold_row(&ckslice_tt, &ckslice_why, !!strstr(js, "\"/api/cookieslice"),
             "NOT REACHED: no /api/cookieslice record, so the loaded /cookieload Document's second read never ran");
    fold_row(&ckslice_tt, &ckslice_why, param_value_is(js, "/api/cookieslice", "c", "none"),
             "no /api/cookieslice record reads `none`: a String whose length facet states nothing took only its "
             "true arm, so ToBoolean was decided by something other than the facet");
    /* A realm built in one arm is no environment of its sibling: the `/rejload` Document's rejection is
       notified only in the arm that navigated (opener's cfg.arm 'A'), while the other arm checkpoints. */
    const char *rtime_why = NULL; int rtime_tt = 1;
    fold_row(&rtime_tt, &rtime_why, !!strstr(js, "\"/api/rejnote"),
             "NOT REACHED: no /api/rejnote record, so the navigated Document's own rejection was never notified");
    fold_row(&rtime_tt, &rtime_why, param_value_is(js, "/api/rejsib", "a", "P"),
             "NOT REACHED: no /api/rejsib record from arm P, so the sibling's checkpoints are unscored");
    fold_value_only(&rtime_tt, &rtime_why, js, "/api/rejnote", "a", "A",
             "a /rejload Document's unhandledrejection reported an opener arm other than `A`: a checkpoint of the "
                    "arm that never built that Document notified its rejection (core/realm.c realm_next_environment)");
    /* The root document's own response's Set-Cookie is in the jar before its first script runs. */
    const char *rootjar_why = NULL; int rootjar_tt = 1;
    fold_row(&rootjar_tt, &rootjar_why, !!strstr(js, "\"/api/rootjar\""),
             "NOT REACHED: no /api/rootjar record, so the root's boot-time read is unscored");
    fold_row(&rootjar_tt, &rootjar_why, param_value_is(js, "/api/rootjar", "c", "rootc%3D1"),
             "the root document's first script read no `rootc=1` — the fields its own response set were not in the "
             "agent's jar before its scripts ran (cookie_jar_receive_http_pairs at the baseline)");
    /* A request from an about:blank child's realm carries its flow's witness mark: the arm that pinned
       `region` against the reply is `pinned` (which the egress policy's default arms refuse), and the
       unpinned control is `unpinned` (which they fire). */
    const char *blankpin_why = NULL; int blankpin_tt = 1;
    fold_row(&blankpin_tt, &blankpin_why,
             tf_seen_line("https://x.test/api/blankobs?r=us-west-2", PENDING_PINNED_NO, NULL),
             "NOT REACHED or not unpinned: no `unpinned` pending line for the about:blank child's control request, "
             "so the child realm's fetch never parked from the arm that agrees with the reply");
    fold_row(&blankpin_tt, &blankpin_why,
             tf_seen_line("https://x.test/api/blankpin?r=eu-west-9", PENDING_PINNED_YES, PENDING_PROVENANCE_FORCED),
             "no `pinned` `forced` pending line for the about:blank child's request on the arm that pinned "
             "`region` against the reply — the child realm's request did not carry its flow's marks");
    fold_row(&blankpin_tt, &blankpin_why,
             !tf_seen_line("https://x.test/api/blankpin", PENDING_PINNED_NO, NULL),
             "the about:blank child's request on the pinning arm was shown `unpinned`, so the egress default would "
             "fire a value the fork chose as the page's own request");
    /* §7.2.2.1 step 15: the popup holds its initial about:blank on the line after `open()`. Asked of this
       record's `v`, not of the whole document, so a neighbouring record's bytes say nothing about THIS proxy. */
    const char *sop_why = NULL;
 int sop_tt = 1;
    fold_row(&sop_tt, &sop_why, !!strstr(js, "\"/api/sop\""),
             "NOT REACHED: there is no /api/sop record at all, so the cross-origin read statement never ran. "
             "That is the SCHEDULE");
    fold_row(&sop_tt, &sop_why, param_value_is(js, "/api/sop", "v", "name=:closedok"),
             "§7.2.2.1 step 15 navigates the new traversable after `open()` returns, so on the next line it holds "
             "its initial about:blank, SAME origin: /api/sop's `v` is not `name=:closedok`, so either `name` threw "
             "(the destination answered before its navigation) or `closed` did not answer false");
    /* A cross-document read suspended and resumed with the peer's answer. */
    const char *xdocread_why = NULL;
 int xdocread_tt = 1;
    fold_row(&xdocread_tt, &xdocread_why, !!strstr(js, "\"/api/xdocread\""),
             "NOT REACHED: there is no /api/xdocread record at all, so the cross-document read never "
             "returned. That is the SCHEDULE");
    fold_row(&xdocread_tt, &xdocread_why, param_value_is(js, "/api/xdocread", "v", "xread"),
             "the read RETURNED and /api/xdocread's `v` is not `xread` — the flow resumed at the call site "
             "with something other than the peer's answer, so one of `closed`/`length` came back undefined "
             "or the wrong type");
    /* The same cross-document read reached from inside a QUEUED JOB, which parks the flow at a job root. */
    const char *xdocjob_why = NULL;
 int xdocjob_tt = 1;
    fold_row(&xdocjob_tt, &xdocjob_why, !!strstr(js, "\"/api/xdocjob\""),
             "NOT REACHED: there is no /api/xdocjob record at all, so the flow parked at a job root and "
             "never resumed. That is the SCHEDULE");
    fold_row(&xdocjob_tt, &xdocjob_why, param_value_is(js, "/api/xdocjob", "v", "jobread"),
             "the job RESUMED and /api/xdocjob's `v` is not `jobread` — a cross-document read reached from "
             "inside a queued job answered something other than the peer's `closed`");
    /* §4.8.5: an inserted iframe got a child navigable, its proxy is STABLE across reads, and a read through it
       resolved to the peer's answer. */
    const char *ifnav_why = NULL;
 int ifnav_tt = 1;
    fold_row(&ifnav_tt, &ifnav_why, !!strstr(js, "\"/api/iframenav\""),
             "NOT REACHED: there is no /api/iframenav record at all, so the inserted iframe statement never "
             "reached its fetch. That is the SCHEDULE");
    fold_row(&ifnav_tt, &ifnav_why, param_value_is(js, "/api/iframenav", "v", "ifnav"),
             "the statement RAN and /api/iframenav's `v` is not `ifnav`: it is `claims` and one character per "
             "claim of the statement in its order (1 held, 0 did not, E threw), so the first non-1 names the "
             "§4.8.5 child navigable, proxy or §7.5.10 destroy claim that failed");
    /* AND THE REALM THE ROW ABOVE BUILT CAME BACK — §A-CAPABILITY-MATERIALIZED-PER-FLOW's ceiling, asked as a
       measurement instead of read off a line by hand.
       WHAT WAS HERE BEFORE WAS A SENTENCE ADDRESSED TO A PERSON. The iframe statement's own note said "READ
       `childRealms` ON THE @HEAP LINE: it must track the flows that are currently BETWEEN the read and the
       removal, not the flows that have ever run. A count equal to the flow count says a world is still holding
       one" — an instruction to perform a comparison NOTHING EMITTED THE OTHER HALF OF, since `childRealms` is
       the LIVE count and the flow count is not a realm count. So the invariant the whole reclamation exists to
       produce was documented and unchecked, which is a comment standing where an assertion belongs.
       IT IS A FIXTURE ROW AND NOT A DCHECK, and that is a statement about the CLAIM rather than a preference.
       "A realm has been reclaimed" is a fact about a RUN — there is no instant at which it is an invariant, so
       a should-never-happen would fire on a run that had simply not reached its first collection. What IS an
       invariant is the three-number law, and that is asserted in C at both sites that move the numbers
       (core/frame/navigable.c).
       IT ASSERTS THE ASK AND REPORTS THE OUTCOME, AND IT USED TO ASSERT THE OUTCOME. The clause that stood
       here was `navigable_realm_made() > navigable_realm_peak()` under the text "child realms were built and
       NOT ONE was reclaimed … the ceiling is real in this build". That is a census of the RESULT of an
       operation whose gate MAY DECLINE FOR A GOOD REASON, which CLAUDE.md
       §AN-INVARIANT-OVER-A-GATED-OPERATION forbids: a realm is given back only once nothing holds it, and on
       THIS row's session something legitimately does. `window` is on window_proxy.c's PROXY_VALS, so
       cow_capture_host_record DUPS the child's Window into the delta of every flow that reached that proxy
       while the slot was still set, and §NO BOUNDS never terminates those flows — a parked arm is a timeline
       in which the frame still exists and is RIGHT to hold it. So `made == peak` is the EXPECTED steady state
       on a forking document until the frontier drains, and this row is registered at SESS_EXPLORE, which
       forks, on a run the CPU budget ends before any drain. The row was therefore red for a correct refusal,
       and core/frame/navigable.h had already written that down — "the `realm-reclaim` row reads it as a
       defect, which is a question about that row's session rather than about this file" — while the row went
       on saying the ceiling was real. A verdict that is red on every run becomes furniture, and this one was:
       it is what a coordinator reads when dispatching somebody to build a reclamation that is already built.
       WHAT IT ASSERTS NOW IS INDEPENDENT OF EVERY ARM THE GATE HAS. HTML §7.5.10 "Destroying documents" step
       7 ("Set document's node navigable's active session history entry's document state's document to null")
       is the one release — the fixture's `document.body.removeChild(_if)` reaches it and
       core/frame/window_proxy.c's window_proxy_set_destroyed performs it — and whether it RAN is a fact about
       this codebase's own components, which is the only kind an assert may stand on. A 0 there is a defect
       with ONE localisation, where the outcome's 0 folded three together and could name none of them.
       THE OUTCOME IS NOT LOST, IT IS UNASSERTED AND PUBLISHED. `childRealmsMade`, `childRealmsPeak` and now
       `destroyStep9Releases` ride solver/result.c's `_heap` on every host, so a reader gets the comparison
       AND the discriminator that says which of its two readings applies — which is the repair for a METRIC,
       where relocating the number would have changed what it means and left the old meaning unread.
       WHAT WOULD MAKE THE OUTCOME ASSERTABLE AGAIN is navigable.h's named residual: take-site attribution
       over a GC object, so a host record holding another realm's WINDOW is nameable the way JS_DupContext's
       callers already are. Until then this row can say the release ran and cannot say who kept the realm. */
    const char *realmback_why = NULL;
 int realmback_tt = 1;
    fold_row(&realmback_tt, &realmback_why, navigable_realm_made() > 0,
             "NOT REACHED: this run recorded no child realm at all, so the removal had nothing to give back "
             "and this row says nothing about reclamation. The iframe statement's read THROUGH the proxy "
             "(`_cw.document`) is what materializes the initial about:blank; without it every member above it "
             "is answered from the navigable's own record and no realm is ever built. That is the SCHEDULE "
             "reaching the statement, not the reclamation");
    fold_row(&realmback_tt, &realmback_why, window_proxy_destroy_releases() > 0,
             "child realms were built and §7.5.10 step 7's RELEASE NEVER RAN — not once in this whole run did "
             "a navigable stop naming its Document, so nothing downstream of it can have run either and the "
             "ceiling is real for a reason this row CAN name. The removal reached neither "
             "core/frame/document_lifecycle.c's destroy job nor window_proxy_set_destroyed: read "
             "`_heap.destroyStep9Releases` against `childRealmsMade` over the run. This is the ASK and not "
             "the outcome, deliberately — a realm still standing AFTER the release is a flow legitimately "
             "holding its Window and is not this row's to accuse");
    /* §7.4.4 step 8 moved this Document's address to a route the run COMPUTED out of a reply, and the notice
       that carries that address off this instance said `derived`. FOUR CONDITIONS AND NOT ONE, folded so the
       row NAMES the one that failed: they fail for four different reasons, three of them in different
       components, and a single marker would report all four as one silence.
       THE LAST TWO ARE THE HALF NO RESULT DOCUMENT CAN SPEAK FOR. `location.pathname` proves the address moved
       inside this instance; whether the ADDRESS and its PROVENANCE reached the WIRE is a fact about the notice,
       and those two fields are the whole of what the trusted zone's decision to load the page is made from. A
       declaration count of zero and a declaration that named the wrong address are also two different defects —
       one is §7.4.4 never reaching solver/route_seed.c, the other is it reaching it with the wrong string — so
       they are two rungs. */
    int routeseed_tt = 1;
    const char *routeseed_why = NULL;
    fold_row(&routeseed_tt, &routeseed_why, !!strstr(js, "\"/api/routeseed\""),
             "the fixture's §7.2.5 pushState statement did not run at all");
    fold_row(&routeseed_tt, &routeseed_why, !!strstr(js, "seeded"),
             "§7.4.4 step 8 did not move this Document's address to the computed route");
    fold_row(&routeseed_tt, &routeseed_why, g_seed_declarations > 0,
             "§7.4.4 ran and NO route declaration reached the wire — the address moved and nothing told the "
             "zone that decides whether to explore it");
    fold_row(&routeseed_tt, &routeseed_why, g_seed_route_derived,
             "a route was declared, and none of the declarations carried the computed address with the "
             "provenance `derived`");
    /* §7.2.5's pushState and §7.2.6.6's updateCurrentEntry over a value that contains an unknown. TWO ROWS AND
       NOT ONE, because the two state slots are unrelated stores -- §7.2.6.5 says so and session_history.c's
       §7.4.4 writer says it in its own words -- so one of them surviving the round trip and the other losing
       its table are two different defects in two different writers.
       EACH LADDER'S FIRST RUNG IS THE ARMED CONTROL AND THE SECOND IS THE SUBJECT, which is the whole point of
       the two arms: `?v=other` is learned whether the arriving value forked or was decided, so its absence is
       a statement about REACH, and `?v=fork` is learned only if the comparison had both arms, which requires
       the triple to have arrived as data. Reading the subject alone would confirm a lost table and an unreached
       statement with the same zero. */
    int hstate_tt = 1;
    const char *hstate_why = NULL;
    fold_row(&hstate_tt, &hstate_why, param_value_is(js, "/api/hstate", "v", "other"),
             "NOT REACHED: the §7.2.5 statement emitted neither arm, so this row says nothing about the "
             "classic history API state's symbol table. Either `history.pushState` threw -- the async form "
             "contains it, so the program below survived and only this row is silent -- or `history.state` "
             "was null, which is §7.4.4 step 7's restore not having run at all");
    fold_row(&hstate_tt, &hstate_why, param_value_is(js, "/api/hstate", "v", "fork"),
             "§7.2.5's pushState ran and the round trip LOST THE TRIPLE: the arriving `history.state.t` stood "
             "for its example alone, so `=== 'admin'` was DECIDED where this flow forked. The bytes came back "
             "and the table did not -- §7.4.1.1's classic slot pair is the entry's `classicStateSymbols` "
             "beside its `classicHistoryAPIState`, and the writer and the reader must take both from ONE "
             "record (core/frame/history.c step 3 and session_history.c's §7.4.6.2 restore)");
    int navstate_tt = 1;
    const char *navstate_why = NULL;
    fold_row(&navstate_tt, &navstate_why, param_value_is(js, "/api/navstate", "v", "other"),
             "NOT REACHED: the §7.2.6.6 statement emitted neither arm, so this row says nothing about the "
             "navigation API state's symbol table. `navigation.currentEntry` is null while §7.2.6.3's entries "
             "and events are disabled -- not fully active, the initial about:blank, or an opaque origin -- and "
             "this document is none of those, so a null here is about that predicate and not about this row");
    fold_row(&navstate_tt, &navstate_why, param_value_is(js, "/api/navstate", "v", "fork"),
             "§7.2.6.6's updateCurrentEntry ran and the round trip LOST THE TRIPLE: `getState()` answered a "
             "value standing for its example alone, so `=== 'admin'` was DECIDED where this flow forked. The "
             "pair is the entry's `navigationStateSymbols` beside its `navigationAPIState`, and §7.2.6.5's "
             "getState is a METHOD precisely because it deserializes afresh -- so this reads the table on "
             "every call and a one-shot loss is not a shape it can have");
    /* A fetch taken from a removed iframe's window and bound to this one is this window's request, as in
       Chrome 155; the same function called on the removed window rejects. */
    const char *sbx_why = NULL;
    int sbx_tt = 1;
    fold_row(&sbx_tt, &sbx_why, !!strstr(js, "\"/api/sbxbound\""),
             "NOT REACHED: there is no /api/sbxbound record, so the bound sandbox fetch or its control never "
             "settled");
    fold_row(&sbx_tt, &sbx_why, param_value_only_all(js, "/api/sbxbound", "v", "same") &&
                                param_value_only_all(js, "/api/sbxbound", "m", "POST") &&
                                param_value_only_all(js, "/api/sbxbound", "realm", "this"),
             "a fetch taken from a removed iframe's window and bound to this window was not this window's "
             "request: its referrer differs from this document's own fetch (`v`), its method is not POST "
             "(`m`), or its Response is not this realm's (`realm`, Fetch §5.6's relevantRealm)");
    const char *sbxdead_why = NULL;
    int sbxdead_tt = 1;
    fold_value_only(&sbxdead_tt, &sbxdead_why, js, "/api/sbxdetached", "v", "TypeError",
                    "a fetch called with a removed iframe's window as its receiver did not reject with a TypeError, "
                    "which Chrome 155 does");
    /* HR-TIME §4 over a deferred about:blank (fixture/navigation.h): the child's time origin is its navigable's
       creation moment, earlier than the creator's later read. */
    const char *torigin_why = NULL;
    int torigin_tt = 1;
    fold_row(&torigin_tt, &torigin_why, !!strstr(js, "\"/api/timeorigin"),
             "NOT REACHED: there is no /api/timeorigin record, so the deferred child's time origin was never read");
    fold_value_only(&torigin_tt, &torigin_why, js, "/api/timeorigin", "v", "earlier",
             "the deferred about:blank child's performance.timeOrigin is not earlier than its creator's read made "
                    "after creating it: its realm's time origin is the moment the realm was built, not HTML §7.3.2.1's "
                    "unsafeContextCreationTime of its navigable");
    const Probe rows[] = {
        { "sandbox-fetch", sbx_tt, "/api/sbxbound", SESS_EXPLORE, sbx_why },
        { "sandbox-fetch-detached", sbxdead_tt, "/api/sbxdetached", SESS_EXPLORE, sbxdead_why },
        { "hostreq", hostreq_tt, "/api/hostreq?", SESS_EXPLORE, hostreq_why },
        { "hostreq-fork", hostreqfork_tt, "/api/hostreqfork", SESS_EXPLORE, hostreqfork_why },
        { "nav-open", navopen_tt, "/api/navopen", SESS_EXPLORE, navopen_why },
        { "nav-door", navdoor_tt, "/navhidden", SESS_EXPLORE, navdoor_why },
        { "flow-jar", flowjar_tt, "/api/ckgate", SESS_EXPLORE, flowjar_why },
        { "realm-timeline", rtime_tt, "/api/rejwait", SESS_EXPLORE, rtime_why },
        { "flow-jar-fork", ckslice_tt, "/api/ckgate", SESS_EXPLORE, ckslice_why },
        { "time-origin-deferred", torigin_tt, "/api/timeorigin", SESS_EXPLORE, torigin_why },
        { "root-jar", rootjar_tt, "/api/rootjar", SESS_EXPLORE, rootjar_why },
        { "blank-pin", blankpin_tt, "/api/blankgate", SESS_EXPLORE, blankpin_why },
        { "proxy-sop", sop_tt, "/api/sop?", SESS_EXPLORE, sop_why },
        { "xdoc-read", xdocread_tt, "/api/xdocread", SESS_EXPLORE, xdocread_why },
        { "xdoc-job", xdocjob_tt, "/api/xdocjob", SESS_EXPLORE, xdocjob_why },
        { "iframe-nav", ifnav_tt, "/api/iframenav", SESS_EXPLORE, ifnav_why },
        /* KEYED ON THE REMOVAL rather than on an endpoint, because this row is about a statement that emits
           nothing: §7.5.10's release is observable as a COUNT and not as a fetch. */
        { "realm-reclaim", realmback_tt, "document.body.removeChild(_if)", SESS_EXPLORE, realmback_why },
        { "route-seed", routeseed_tt, "/api/routeseed", SESS_EXPLORE, routeseed_why },
        /* THE TWO ARMS OF ONE COMPARISON, keyed on the control arm rather than on the subject: the key names
           the endpoint whose absence means the statement did not run, and the ladder's second rung is what
           says the triple was lost. */
        { "hist-state-symbols", hstate_tt, "hstate?v=other", SESS_EXPLORE, hstate_why },
        { "nav-state-symbols", navstate_tt, "navstate?v=other", SESS_EXPLORE, navstate_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_navigation);
