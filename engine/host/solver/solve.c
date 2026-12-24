/* @S solver (see solve.h). For each sink an attacker source reaches, derive a breakout from the sink's real lexical
   context, inject it at the source, re-run the page's own code as a candidate flow, and prove it by firing. */
#include "solver/solve.h"
#include "solver/attack.h"
#include "solver/state_chain.h"
#include "solver/attacker_window.h"
#include "solver/route_seed.h"   /* a finding whose attack claims what the server answers asks for that page */
#include "solver/solve_html.h"
#include "solver/solve_js.h"
#include "solver/solve_url.h"
#include "solver/solve_joint.h"
#include "solver/request_observe.h"
#include "solver/solve_filter.h"
#include "core/json_buf.h"
#include "core/frame/csp_directive_list.h"   /* the policy that refused a breakout, as text */
#include "core/dom/document.h"
#include "core/dom/creation_name.h"
#include "core/dom/node.h"             /* node_next_in, the pre-order successor bounded to a subtree */
#include "core/events/event_target.h"  /* the handler script name and which attributes are event handlers */
#include "solver/concolic.h"
#include "solver/decide.h"
#include "solver/endpoint.h"
#include "solver/engine.h"
#include "solver/flow.h"
#include "solver/metrics.h"   /* detect_sink raises the arrival census */
#include "solver/novelty.h"   /* what opening a search and proving it are worth against the product */
#include "solver/compose.h"   /* a sender row's subject, spelled with its presence */
#include "solver/act_replay.h" /* where a route performed the person's acts */
#include "solver/act_list.h"   /* the acts a fire was verified under */
#include "solver/source_cut.h" /* the snapshot a candidate forks from instead of the baseline */
#include "solver/witness_verify.h"   /* the URL head a witness verification is delivered behind */
#include "solver/delivery_compose.h"  /* the head and gates a candidate composes as its first work */
#include "solver/env_record.h"   /* the environment a fired recipe states and a re-fire adopts */
#include "solver/recipe.h"           /* the fired recipe a finding carries and a re-fire seeds */
#include "solver/world.h"            /* a recipe names a drive's document by its path below the seed */
#include "core/frame/window_proxy.h"     /* whether a message's target is the person's page */
#include "core/frame/window_message.h"   /* the delivery sources a recipe's `D` entries name */
#include "solver/reply_record.h"     /* the replies a fired path consumed, which its recipe states */
#include "core/fetch/reply_source.h"  /* the attacker-server rows a recipe's serve acts name */
#include "core/fetch/fetch.h"         /* the attacker's answer a script's unknown address compiles */
#include "core/crypto/secure_hash.h"
#include "core/fetch/headers.h"
#include "core/url/url.h"
#include "core/timing/thread_work.h"   /* the sink entries' analysis span */

/* Where a composed message's payload goes until a candidate takes it (Cand.dl_tmpl): a String the injection
   member's facets admit, alphanumeric so its JSON spelling is itself between quotes. */
#define MSG_PAYLOAD_SLOT "apiclientmessagepayloadslot"
#include "check.h"
#include <lexbor/html/html.h>
#include <lexbor/dom/dom.h>
#include <stdlib.h>
#include <string.h>
#include <stdio.h>
#include <unistd.h>   /* getentropy, the analysis marker's source */
#include "core/dom/node_interface.h"   /* dom_document_create, where a Document is made */
#include "core/html/html_base_element.h"   /* which element decides a relative address's host */
#include "core/html/html_parse.h"      /* html_parse_document, which owns the tokens it produces */
#include "solver/hash_index.h"
#include "solver/input_map.h"
#include "solver/paged.h"
#include "solver/reclaim.h"

enum { SINK_EVAL = 0, SINK_HTML = 1, SINK_URL = 2, SINK_REQUEST = 3 };   /* sink classes, each with its own breakouts and fire oracle */

/* Candidate flows seeded this session, fresh or resumed. Each re-runs the page, so this count times the page's
   cost is most of what @S spends; it is reported beside the switch count so a run that slowed can be read as
   more searches or as bigger ones. */
static int g_cands_seeded;
/* Whether the frontier has nothing to run but what the searches still hold (solve_seeds_release). */
static int g_seeds_released;
/* The searches that hold a payload past their cursors, by index in g_pending, ascending; the retired work before which
   none of them can seed unless something seeds_moved is told of happens; and, over the instance, the searches the
   seeding visited and those of them that could seed (`seedVisits`, `seedReady`). */
static int *g_seed_q;
static int g_seed_n, g_seed_cap;
static int64_t g_seed_due;
static long g_seed_visits, g_seed_ready;
static void seeds_moved(void) { g_seed_due = 0; }
long solve_seed_visits(void) { return g_seed_visits; }
long solve_seed_ready(void) { return g_seed_ready; }
int solve_candidate_count(void) { return g_cands_seeded; }

/* The engine work retired when this session's first finding was recorded, -1 before one: how much a search spends
   to its first proof, comparable across builds of one fixture (`_firstFireWork`). */
static int64_t g_first_fire_work = -1;
int64_t solve_first_fire_work(void) { return g_first_fire_work; }

/* The running flow's candidate mode, read through the running flow so a preemption cannot cross it. A NULL flow
   (baseline setup) is not verifying. */
static int  is_verifying(void)   { Flow *f = flow_running(); return f && f->cand_verifying; }
/* How deep the solver is in URL parses of its own (derive_breakouts, url_escape_rung), which read a witness and
   are no observation of the page's (solve_url_parsed). */
static int g_solver_parses;

/* One candidate of a sink's search: its bytes, what kind of thing they are, and how much of them has reached a
   sink. The kind belongs to the entry, written by the pusher, and never to its position in the list: the seeder
   must not withdraw a probe, the arrival assert must know whether an escape was received, and the report splits
   probes from attacks. One array of one record keeps the members from coming apart at a push, free or clone. */
#define CAND_PROBE  1   /* an instrument — inert by construction, never an attack, never withdrawn */
#define CAND_ESCAPE 2   /* an attack, derived from a witness */
typedef struct {
    char *bytes;   /* owned */
    int   kind;    /* CAND_PROBE | CAND_ESCAPE — see above */
    /* The longest run of these bytes seen at any sink. The search-level `surv_run` saturates as soon as any
       candidate lands intact, so only this column says whether that run was the probe's or a breakout's.
       Report-only: no WFQ ordering reads it. */
    int   surv;
} CandPayload;

/* One sender identity a path reaching this sink pinned: the principal's `src` and the pin (concolic.h's
   ConcolicPrincipalPin), both owned by the search. A list of these is one path's, which needs them all: a verdict's
   evidence (Cand.pp), or one way to a sink a search waits on, whose ways (Cand.snd) are alternatives. */
typedef struct { char *principal; ConcolicPrincipalPin pin; } SenderPin;
typedef struct { SenderPin *row; int n; } SenderPins;
typedef struct { SenderPins *set; int n; } SenderDemand;
/* One policy's refusal of a search's breakout: the directive (static), the policy's text and the payload, owned. */
typedef struct { const char *directive; char *policy, *poc; } PolicyBlock;

/* What a search's route stands on, the cheaper proof first: no drive, so a candidate may start at the snapshot before
   its source read (source_cut.h); drives an act calls, each candidate of which runs the page again; or a drive no act of
   a page user calls, on which every fire counts in `fired_no_act` and none is a PoC (act_list_drivable). Last, a path a
   candidate left before it reached any write there: what it delivered does not take that path. */
typedef enum { ROUTE_UNDRIVEN, ROUTE_DRIVEN, ROUTE_NO_ACT, ROUTE_LEFT } RouteKind;
/* What a route is worth to its search, compared in this order: whether a candidate left it, how many things it rests on that
   no attacker does, its kind, and how many arms it took over attackers' sources that no pin decides (attack_rests). A fire is
   a finding only on a route that rests on nothing, so those come before every other, and each that decided otherwise over the
   attackers' sources (`arms`, no part of the order) is a route of its own: a page may clean a value on one and not on the
   other. */
typedef struct { RouteKind kind; int rests, inputs; uint64_t arms; } RouteWorth;
static int route_worth_cmp(RouteWorth a, RouteWorth b) {
    const int left = (a.kind == ROUTE_LEFT) - (b.kind == ROUTE_LEFT);

    if (left) return left;
    if (a.rests != b.rests) return a.rests < b.rests ? -1 : 1;
    if (a.kind != b.kind) return a.kind < b.kind ? -1 : 1;
    return (a.inputs > b.inputs) - (a.inputs < b.inputs);
}

/* The verdict on what a search's frozen path demanded of an attacker's principal: whether it pinned one (the
   evidence is `pp`). A test that pins nothing is not stated here: the candidates deliver origins composed from
   the path's constants (message_compose_origins), the fire decides, and the PoC's acts carry the origin.
   PG_UNEXAMINED is 0, so the Cand compound literal in sink_search leaves a never-frozen path unexamined without
   naming the member. PG_NONE is never spelled by an absence: a trusted-zone reader meeting an artifact built
   before this field existed must read "unstated" and refuse, rather than deliver with an opaque identity to a
   victim that gates on origin and then read the miss as an engine-fidelity divergence. */
typedef enum {
    PG_UNEXAMINED = 0,   /* no path was ever frozen for this search, so nothing has been asked */
    PG_NONE,             /* examined: the frozen path pinned no declared principal */
    PG_UNFORGEABLE       /* examined: it pinned one, so the sender is a document at that origin — `pp` says which */
} PrincipalDemand;

/* The search of one write: keyed by the injection identity, the sink class and the write, which is the call path the
   page stood on (`at`) and the ordinal `route` among the searches at that call path, since one call path can hand a
   sink several strings, each with its own context (a loop's iterations, an arm's two spellings). Every search of one
   identity and class is one record of the report (solve_json_array) and is closed by one fire. Report counters (`reached`, `escaped`,
   `substituted`, `sink_strings`, `ends`, the runway fields and the `surv_run` ratchet) move no WFQ ordering. A
   rung is no ledger entry: it names no identity the product can hold, so "value is novelty against the product"
   pays it nothing, and only the fire is paid (record_sink). The comparator that orders candidates by distance
   lives on the Flow (flow.h's `cand_replay`, `cand_surv`, `cand_rung`). Every member whose blank is not 0 is
   named at sink_search. */
typedef struct {
    /* `src` is the injection identity a candidate is substituted at. `root` is the delivery provenance, read off
       the value at detection (concolic_root_c) and never re-derived from `src`: the registry matches declared
       sources exactly, and a derived identity such as `{location.hash}.slice()` matches none.
       `tried` counts candidate runs seeded or resumed, the context probe included (it re-runs the page like any
       breakout). It is raised at seeding, so it says nothing about how far a run got.
       `reached` counts arrivals of this search's breakouts at its own sink, never of its probes: a probe cannot
       fire, and a derived breakout exists only because the probe returned one, so `tried >= 2` already states
       the probe's arrival. `reached:0` beside `tried:N` says no breakout has re-executed as far as the sink.
       `turns` counts switch-ins of this search's candidate flows (solve_flow_begin), which tells a search never
       scheduled from one whose flows ran short of the sink. */
    const char *id;   /* concolic_source_identity(src), read again for each report (row_holds) */
    char *src; char *root; int sink; int tried; int reached; int turns;
    SolveWriteSite at;
    int route;
    /* The path's sink writes before the write the route was frozen at (flow.h's `sink_writes`): a candidate reads
       every write at `at` up to that one and is measured there. */
    uint32_t end;
    /* The member that froze the route (Flow.serial) and the work of its path there, which one candidate's replay
       repeats; and the engine work retired when the route's first candidate was seeded (search_seeds_from). */
    uint64_t route_by;
    int64_t route_work, seeded_at;
    int prev;   /* the search of the route before this one, as an index of g_pending plus one; 0 for none */
    /* How many times this search's bytes entered the page's program, counted where the substitution is
       performed (solve_observe_substitution, from concolic.c). It is the bottom rung of the report, so
       `substituted:0` beside `turns:N` says no run reached its own source read: a question about the path in
       front of the source or about the schedule, which `ends` tells apart. It counts substitutions, not
       candidates, since a page reading its source in a loop delivers many times per run; the zero is what is
       load-bearing. A report counter: no rung and no credit moves at the write. */
    int substituted;
    /* How many candidate flows of this search have finished (solve_flow_end): a lifetime count for this
       session, which separates a candidate the path turned away from one still on its way. It counts flow
       finishes, not candidates. A candidate session is a tree of flows (engine.c's fork copies the candidate
       identity to every arm), so the arms of one seed each raise it while `tried` rose once, and `ends` may
       exceed `tried`; the only assertable relation is `tried > 0` at the raise. Per session like `tried`:
       nothing persists it and the resume door does not raise it. */
    int ends;
    /* The rest of this search's flow population, of which `ends` is one exit. `forked` counts the arms a fork
       minted off one of its flows (solve_flow_forked); `contradicted` the flows retired because their delivery
       took an arm their recorded path did not (decide.c's dec_replay), `measured` those retired once they emitted
       their measurement (candidate_measured), and `retired` those retired for any other reason
       (solve_flow_retired). A flow is born by a seed or a resume (`tried`) or a fork and leaves by exactly one of
       the four exits, so `tried + forked - ends - contradicted - measured - retired` is the live population,
       which solve_json_array emits as `candLive` and asserts against a walk of the frontier. */
    long forked;
    int contradicted, measured, retired;
    /* How many of the `tried` births a switch-in has served (solve_flow_begin, off Flow.cand_unserved). A birth
       leaves only through `ends`, `contradicted` or `retired`, each of which follows a switch-in, so every
       unserved birth is a member still standing: `tried - served` is the drain record's unserved count, and a
       drained frontier holds none. */
    int served;
    /* The furthest any candidate of this search has replayed its own recorded decision path, in thousandths of
       Flow.cand_replay (flow_observe_replay writes it per consumed arm; flow_observe_rung pins it to 1.0 at the
       delivery). Integer thousandths so json_buf never prints a locale-dependent float; the unit is in the key,
       `runwayPerMille`. A best-so-far like `surv_run`, because the record outlives its flows; a report counter.
       It is a fraction of decision arms, not of statements: a short path saturates it at 1000 while the source
       read is still far off. Its 0 has three readings, split by the members below: no recorded path at all
       (`reinject_len` 0), arms offered and none consumed, and arms consumed but rounded away (`replay_arms`).
       It is kept beside that pair because it carries flow_observe_rung's delivery pin, a policy, while the
       pair is only ever an observation; below the delivery the two agree. */
    int replay_pm;
    /* How many arms the frozen re-injection path holds, emitted as `runwayArms`. The path is frozen once per
       route (cand_learn_path) and every candidate starts on it at cursor 0, so its length is a property of the
       search's route. `runwayArms:0` means the detecting flow decided no branch, and a zero runway is then a
       tautology about the detection; `runwayArms:N` beside `runwayPerMille:0` means N arms were offered and none was
       consumed. It is not the runway fraction's denominator, which is `replay_of`. It is stored at the freeze
       because record_sink releases `reinject` at the fire, so a length read at emission would be 0 for every
       search that succeeded. A size, never a distance; a reader takes it with `replay_arms` and
       `replay_of`. */
    int reinject_len;
    /* Fires of this search's breakout verified inside a drive of a function no act a page user can perform
       calls (a chain member with no listener act): each proved the bytes execute and none is a PoC, because a
       browser never makes that call. Emitted on the parked entry as `firedUnderNoAct`. */
    int fired_no_act;
    /* Fires verified under an act whose content the PoC composition does not solve: a `message` act's data and
       origin are the event argument's. Each proved the bytes execute; none states how a sender reproduces it.
       Emitted as `firedUnderUnsolvedAct`. */
    int fired_unsolved_act;
    /* The acts the first such fire was verified under (act_list_json's array), so the parked entry states the route
       and handler a reproduction would need, with each message's candidate data where its domain composes one;
       malloc'd, NULL until one fires. `composition_refused` names what the first refused composition could not
       compose (message_compose), NULL when every message composed. */
    char *refused_acts;
    char *composition_refused;
    /* The verifications owed: a fire under message acts the run left unknown, with every message composed,
       re-run on this search's path with those compositions delivered (flow.h's deliveries), and a fire whose
       run pinned an attacker source it did not deliver, re-run with that source among the gates. Each holds
       the payload, the deliveries' text (flow_deliveries_text, NULL for none), how many gates the search
       held when it was queued, and the compositions of the other bases the fire's path filed facets on, each
       slot labelled with its source (NULL for none), owned; the fired run's head where it was its payload's alone
       (concolic_head_is_payloads, else NULL), owned; and the tag of its composer last seeded (0 none).
       `vf_seeded` is the seeding cursor. */
    struct { char *payload; char *dl; char *head; int ngate; DeliveryCompose *compose; uint32_t tag; } *vf;
    int nvf, vf_seeded;
    /* The messages a candidate of this search runs under: the data of every message act on the frozen path,
       composed from its domain at the capture (act_list_message_deliveries), with MSG_PAYLOAD_SLOT where the
       payload goes; NULL where the path holds no message act or a composition refused. Owned. */
    char *dl_tmpl;
    /* The value a URL-carried root's base source begins with for a candidate (concolic_compose_head), composed
       from the detecting flow's facets; NULL where none composes. Owned. */
    char *url_head;
    /* The value of that base with a payload in its middle (concolic_compose_around), whose head each candidate
       composes for its own payload where the route has none; NULL where nothing asks for one. Owned. */
    ConcolicCompose *around;
    /* The route's compositions still to compose (solver/delivery_compose.h), captured at the capture from the
       detecting flow's facets: the URL head in its one unlabelled slot, and each other base's head (the gates
       concolic_path_heads states) in a slot labelled with its source. NULL once composed, or where nothing is to
       compose. The first candidate seeded on the route composes a copy as its own first work, its tag
       `compose_tag` (0 while none is out), and nothing else of the search is seeded until it has, since every
       candidate delivers what they compose. Owned. */
    DeliveryCompose *compose;
    uint32_t compose_tag;
    /* Filler units every candidate of this search delivers before its payload (search_learn_lead): how many of
       the delivered bytes the page's derivation removed before this search's write, as a candidate's own run
       measured. `lead_tried` says the one measurement was taken, so a lead is learned once. */
    int lead, lead_tried;
    /* The gates: each attacker source other than the root's own that the frozen path pinned, with the String
       it was pinned to (concolic_path_gates), and each other base it filed facets on, with the value composed
       from them (`compose`), which every candidate of this search delivers (concolic_set_gates). Taken at the
       capture and its composition, and grown by a fire whose run pinned one more; owned. */
    char **gate_src, **gate_val;
    int ngate;
    /* The tests the route's path made of values computed from other components (concolic_path_asks), which its probes' runs
       read as input_map.h's probe until one that arrives settles them as gates (asks_settle), and the bases of those gates
       that stand (asks_withdraw). Owned. `path_probed`: the route is a probe's own path, a resumed session's before any
       detection, which only a world that delivers those components takes. */
    InputProbe *asks;
    uint8_t asks_settled, asks_gated, path_probed;
    /* The co-sources: the base rows of the other attacker sources the searched value is a function of
       (concolic_root_cobases), which every candidate of this search reads as the bytes they hold in its world
       (concolic_set_cosources). The union over this search's detections; owned. */
    char **co_src;
    int nco;
    /* Fires whose run pinned an attacker source it did not deliver: each took an arm a delivery must decide,
       so none is a PoC. Emitted as `firedUnderUndeliveredSource`. */
    int fired_ungated;
    /* Fires that are no finding, since each rests on something no attacker does (attack_missing): how many, and the
       shortest list of what one rested on with the payload of that fire, owned. Emitted as `firedForced`, `missing`
       and `forcedPoc`. */
    int fired_forced;
    AttackMissing *missing;
    int nmissing;
    char *forced_poc;
    /* Whether such a fire rested on this search's own source alone, state or typed text, so no other fire of it
       rests on less and it seeds nothing further. */
    int settled;
    /* The runway position as its two halves, emitted as `runwayWalked`/`runwayOf`, so a best of 3/8000 is not
       rounded to 0 as it is in `replay_pm`. Ratcheted on itself by cross-multiplication (observe_runway), in
       integers. `replay_of` is dec_total() at that sample, not `reinject_len`: for an arm forked off a
       candidate it includes the slots that fork appended. `replay_of == 0` means no reading was taken, which
       flow.h asserts as a biconditional with the fraction. */
    long replay_arms, replay_of;
    /* How many strings a code-execution sink was handed while this search's substitution was live: the
       observation count `surv_run` is the best of. It separates `surv_run:0` with no sink run from S sinks run
       with none of the payload in them, which take opposite work. Counted at this search's own writes, like
       the survival fraction (filter_survived). It counts strings, not arrivals; `reached` counts a breakout
       arriving there. */
    int sink_strings;
    /* The best survival fraction any candidate of this search has reached, held as its two halves so the report
       can say "11 of 14 bytes". A ratchet over the search's life; 0/0 is no observation yet. */
    int surv_run, surv_len;
    /* Where that run is: `surv_at` is its offset into the candidate (so the rest is the segment that died) and
       `surv_out` its offset in the string the sink was handed. A run at offset 0 is a payload whose tail the page
       cut, a later offset one whose head it ate, and those take opposite mutations. Written only in the
       ratchet's improvement branch, so all four describe one observation. -1 is no observation, as in
       FilterObs, which is why the report omits them rather than emitting 0. */
    int surv_at, surv_out;
    /* Report counter: arrivals at an executable position (escape_reached), contradicted spellings included. It
       separates bytes that arrived from bytes that got out. */
    int escaped;
    /* This search's candidates in push order, and `seeded`, the cursor past which they are not yet flows. A
       derived sink learns its breakouts after detection (a probe run reads them off the sink's own parse), so
       the list grows after seeding; each drain seeds everything past the cursor, so a late breakout is picked
       up and none is seeded twice. Held as text, not as a class-table index, because a parked candidate
       carries its payload as bytes (cold.c) to a build whose tables may differ. */
    CandPayload *pl; int npl, plcap, seeded;
    /* The origin variant of `pl[seeded]` (dl_variant) the next seed takes: a composer seeded at one stops the
       drain before the rest. */
    int seeded_var;
    /* How many of this search's runs came back out of the cold tier (solve_resume_candidate): the term of
       solve.h's arithmetic for `tried` that has no row in `pl`, because a resumed payload rides the flow.
       Without it `tried:6` beside an empty `payloads` cannot be told from a producer that dropped a field, and
       `reached` cannot be read beside a list holding only probes. */
    int resumed;
    uint8_t resumed_bytes_probe;   /* 1 where one of those runs is the delivery probe */
    /* How many parked candidates came back and were refused (solve_resume_candidate), because this build's
       carrier declaration (cand_learn_root) contradicts their payload. A withdrawn record never runs, so neither
       `tried` nor `resumed` moves; without this, "never parked", "parked and ran" and "parked and refused"
       collapse into `tried:0,resumed:0`. A withdrawal creates the slot and raises nothing else, so add_pending
       reads this to account for an entry standing at `tried:0`. */
    int resumed_withdrawn;
    /* Whether only a recipe member opened this search (refire_seed): no detection of this instance reached it,
       so it states nothing a parked search states, and its member's fire is a re-fire record. */
    int by_recipe;
    /* Has detection opened this search (add_pending). This is not the same as having created the slot: a cold
       resume runs at engine init, so in a resuming session it creates the slot first, and only detection,
       standing at the sink with the value that arrived, can take the probe and the re-injection path. */
    int opened;
    /* `deliv` is the delivery table: which bytes of a candidate reach this sink (solve_filter.h). The source's
       percent-encode declaration sets its bytes awaiting (cand_learn_root), and the delivery probe's run decides
       each (observe_delivery), because a page that runs decodeURIComponent over its own fragment receives the
       `<` the browser encoded. A measured byte only narrows.
       `deliv_seen` is raised only by a run that found a probe token, so the report emits a measured set only
       when one was taken. `deliv_runs` counts delivery-probe arrivals at a sink whether or not a token
       survived: a probe the page destroyed is evidence, not a probe that never ran.
       `wit` holds the distinct strings the context probe's runs handed this sink, deduped by text. A narrowed
       table re-derives from them (derive_from_witness), which mutates a near miss using the observation
       already taken rather than a second probe. It is a list because a page may write one source into a sink
       many times, each write with its own contexts. */
    SolveDelivered deliv; int deliv_seen; int deliv_runs; char **wit; int nwit, witcap;
    /* The search's re-injection point: the decision state of the flow standing at this sink, frozen once per
       route (cand_learn_path) so every candidate replays that path instead of re-forking the document's whole
       gate tree; a pathless candidate behind K gates re-forks 2^K flows. A flow is replay(baseline, decision
       vector), so a candidate standing on a vector it did not run is what cold_resume already builds. It is
       sound under a different payload because the substituted source is concrete in a candidate run: branches
       on it run the real predicate, and the vector replays only the arms the payload does not decide.
       The blob holds a reference on the frozen segment. record_sink releases it at the fire, which is what
       closes the search (search_seeds), and solve_free releases what remains. */
    void *reinject;
    /* The account (family root) of the flow that froze `reinject` (flow_route_hold), taken and released with it:
       a candidate rebuilt from the baseline on that path is that flow's arm at the source's read, so it joins this
       account (flow_add_on_route), as an arm forked off `cut` joins the snapshot's. */
    FlowAcct *route_acct;
    /* The priced decisions the flow that froze `reinject` rested on at the freeze (flow_priced_freeze), taken and
       released with it: a fork of that flow carries them, so a candidate on its path is born holding them
       (flow_priced_take_route, DCHECK_BORN_AS_FORK). */
    FlowPricedRoute *route_priced;
    /* The minimal input class of each attacker source on the route an exploring flow froze, read at the sink
       (route_inputs_take), sorted by source, `route_nin` of them, owned; `route_in_asked` once one was read. A
       candidate's reads of a delivered source answer bytes and constrain nothing, so a route a candidate froze
       keeps the classes of the route it replayed. */
    struct RouteInput *route_in;
    int route_nin, route_in_asked;
    /* The snapshot standing before the first read of the delivery's base source on the frozen path
       (solver/source_cut.h), one reference taken and released with `reinject`; NULL where the detecting flow's
       history holds none. `cut_seeded` counts candidates forked off it (`seededAtCut`); `cut_why` names why the
       last candidate seeded while a route stood started from the baseline instead (`cutRefused`), NULL if none did. */
    SourceCut *cut;
    /* The routed records the detecting flow's history delivered, with the cursor of each (source_cut_log_freeze),
       taken and released with `reinject`: an arm of `cut` waits for each until its replay reaches that cursor. */
    struct SourceCutLog *deliv_log;
    /* The cross-agent operations the detecting flow's path took, the reply clocks it took them at and the askers'
       points (flow.h's `op_log`, `op_at`, `op_sent`), taken and released with `reinject`, which each candidate
       replaying the path owes (engine_perform_route_owed). */
    char **op_log;
    int64_t *op_at, *op_sent;
    int op_n;
    /* …and the documents its path was handed (JOURNAL_JOIN), shared and released with them (engine_join_route_owed). */
    Journal journal;
    /* …and where it performed the person's acts (act_replay_path_share). */
    PersonPath person;
    int cut_seeded;
    int seed_listed;   /* it is in g_seed_q */
    const char *cut_why;
    /* The §4.4 context of a navigation's witness that holds no breakout (solve_url_nav_breakouts' token, static),
       from the last witness derived; NULL while every witness read held one or none was read (`why`). */
    const char *nav_why;
    /* `source-encodes` when the last derivation built no escape under the measured delivery table while the
       same witnesses hold escapes under a table where every byte arrives: the source's transform, measured on
       the path, is what refuses them. Static; NULL otherwise, and while a declared byte awaits its run. */
    const char *enc_why;
    /* No origin the attacker can own meets what this route matched a message's origin against (cand_composed), so the
       route seeds nothing more. Released with it. */
    unsigned char origin_none;
    /* A candidate's click could reach no point of its target (solve_click_unreachable). */
    unsigned char click_none;
    /* The drives the flow standing at this sink had called (its chain's called members: each body's locator and
       the document ordinal it was called in), frozen with `reinject` because the decisions replayed are those of
       a run that called these bodies in this order. Each candidate is seated on them (engine_orphan_wait_seat).
       Released with `reinject`; `chain_n` 0 for a detection outside any drive. */
    uint64_t *chain; uint32_t *chain_doc; unsigned char *chain_again; int chain_n;
    /* Whether the flow standing at this sink was a drive (Flow.orphan), taken with `reinject`: its path stands on
       the drive, called or not yet calling another, whatever `chain_n` says. */
    int route_on_drive;
    /* What a later detection may supersede the route for. */
    RouteWorth worth;
    int fired_undelivered;   /* a forced fire rested on nothing but arms over attackers' sources no candidate delivered */
    int taken;   /* how many paths it has replayed, the standing one included */
    /* Whether that frozen path pinned an attacker's principal, captured beside the path
       (cand_learn_principal_gates) because every candidate replays that one path; see PrincipalDemand. */
    PrincipalDemand pg_demand;
    /* The pins under a PG_UNFORGEABLE verdict, taken at the same capture. Empty under every other verdict. */
    SenderPins pp;
    /* The senders this search waits on: the pins of every detection whose path pinned a principal, which
       detect_sink records here instead of opening the search on that path. Each set is one path's, needed together,
       and no set contains another (sender_demand_learn). Distinct from `pp`, which is about the one path every
       candidate replays. */
    SenderDemand snd;
    /* The address link of a search whose base is the attacker's answer to a request (an `attacker-server`
       source): the request class's fire for that request (search_link) gave every candidate a gate holding
       the fire's address bytes, and the request it observed leaving, `serve_method` and `serve_url`, is the one
       the attacker's server answers with this search's source (solve_attacker_serve). Owned; NULL until linked,
       and an unlinked search of that base seeds nothing, since its request would reach no attacker. Reset with
       the gates it composes. */
    char *serve_method, *serve_url;
    /* The refusals of this search's breakouts by a policy (solve_policy_refused), one per directive and policy
       text, each with the first payload it refused; owned. */
    PolicyBlock *block; int nblock;
} Cand;
static Cand *g_pending = NULL; static int g_pending_n = 0, g_pending_cap = 0;
static void seeds_file(Cand *e);

/* The sink class table (SINKS), defined below its candidate sets. Every fact a report states about a sink is a
   column of its row, so these are how the rest of the file reaches one. */
typedef struct SinkClass SinkClass;
static const SinkClass *sink_class(int sink);
static const char      *sink_name(int sink);
static int              sink_class_of_name(const char *name);
/* Declared here for the fire marker, which solve_init installs above the store's definition. */
static void record_sink(JSContext *ctx, int cls, const char *source, const char *poc, char *acts, int under_act);
static int  refire_fired(JSContext *ctx, const Flow *f, char *acts);
static int  chain_take(const Flow *f, uint64_t **chain, uint32_t **doc, unsigned char **again);
static Cand *flow_search(const Flow *f);
static void candidate_measured(void);

/* A fire-verified PoC. The sink is held as its class, whose row says what makes the breakout run. */
/* `acts` is the envelope's `acts` array (record_sink), NULL for a fire verified under no engine drive or
   modelled act, and `under_act` says the fire was verified under one, so composition can assert the two agree. */
/* `pre` is the precondition the fired run proved its bytes rest on (record_sink), owned; NULL where none. */
/* `search` is the search that fired, as an index of g_pending. */
/* `gates` is the JSON array of the attacker sources beside the root the fired run delivered (emit_gates), NULL for
   none. `attack` is the attacker's ordered steps the fired world delivered (attack_json), owned. */
/* `recipe` is the fired world's recipe in solver/recipe.h's format (fired_recipe), `recipe_len` its length and
   `digest` its SHA-256; `marker` the witness marker its payload fired under. */
/* The request a request finding's fire observed leaving for the attacker's host (request_parked_at): its method,
   URL and Fetch §2.2.5 Requests destination, owned, and the credentials mode and address class its producer
   stated. */
typedef struct { char *method, *url, *destination; FetchCredentialsMode credentials; FetchAddressClass address; }
        RequestLeft;
/* `left` is a request finding's leaving request; its `method` is NULL for every other class. `in` is the minimal
   input class per attacker source (finding_inputs_of), `nin` of them, owned. `first` is whether no earlier
   finding held its NOVELTY_FINDING identity when it was stored: the one the zone's take states for that
   identity. */
typedef struct { int cls, search; char *source; char *root; char *poc; char *acts; int under_act; char *gates;
                 char *attack; char *recipe; size_t recipe_len; char digest[65];
                 char marker[SOLVE_WITNESS_MARKER_DIGITS + 1]; RequestLeft left;
                 struct RouteInput *in; int nin; int first;
                 int claims;   /* its attack opens a document no run asked for (attack.h's `notAsked`) */
                 int relies;   /* how many things its proof relies on (world_relies_on, and `claims`) */
                 int taken;    /* whether the zone's take has stated it as it stands */ }
        Finding;
/* The request a request class fire observed leaving, held from request_parked_at to the record_sink its
   fire_observed reaches; NULL outside that call. */
static const FetchRequest *g_request_left = NULL;

/* Each attacker's answer to a request and the identity the request class searches that request's address
   under (solve_attacker_reply_named): `reply` the attacker-server base source, `address` the request search's
   source. Owned; released at solve_free. */
typedef struct { char *reply, *address; } ReplyAddress;
static ReplyAddress *g_reply_addr = NULL;
static int g_reply_addr_n = 0;
static Finding *g_sinks = NULL; static int g_sinks_n = 0, g_sinks_cap = 0;
/* The findings the zone's take has passed (solve_take), and its last page, owned until the next take. A finding
   changes only where a proof that relies on less replaces it (record_sink), which moves the take back to it. */
static int g_sinks_taken;
static char *g_take_page;

/* Whether the running flow's world asked anything of a declared principal (an origin's pin, or any branch its
   bytes reach): the counts of concolic_principal_pins and concolic_principal_decided. */
static int flow_demands_principal(void) {
    return concolic_principal_pins(NULL, NULL) + concolic_principal_decided();
}

/* A fire under message acts the run left unknown, every message composed, queued for its verification: the
   same payload on this search's path with the compositions delivered (`dl`, consumed), and the other bases'
   heads its candidate composes first (`dc`, consumed; NULL for none). One per distinct pair. */
static void queue_verification(Cand *e, const char *payload, const char *head, char *dl, DeliveryCompose *dc) {
    void *grown;

    for (int i = 0; i < e->nvf; i++)
        if (!strcmp(e->vf[i].payload, payload) && (e->vf[i].dl ? dl && !strcmp(e->vf[i].dl, dl) : !dl) &&
            e->vf[i].ngate == e->ngate) {
            free(dl);
            delivery_compose_free(dc);
            return;
        }
    grown = realloc(e->vf, (size_t)(e->nvf + 1) * sizeof *e->vf);
    CHECK(grown, "solve: OOM queueing a fire's verification");
    e->vf = grown;
    e->vf[e->nvf].payload = reclaim_strdup(payload);
    CHECK(e->vf[e->nvf].payload, "solve: OOM queueing a fire's verification");
    e->vf[e->nvf].head = concolic_head_is_payloads(head) ? reclaim_strdup(head) : NULL;
    CHECK(e->vf[e->nvf].head || !concolic_head_is_payloads(head), "solve: OOM queueing a fire's verification");
    e->vf[e->nvf].ngate = e->ngate;
    e->vf[e->nvf].compose = dc;
    e->vf[e->nvf].tag = 0;
    e->vf[e->nvf++].dl = dl;
    seeds_file(e);
}

/* One pinned attacker source, learned as a gate of search `ud` unless it holds one for that source already. */
static void gate_learn(void *ud, const char *src, const char *equals, int composable) {
    Cand *e = ud;
    char **gs, **gv;

    if (!composable) return;
    for (int i = 0; i < e->ngate; i++)
        if (concolic_same_gate(e->gate_src[i], src)) return;
    gs = realloc(e->gate_src, (size_t)(e->ngate + 1) * sizeof *gs);
    CHECK(gs, "solve: OOM learning a search's gate");
    e->gate_src = gs;
    gv = realloc(e->gate_val, (size_t)(e->ngate + 1) * sizeof *gv);
    CHECK(gv, "solve: OOM learning a search's gate");
    e->gate_val = gv;
    gs[e->ngate] = reclaim_strdup(src);
    gv[e->ngate] = reclaim_strdup(equals);
    CHECK(gs[e->ngate] && gv[e->ngate], "solve: OOM learning a search's gate");
    e->ngate++;
}

/* Whether a gate of search `e` sets the component `ask` tests. A source has one value in one world, and the gate's is kept: a
   pin the path made, or the address that brought the request to the attacker's server, whose own fire passed the tests before
   that request. The probe then asks nothing there.
   Named residual. Not covered: a test of that component made after the request, which the gate's value may fail. Next diff
   builds: the request's address composed under those tests too. Absence shows as: a parked search on a reply of the attacker's
   whose page also compares the address with a text of its own. */
static int ask_is_gated(const Cand *e, const InputAsk *ask) {
    for (int i = 0; i < e->ngate; i++)
        if (concolic_same_gate(e->gate_src[i], ask->src)) return 1;
    return 0;
}

/* One component's tests (concolic_path_asks), of search `ud`. */
static void ask_take(void *ud, InputAsk *ask) {
    Cand *e = ud;

    if (!e->asks) e->asks = input_probe_new();
    input_probe_add(e->asks, *ask);
}

/* The slot label of the text piece `k` of ask `i` composes, `ASK_LABEL` first, which begins no source's name. */
#define ASK_LABEL '\x1f'
static InputPiece *ask_piece(const Cand *e, const char *label) {
    int i = 0, k = 0;

    if (!label || label[0] != ASK_LABEL) return NULL;
    CHECK(sscanf(label + 1, "%d:%d", &i, &k) == 2 && i >= 0 && e->asks && i < e->asks->n && k >= 0 && k < e->asks->ask[i].n,
          "solve: a composition is labelled with no test of its search");
    return &e->asks->ask[i].p[k];
}

static void cand_route_release(Cand *e);
/* A probe's run arrived at the route's write: what it showed of the tested values says what each component must hold, a gate
   of every candidate after it. A component it shows no text for is none, and a fire then states the test as missing. */
static void asks_settle(Cand *e) {
    const Flow *f = flow_running();
    int owed = 0;   /* the components the arriving run read as the probe, less those answered */

    if (!e->asks || e->asks_settled || !e->reinject) return;   /* a run that gives its search the path settles it after */
    for (int i = 0; i < f->cand_gn; i++) owed += input_is_probe(f->cand_gval[i]);
    e->asks_settled = 1;
    for (int i = 0; i < e->asks->n; i++) {
        char *read = ask_is_gated(e, &e->asks->ask[i]) ? NULL : input_ask_solve(e->asks, &e->asks->ask[i]);

        if (read) { gate_learn(e, e->asks->ask[i].src, read, 1); e->asks_gated = 1; }
        owed -= read != NULL;
        free(read);
    }
    input_probe_settle(e->asks);
    seeds_moved();
    if (e->path_probed && owed > 0) cand_route_release(e);   /* the next detection gives it one */
}

/* Drops search `e`'s gates on the base `src` is delivered through: the fire's address bytes there, which sent
   the request to the attacker's host, decide that base, as a head composed from the frozen path's facets on it
   cannot. */
static void gate_drop_base(Cand *e, const char *src) {
    const char *base = concolic_delivery_base(src);
    int k = 0;

    CHECK(base != NULL, "solve: a linked address names no declared base");
    for (int i = 0; i < e->ngate; i++) {
        const char *b = concolic_delivery_base(e->gate_src[i]);

        if (b && !strcmp(b, base)) { free(e->gate_src[i]); free(e->gate_val[i]); continue; }
        e->gate_src[k] = e->gate_src[i];
        e->gate_val[k++] = e->gate_val[i];
    }
    e->ngate = k;
}

/* Whether one of the `n` gates `gsrc` is a whole component of the base `src` is delivered through (a gate whose
   walk to its base meets no tuple key): its bytes decide that base, as gate_drop_base has a linked address's do,
   so a head composed from a path's facets there is no second value. */
static int gates_decide_base(char *const *gsrc, int n, const char *src) {
    const char *base = concolic_delivery_base(src);

    CHECK(base != NULL, "solve: a composed head names no declared base");
    for (int i = 0; i < n; i++) {
        const char *b = concolic_delivery_base(gsrc[i]);

        if (b && !strcmp(b, base) && !concolic_source_delivery_key(gsrc[i])) return 1;
    }
    return 0;
}

/* The compositions of the other sources a path filed facets on, each with its source, owned: another base's
   (concolic_path_heads), or a message origin's (concolic_path_origins), whose second and later are tried in turn
   (`fallback`) until one composes a value. */
typedef struct { ConcolicCompose **c; char **src; unsigned char *fallback; int n; } HeadsTaken;

static void heads_add(HeadsTaken *h, const char *src, ConcolicCompose *c, int fallback) {
    unsigned char *gf = realloc(h->fallback, (size_t)h->n + 1);
    ConcolicCompose **gc = realloc(h->c, (size_t)(h->n + 1) * sizeof *gc);
    char **gs;

    CHECK(gc, "solve: OOM taking a path's heads");
    h->c = gc;
    gs = realloc(h->src, (size_t)(h->n + 1) * sizeof *gs);
    CHECK(gs, "solve: OOM taking a path's heads");
    h->src = gs;
    h->src[h->n] = reclaim_strdup(src);
    CHECK(h->src[h->n] && gf, "solve: OOM taking a path's heads");
    h->fallback = gf;
    h->fallback[h->n] = fallback != 0;
    h->c[h->n++] = c;
}

static void heads_take(void *ud, const char *src, ConcolicCompose *c) { heads_add(ud, src, c, 0); }

static void dl_field(const char **p, const char **at, size_t *n);

typedef struct { HeadsTaken *h; const char *src; int n; } OriginsTaken;

static void origins_take(void *ud, ConcolicCompose *c) {
    OriginsTaken *o = ud;

    heads_add(o->h, o->src, c, o->n++ > 0);
}

/* Takes the origins the path admits of each message in the template `tmpl` (Cand.dl_tmpl; NULL for none) whose origin
   it matched against a RegExp. */
static void template_origins(const char *tmpl, HeadsTaken *h) {
    const char *s, *x;
    size_t sn, xn;

    for (const char *p = tmpl; p && *p;) {
        const char *hash;
        char *src;

        dl_field(&p, &s, &sn);
        dl_field(&p, &x, &xn);
        hash = memchr(s, '#', sn);
        if (!hash || (size_t)(hash - s) + 2 != sn || hash[1] != '0') continue;   /* a source's first candidate */
        src = reclaim_strndup(s, (size_t)(hash - s));
        CHECK(src, "solve: OOM naming a message's origin");
        concolic_path_origins(src, origins_take, &(OriginsTaken){ h, src, 0 });
        free(src);
    }
}

static void heads_free(HeadsTaken *h) {
    for (int i = 0; i < h->n; i++) { concolic_compose_free(h->c[i]); free(h->src[i]); }
    free(h->c); free(h->src); free(h->fallback);
    *h = (HeadsTaken){ 0 };
}

/* One delivery composing `head` (the root's URL head, owned; NULL for none) in an unlabelled slot, then each of
   `h`'s compositions in a slot labelled with its source, sealed; NULL where none holds a search. `h` is emptied:
   a base whose facets admit no value without a search is no gate. */
static DeliveryCompose *heads_delivery(ConcolicCompose *head, HeadsTaken *h) {
    int n = head != NULL, k = 0;
    DeliveryCompose *dc;

    for (int i = 0; i < h->n; i++) n += h->c[i] != NULL;
    dc = n ? delivery_compose_new(n) : NULL;
    if (head) delivery_compose_set(dc, k++, head, NULL, 0);
    for (int i = 0; i < h->n; i++)
        if (h->c[i]) { delivery_compose_set(dc, k++, h->c[i], h->src[i], h->fallback[i]); h->c[i] = NULL; }
    heads_free(h);
    if (dc) delivery_compose_seal(dc);
    return dc;
}

/* What a fired run's own pins say about its arms: how many attacker sources it pinned and did not deliver, and
   how many of those this file cannot deliver at all. */
typedef struct { int n, refused; } GateTally;

static void gate_tally(void *ud, const char *src, const char *equals, int composable) {
    GateTally *t = ud;

    (void)src; (void)equals;
    t->n++;
    t->refused += !composable;
}

/* The examples a fired path took from its string domains (concolic_path_proposals), a base `heads` composes aside: that
   base is delivered by its head. Counted into `t`, or with `e` learned as the search's gates. */
typedef struct { GateTally *t; Cand *e; const HeadsTaken *heads; } ProposalWalk;

static void proposal_walk(void *ud, const char *src, const char *equals, int composable) {
    ProposalWalk *p = ud;
    const char *base = concolic_delivery_base(src);

    for (int i = 0; i < p->heads->n; i++)
        if (base && !strcmp(p->heads->src[i], base)) return;
    if (p->e) gate_learn(p->e, src, equals, composable);
    else gate_tally(p->t, src, equals, composable);
}

/* A candidate's fire was observed (the marker called, or a request class's request leaving): a PoC when every act
   its path needs is one a person performs, else a refusal the search records. */
static void search_settled(Cand *e);
/* Whether candidate `f`'s fire rests on something no attacker does (attack_missing), which its search `e` then keeps
   where it is the shortest such list yet. */
static int fire_forced(JSContext *ctx, Flow *f, Cand *e) {
    AttackMissing *missing;
    int n = 0;

    CHECK(e != NULL && e->root != NULL, "an @S candidate fired for a search this session has no root for");
    missing = attack_missing(ctx, f, e->root, &n);
    if (!n) { free(missing); return 0; }
    DCHECK(f == flow_running(), "a forced fire was recorded for a flow that does not hold the thread");
    candidate_measured();   /* the list is this candidate's output */
    e->fired_forced++;
    {
        int inputs = 0;

        for (int i = 0; i < n; i++) inputs += !strcmp(missing[i].kind, "input-arm");
        e->fired_undelivered |= inputs == n;
    }
    if (n == 1 && (!strcmp(missing[0].kind, "state") || !strcmp(missing[0].kind, "typed")) &&
        !concolic_root_attackers_any(e->root)) {
        e->settled = 1;
        search_settled(e);
    }
    if (!e->nmissing || n < e->nmissing) {
        attack_missing_free(e->missing, e->nmissing);
        e->missing = missing;
        e->nmissing = n;
        free(e->forced_poc);
        e->forced_poc = reclaim_strdup(f->cand_payload);
        CHECK(e->forced_poc, "solve: OOM keeping a forced fire's payload");
    } else attack_missing_free(missing, n);
    return 1;
}

static void fire_observed(JSContext *ctx, Flow *f) {
    int no_act, unsolved;
    char *acts, *refused, *dl;

    DCHECK(f && f->cand_src && f->cand_payload && f->fire.kind == FIRE_SINK,
           "an @S candidate flow fired holding no source, no payload or no sink class — a finding IS that "
           "triple, so a flow carrying half of it was assembled somewhere that does not go through the seeder "
           "or the cold tier's rebuild");
    acts = act_list_json(f, &no_act, &unsolved, &refused, &dl);
    /* Named residual. Not covered: a world that asked anything of a message's origin, whose sender would have
       to hold an origin composed from that demand under the source's forgeability rules (an attacker owns an
       origin's host, never another site's). Next diff builds: the origin composed from the principal's
       domain beside the data, delivered at the origin source and stated in the act's route. Absence shows as:
       a fire behind an origin check counted under `firedUnsolvedAct` with no verification run. */
    if (!no_act && f->cand_dn > 0 && flow_demands_principal()) unsolved = 1;
    if (no_act || unsolved) {
        Cand *e = flow_search(f);

        CHECK(e != NULL, "an @S candidate fired for a search this session has no entry for");
        if (no_act) { e->fired_no_act++; fire_forced(ctx, f, e); }
        else e->fired_unsolved_act++;
        if (!no_act && !refused && dl && f->cand_dn == 0 && e->pg_demand == PG_NONE && !flow_demands_principal()) {
            queue_verification(e, f->cand_payload, f->cand_head, dl, NULL);
            dl = NULL;
        }
        free(dl);
        if (!e->refused_acts) { e->refused_acts = acts; e->composition_refused = refused; }
        else { free(acts); free(refused); }
        return;
    }
    DCHECK(dl == NULL, "a fire with every message delivered still composed one");
    DCHECK(refused == NULL, "a fire recorded as a PoC carries a message composition's refusal");
    /* A pin this run made on an attacker source, or an example its string domain proposed for one, is a value the
       replayed path took and no delivery carried, so the PoC would not state the value its path needs. The source becomes a gate of the search and the payload is
       verified again under it; a source no delivery here can carry is counted and goes no further. */
    {
        Cand *e = flow_search(f);
        GateTally t = { 0, 0 };
        HeadsTaken h = { 0 };

        CHECK(e != NULL && e->root != NULL, "an @S candidate fired for a search this session has no root for");
        concolic_path_gates(e->root, gate_tally, &t);
        concolic_path_heads(e->root, heads_take, &h);
        for (int i = 0; i < h.n; i++) { t.n++; t.refused += !h.c[i]; }
        concolic_path_proposals(e->root, proposal_walk, &(ProposalWalk){ &t, NULL, &h });
        if (t.n) {
            e->fired_ungated++;
            /* The other bases' heads are composed by the verification's candidate as its first work, which
               retires it where one admits no value (cand_composed). */
            if (!t.refused) {
                concolic_path_gates(e->root, gate_learn, e);
                concolic_path_proposals(e->root, proposal_walk, &(ProposalWalk){ NULL, e, &h });
                queue_verification(e, f->cand_payload, f->cand_head, flow_deliveries_text(f), heads_delivery(NULL, &h));
            }
            heads_free(&h);
            free(acts);
            return;
        }
        heads_free(&h);
    }
    if (refire_fired(ctx, f, acts)) return;
    /* A finding is stated as proven only where its record alone performs it. */
    if (fire_forced(ctx, f, flow_search(f))) { free(acts); return; }
    record_sink(ctx, sink_class_of_name(fire_target_sink(&f->fire)), f->cand_src, f->cand_payload, acts,
                acts != NULL);
    /* The PoC is this candidate's output. */
    DCHECK(f == flow_running(), "a fire was recorded for a flow that does not hold the thread");
    candidate_measured();
}

static char g_witness_marker[SOLVE_WITNESS_MARKER_DIGITS + 1];
static char g_witness[sizeof WITNESS_HEAD + SOLVE_WITNESS_MARKER_DIGITS + sizeof WITNESS_TAIL];

const char *solve_witness(void)
{
    CHECK(g_witness[0], "a breakout was constructed before solve_init minted the analysis marker");
    return g_witness;
}

/* The witness `payload` carries, into `w` (WITNESS_HEAD, its marker, WITNESS_TAIL), or NULL for a payload that
   carries none, which is a probe. The marker is a slot of the candidate's bytes rather than of the instance, so
   every partition and the fire oracle ask the running flow's own witness: a candidate built with another marker
   than the instance's (a re-fire, solve_refire) fires under that marker. */
typedef char CandWitness[sizeof g_witness];
static const char *payload_witness(const char *payload, CandWitness w)
{
    const char *h, *m;
    size_t n;

    if (!(h = strstr(payload, WITNESS_HEAD))) return NULL;
    m = h + sizeof WITNESS_HEAD - 1;
    n = strspn(m, "0123456789");
    DCHECK(n == SOLVE_WITNESS_MARKER_DIGITS && m[0] != '0' && !strncmp(m + n, WITNESS_TAIL, sizeof WITNESS_TAIL - 1),
           "a candidate's payload carries the witness head without a marker of its class and the witness tail — "
           "every breakout is built around one whole witness (solve_witness), so these bytes were assembled "
           "outside the derivations");
    snprintf(w, sizeof(CandWitness), "%s%.*s%s", WITNESS_HEAD, (int)n, m, WITNESS_TAIL);
    return w;
}

static const char *cand_witness(const Flow *f, CandWitness w)
{
    DCHECK(f != NULL && f->cand_payload != NULL, "a candidate's witness was asked of no flow, or of one with no payload");
    return payload_witness(f->cand_payload, w);
}

/* The marker digits of witness `w` (payload_witness's), borrowed from it. */
static const char *witness_marker_of(const char *w) { return w + sizeof WITNESS_HEAD - 1; }

/* Whether `marker` is of the witness marker's class: SOLVE_WITNESS_MARKER_DIGITS decimal digits, the first not
   zero. */
static int witness_marker_is(const char *marker)
{
    size_t n = strlen(marker);

    return n == SOLVE_WITNESS_MARKER_DIGITS && strspn(marker, "0123456789") == n && marker[0] != '0';
}

/* A re-fire: a recipe seeded as one frontier member under a session's marker (solve_recipe_member). `r` is the
   recipe read back from its text and `digest` that text's SHA-256, and `payload` its payload filled with
   `marker`. Once its member fired, `poc`, `attack` and `acts` are that session's record, all owned, and
   `diverged` names the divergence rule's reason (solver/recipe.h) where the fire is not the recipe's re-fire.
   `left` is the verdict a re-fire that never fired reaches: the reason its last member on the recipe's path left
   it or ended, the moment that happens (refire_path_left).
   `leaner`: the recipe is a finding's with one act left out (finding_leaner), so its fire is no re-fire of that
   recipe but a proof of its own, which record_sink takes in the finding's place, and nothing else of it is stated. */
typedef struct {
    Recipe *r;
    char digest[65], marker[SOLVE_WITNESS_MARKER_DIGITS + 1];
    int cls, seeded, leaner;
    char *payload;
    char *poc, *attack, *acts;
    const char *diverged, *left;
} Refire;
static Refire *g_refires = NULL;
static int g_refires_n = 0;

/* The re-fire flow `f` is a member of (its `cand_refire`), or NULL. A member carries its recipe's source and sink
   class, which refire_seed gave it and a fork or the cold tier carries. */
static Refire *refire_of(const Flow *f)
{
    Refire *rf;

    if (!f->cand_refire) return NULL;
    DCHECKF(f->cand_refire <= g_refires_n, "a flow names re-fire %d of the %d queued", f->cand_refire, g_refires_n);
    rf = &g_refires[f->cand_refire - 1];
    DCHECK(f->cand_src && f->fire.kind == FIRE_SINK && !strcmp(rf->r->src, f->cand_src) &&
           rf->cls == sink_class_of_name(fire_target_sink(&f->fire)),
           "a re-fire's member carries another source or sink class than its recipe's");
    return rf;
}

const Recipe *solve_refire_recipe(const Flow *f)
{
    const Refire *rf = refire_of(f);

    return rf ? rf->r : NULL;
}

int solve_refire_named(const char *digest, const char *marker)
{
    for (int i = 0; i < g_refires_n; i++)
        if (!strcmp(g_refires[i].digest, digest) && !strcmp(g_refires[i].marker, marker)) return i + 1;
    return 0;
}

void solve_refire_name(int refire, const char **digest, const char **marker)
{
    DCHECKF(refire >= 1 && refire <= g_refires_n, "re-fire %d of the %d queued was named", refire, g_refires_n);
    *digest = g_refires[refire - 1].digest;
    *marker = g_refires[refire - 1].marker;
}

/* Fetch §2.2.6's URL list of reply `v` (a record, not a network error) as its URLs joined by `\n`, malloc'd. */
static char *reply_url_list_text(JSContext *ctx, JSValueConst v)
{
    JSValue ul = JS_GetPropertyStr(ctx, v, "urlList");
    int64_t n = 0;
    size_t at = 0;
    char *out = malloc(1);

    CHECK(out != NULL && !JS_IsException(ul) && JS_GetLength(ctx, ul, &n) == 0,
          "solve: OOM reading a reply's URL list");
    DCHECKF(JS_IsArray(ul) && n >= 1, "a reply the zone handed carries no URL list of at least one URL (%lld)",
            (long long)n);
    *out = 0;
    for (int64_t i = 0; i < n; i++) {
        JSValue e = JS_GetPropertyInt64(ctx, ul, i);
        const char *u = JS_ToCString(ctx, e);
        size_t k;

        CHECK(u != NULL, "solve: OOM reading a reply's URL list");
        k = strlen(u);
        out = realloc(out, at + k + 2);
        CHECK(out != NULL, "solve: OOM reading a reply's URL list");
        if (i) out[at++] = '\n';
        memcpy(out + at, u, k + 1);
        at += k;
        JS_FreeCString(ctx, u);
        JS_FreeValue(ctx, e);
    }
    JS_FreeValue(ctx, ul);
    return out;
}

/* The replies flow `f`'s path consumed, appended to `r` as `R` entries: each answered record of its trail once, in
   arrival order, with the occurrence of its identity among them. A reply this engine modelled (an unobserved
   record) is no input of the run and states none. With `at` non-NULL, `*at` takes (malloc'd) for each appended
   entry how many of the trail's replies, consecutive repeats folded, the path had consumed once it arrived. */
static void trail_replies(JSContext *ctx, const Flow *f, Recipe *r, int **at)
{
    uint64_t *ids = NULL;
    int n = 0, first = r->nreply;

    for (const ReplyTrailRow *t = f->trail; t; t = reply_trail_up(t)) {
        if (n && ids[n - 1] == reply_trail_id(t)) continue;
        ids = realloc(ids, (size_t)(n + 1) * sizeof *ids);
        CHECK(ids != NULL, "solve: OOM walking a fired path's replies");
        ids[n++] = reply_trail_id(t);
    }
    for (int i = n - 1; i >= 0; i--) {
        const ReplyRecord *rec = reply_record_by_id(ids[i]);
        JSValue v = reply_record_reply(ctx, rec);
        ReplyRecordKey k;
        RecipeReply rep = { 0 };
        char *hdr = NULL, *text = NULL, *sniffed = NULL, *urls = NULL;

        if (!JS_IsNull(v) && fetch_reply_unobserved(ctx, v)) { JS_FreeValue(ctx, v); continue; }
        if (at) {
            *at = realloc(*at, (size_t)(r->nreply + 1 - first) * sizeof **at);
            CHECK(*at != NULL, "solve: OOM placing a fired path's replies");
            (*at)[r->nreply - first] = n - i;
        }
        reply_record_key(rec, &k);
        rep.method = (char *)k.method; rep.mode = (char *)k.mode; rep.policy = (char *)k.referrer_policy;
        rep.referrer = (char *)k.referrer; rep.url = (char *)k.url; rep.credentials = (char *)k.credentials;
        if (k.has_body)
            for (int b = 0; b < REPLY_BODY_DIGEST_LEN; b++) snprintf(rep.body + 2 * b, 3, "%02x", k.body_digest[b]);
        for (int j = 0; j < r->nreply; j++) {
            const RecipeReply *o = &r->reply[j];

            rep.occurrence += !strcmp(o->method, rep.method) && !strcmp(o->mode, rep.mode) &&
                              !strcmp(o->policy, rep.policy) && !strcmp(o->referrer, rep.referrer) &&
                              !strcmp(o->url, rep.url) && !strcmp(o->credentials, rep.credentials) &&
                              !strcmp(o->body, rep.body);
        }
        rep.status = -1;
        hdr = reclaim_strdup("");
        CHECK(hdr != NULL, "solve: OOM stating a reply's header list");
        rep.text = rep.type = rep.sniffed = rep.urls = "";
        if (!JS_IsNull(v)) {
            HeaderList hl = { 0 };
            JSValue body = fetch_reply_body(ctx, v);
            size_t bn, at = 0;
            const uint8_t *bytes = fetch_body_bytes(ctx, body, &bn);
            uint8_t d[32];
            SecureHash h;

            rep.status = fetch_reply_status(ctx, v);
            rep.text = text = fetch_reply_status_text(ctx, v);
            rep.sniffed = sniffed = fetch_reply_computed_type(ctx, v);
            rep.type = fetch_reply_type(ctx, v) == FETCH_REPLY_BASIC ? "basic"
                     : fetch_reply_type(ctx, v) == FETCH_REPLY_CORS ? "cors" : "opaque";
            rep.urls = urls = reply_url_list_text(ctx, v);
            fetch_reply_header_list(ctx, v, &hl);
            for (int e = 0; e < hl.n; e++) {
                size_t add = strlen(hl.e[e].name) + strlen(hl.e[e].value) + 4;

                DCHECK(!hl.e[e].shape, "a reply the zone handed holds a header whose value is no bytes");
                hdr = realloc(hdr, at + add + 1);
                CHECK(hdr != NULL, "solve: OOM stating a reply's header list");
                at += (size_t)snprintf(hdr + at, add + 1, "%s: %s\r\n", hl.e[e].name, hl.e[e].value);
            }
            header_list_free(&hl);
            secure_hash_init(&h, SECURE_HASH_SHA256);
            secure_hash_update(&h, bytes, bn);
            secure_hash_finish(&h, d, sizeof d);
            for (int b = 0; b < 32; b++) snprintf(rep.digest + 2 * b, 3, "%02x", d[b]);
            JS_FreeValue(ctx, body);
        }
        rep.headers = hdr;
        rep.grants = (char *)reply_record_grants(rec);
        recipe_add_reply(r, &rep);
        free(hdr); free(text); free(sniffed); free(urls);
        JS_FreeValue(ctx, v);
    }
    free(ids);
}

/* The due point of act `a`, the `i`-th of `f`'s path (recipe.h's `after`), malloc'd: the act before it when no reply
   arrived between the two, else the last `R` entry of `r` (its first `nreply`, placed by `at`) that had arrived,
   else none. */
static char *act_after(const Flow *f, int i, const Recipe *r, int nreply, const int *at)
{
    const FlowAct *a = &f->recipe_acts[i];
    int j = nreply - 1;
    char *out;

    if (i > 0 && f->recipe_acts[i - 1].replies == a->replies) {
        out = composef("A %d", i - 1);
    } else {
        while (j >= 0 && at[j] > a->replies) j--;
        if (j < 0) out = reclaim_strdup("");
        else {
            const RecipeReply *p = &r->reply[j];
            long occ = 0;

            /* Counted among the fields `after` states, so the entry names its reply without the `R` list. */
            for (int e = 0; e < j; e++)
                occ += !strcmp(r->reply[e].method, p->method) && !strcmp(r->reply[e].url, p->url) &&
                       !strcmp(r->reply[e].body, p->body);
            out = composef("R %ld %s %s%s%s", occ, p->method, p->url, *p->body ? " " : "", p->body);
        }
    }
    CHECK(out != NULL, "solve: OOM stating an act's due point");
    return out;
}

char *solve_act_after(JSContext *ctx, const Flow *f, int i)
{
    Recipe *r = recipe_new();
    int *at = NULL;
    char *out;

    DCHECKF(i >= 0 && i < f->recipe_acts_n, "the due point of act %d of a path holding %d was asked", i,
            f->recipe_acts_n);
    trail_replies(ctx, f, r, &at);
    out = act_after(f, i, r, r->nreply, at);
    free(at);
    recipe_free(r);
    return out;
}

/* The `A` entries of `f`'s acts, after `r`'s replies were appended in arrival order (`at`, trail_replies). */
static void recipe_acts_of(const Flow *f, Recipe *r, int nreply, const int *at)
{
    for (int i = 0; i < f->recipe_acts_n; i++) {
        const FlowAct *a = &f->recipe_acts[i];
        char *after = act_after(f, i, r, nreply, at);
        RecipeAct e = { (char *)a->by, (char *)a->kind, (char *)world_doc_seed_path(a->doc), a->target, a->detail,
                        after, a->readiness };

        recipe_add_act(r, &e);
        free(after);
    }
}

/* Why the fire of re-fire `rf`'s member `f` (the running flow) is not the recipe's re-fire, by recipe.h's
   divergence rule, or NULL when every entry the recipe states was met. */
static const char *refire_divergence(JSContext *ctx, Refire *rf, const Flow *f)
{
    const Recipe *r = rf->r;
    Recipe *now = recipe_new();
    const char *why = NULL;
    uint64_t *chain;
    uint32_t *doc;
    unsigned char *again;
    int called;

    if (decide_answers_unmet()) why = "a forced arm the recipe states was never asked, or was decided on the other arm";
    called = chain_take(f, &chain, &doc, &again);
    if (!why && called != r->ndrive) why = "a drive the recipe states was never called";
    for (int i = 0; !why && i < called; i++)
        if (chain[i] != r->drive[i].locator || strcmp(world_doc_seed_path(doc[i]), r->drive[i].doc) ||
            again[i] != r->drive[i].again)
            why = "a drive the recipe states was never called";
    free(chain); free(doc); free(again);
    trail_replies(ctx, f, now, NULL);
    for (int i = 0; !why && i < r->nreply; i++) {
        const RecipeReply *a = &r->reply[i];
        int met = 0;

        for (int j = 0; !met && j < now->nreply; j++) {
            const RecipeReply *b = &now->reply[j];

            met = !strcmp(a->method, b->method) && !strcmp(a->mode, b->mode) && !strcmp(a->policy, b->policy) &&
                  !strcmp(a->referrer, b->referrer) && !strcmp(a->url, b->url) &&
                  !strcmp(a->credentials, b->credentials) && !strcmp(a->body, b->body) &&
                  a->occurrence == b->occurrence && a->status == b->status && !strcmp(a->text, b->text) &&
                  !strcmp(a->type, b->type) && !strcmp(a->sniffed, b->sniffed) && !strcmp(a->urls, b->urls) &&
                  !strcmp(a->headers, b->headers) && !strcmp(a->digest, b->digest);
        }
        if (!met) why = "a reply the recipe states was never asked, or was answered otherwise";
    }
    recipe_free(now);
    /* The acts in order: each the recipe states performed by the same party, of its kind, at its target, with its
       detail, and none the recipe does not state. The due point is no second fact to compare: a replayed act is
       performed where it holds (engine_replayed_act), and an activation at its Window's first read of activation
       state where it holds (core/html/user_activation.c's ua_flag_run). */
    if (!why && f->recipe_acts_n < r->nact) why = "an act the recipe states was never performed";
    if (!why && f->recipe_acts_n > r->nact) why = "an act the recipe does not state was performed";
    for (int i = 0; !why && i < r->nact; i++) {
        const FlowAct *b = &f->recipe_acts[i];
        const RecipeAct *a = &r->act[i];

        if (strcmp(a->by, b->by) || strcmp(a->kind, b->kind) || strcmp(a->doc, world_doc_seed_path(b->doc)) ||
            strcmp(a->target, b->target) || strcmp(a->detail, b->detail))
            why = "an act the recipe states was performed otherwise";
    }
    return why;
}

/* Whether re-fire `k` has a member other than `except` standing on its recipe's path: a flow of its family, in
   memory or a stub, that has not left the path and was not retired. */
static int refire_on_path(int k, const Flow *except)
{
    for (int i = 0; ; i++) {
        const Flow *g = flow_at(i);

        if (!g) return 0;
        if (g != except && g->cand_refire == k && !g->cand_refire_left && !g->retired) return 1;
    }
}

/* Member `f` of a re-fire no longer stands on its recipe's path, for `why`: the re-fire's verdict is that the
   path was left when no other member stands on it and none fired. */
static void refire_path_left(const Flow *f, const char *why)
{
    Refire *rf = refire_of(f);

    if (!rf || rf->poc || rf->left || refire_on_path(f->cand_refire, f)) return;
    rf->left = why;
}

void solve_refire_left(const char *why)
{
    Flow *f = flow_running();

    DCHECK(f != NULL && why != NULL, "a re-fire member's departure was stated with no flow switched in or no reason");
    if (!f->cand_refire || f->cand_refire_left) return;
    f->cand_refire_left = why;
    refire_path_left(f, why);
}

/* A fire of flow `f` that is a re-fire's member: the session's record composed from this world as record_sink
   composes a finding's, taking `acts`. Answers 0, taking nothing, for a fire no re-fire owns. A re-fire pays
   nothing: the recipe's finding is the identity. A later fire by another arm replaces a record only where the
   first diverged and the later one does not; a re-fire whose path was left states that verdict alone, since
   every later fire is a departed member's. */
static int refire_fired(JSContext *ctx, const Flow *f, char *acts)
{
    Refire *rf = refire_of(f);
    const char *why;

    if (!rf || rf->leaner) return 0;
    DCHECK(f == flow_running(), "a re-fire's fire was recorded for a flow that is not switched in");
    if (rf->left || (rf->poc && !rf->diverged)) { free(acts); return 1; }
    why = refire_divergence(ctx, rf, f);
    if (rf->poc && why) { free(acts); return 1; }
    free(rf->poc); free(rf->attack); free(rf->acts);
    rf->diverged = why;
    rf->poc = concolic_candidate_poc(rf->r->root, f->cand_payload, rf->r->head, rf->r->lead);
    rf->attack = attack_json(ctx, f, NULL);
    rf->acts = acts;
    CHECK(rf->poc && rf->attack, "solve: OOM recording a re-fire's bytes");
    return 1;
}

/* Whether `s` holds the running candidate's own witness: the partition every sink's candidate arm makes between a
   breakout's bytes and a probe's or the page's. */
static int holds_own_witness(const char *s)
{
    CandWitness w;
    const char *own = cand_witness(flow_running(), w);

    return own != NULL && strstr(s, own) != NULL;
}

/* The fire oracle at the attacker page's receipt of the witness's post (window_message.c, after HTML §9.3.3 step
   8.1's origin check), read the instant the post is made: a flow owes nobody completion, and flow_remove frees a
   sold flow's substitution without passing solve_flow_end. A message outside a candidate flow is the page's own
   and proves nothing. Inside one, the fire is the running search's only when the posting code came from one of
   its own writes: the evaluation an admitted eval write handed over in place (`cand_eval_owned`), for a markup
   search an event handler the browser dispatched whose source holds the search's witness, or for a navigation
   search the javascript: URL evaluation the browser's own navigation runs whose source holds it.
   Named residual. Not covered: an eval write's function called after a later witness write (`new Function` kept
   and called) answers that later write's verdict. Next diff builds: the verdict on the function the write made.
   Absence shows as: an eval search parked with `escaped` above zero and no fire. */
/* Whether flow `f` runs a markup search and the code posting now is an event handler the browser compiled from
   its witness `own`: the nearest page frame runs a function compiled under HTML §8.1.8.1's handler script name
   whose source holds the witness, and one of the search's own writes made such a handler (`cand_markup_exec`).
   The page's own handler, or its own code posting a number it read, holds no witness in its source; a handler
   another write of the same bytes made (a decoding of the root the search's own write receives encoded) is that
   write's search's. It is asked of the search's class and not of the flow's last sink write, because the
   handler runs in a later task (an img's `error`) after the page's later writes. */
static int markup_handler_posting(JSContext *ctx, const Flow *f, const char *own)
{
    size_t n = 0, wl = strlen(own);
    const char *src;

    if (f->fire.kind != FIRE_SINK || sink_class_of_name(fire_target_sink(&f->fire)) != SINK_HTML ||
        !f->cand_markup_exec)
        return 0;
    src = JS_RunningPageSource(ctx, EVENT_HANDLER_SCRIPT_NAME, &n);
    if (!src) return 0;
    for (size_t i = 0; i + wl <= n; i++)
        if (!memcmp(src + i, own, wl)) return 1;
    return 0;
}

/* Whether flow `f` runs a navigation search and the code posting now is HTML §7.4.2.3.2's evaluation of a
   javascript: URL whose script source holds its witness `own`: the program the browser's own navigation queued
   (javascript_url_navigate), which a page's own javascript: URL holds no witness in. */
static int navigation_posting(const Flow *f, const char *own)
{
    if (f->fire.kind != FIRE_SINK || sink_class_of_name(fire_target_sink(&f->fire)) != SINK_URL) return 0;
    return engine_running_javascript_url_holding(own, strlen(own));
}

static void witness_received(JSContext *ctx, JSValueConst data)
{
    Flow *f = flow_running();
    CandWitness w;
    const char *own;
    double v;

    if (!f || !f->cand_src) return;   /* the page's own post: no substitution, nothing proved */
    if (!JS_IsNumber(data)) return;
    if (!(own = cand_witness(f, w))) return;   /* a probe carries no witness, so its post is the page's own */
    if (!f->cand_eval_owned && !markup_handler_posting(ctx, f, own) && !navigation_posting(f, own))
        return;
    if (JS_ToFloat64(ctx, &v, data) < 0 || v != strtod(own + sizeof WITNESS_HEAD - 1, NULL)) return;
    fire_observed(ctx, f);
}

/* Run inside an analysis span, as the sink entries are: whether a post proves a fire, and the record it then
   writes, read the search table other flows wrote, so none of it is the posting flow's work. */
void solve_witness_received(JSContext *ctx, JSValueConst data)
{
    ThreadWorkAnalysis a;

    thread_work_analysis_begin(&a);
    witness_received(ctx, data);
    thread_work_analysis_end(&a);
}

/* The door (solve.h) a class's breakout runs through. A request's code runs through none. */
static SolveDoor sink_door(int cls)
{
    switch (cls) {
    case SINK_HTML: return SOLVE_DOOR_MARKUP;
    case SINK_EVAL: return SOLVE_DOOR_COMPILE;
    case SINK_URL:  return SOLVE_DOOR_NAVIGATION;
    default:        return SOLVE_DOOR_NONE;
    }
}

static void policy_refused(SolveDoor door, const char *directive, const CspPolicy *policy, const char *source,
                           size_t n)
{
    Flow *f = flow_running();
    CandWitness w;
    PolicyBlock *grown;
    const char *own;
    char *text;
    Cand *e;

    if (door == SOLVE_DOOR_NONE || !f || !f->cand_src || f->fire.kind != FIRE_SINK) return;
    if (!(own = cand_witness(f, w)) || !memmem(source, n, own, strlen(own))) return;
    e = flow_search(f);
    /* The witness reached code of another kind than the search's breakout, which is another search's sink. */
    if (sink_door(e->sink) != door) return;
    text = csp_policy_serialize(policy);
    CHECK(text != NULL, "solve: OOM keeping the policy that refused a breakout");
    for (int i = 0; i < e->nblock; i++)
        if (!strcmp(e->block[i].directive, directive) && !strcmp(e->block[i].policy, text)) {
            free(text);
            return;
        }
    grown = realloc(e->block, (size_t)(e->nblock + 1) * sizeof *grown);
    CHECK(grown, "solve: OOM keeping a policy's refusal");
    e->block = grown;
    grown[e->nblock].directive = directive;
    grown[e->nblock].policy = reclaim_strdup(text);
    grown[e->nblock].poc = reclaim_strdup(f->cand_payload);
    CHECK(grown[e->nblock].policy && grown[e->nblock].poc, "solve: OOM keeping a policy's refusal");
    e->nblock++;
    free(text);
}

void solve_policy_refused(JSContext *ctx, SolveDoor door, const char *directive, const CspPolicy *policy,
                          const char *source, size_t n)
{
    ThreadWorkAnalysis a;

    (void)ctx;
    DCHECK(directive != NULL && policy != NULL && (source != NULL || n == 0),
           "a policy's refusal was stated without its directive, its policy or its source");
    thread_work_analysis_begin(&a);
    policy_refused(door, directive, policy, source, n);
    thread_work_analysis_end(&a);
}

/* Which parser reads a sink class's own output for the context its breakouts leave: §13.2.5 for markup,
   ECMAScript §12 for eval, URL §4.4 for a request's address and for a navigation's (solve_url.h). */
enum { SINK_DERIVE_HTML = 1, SINK_DERIVE_JS, SINK_DERIVE_URL, SINK_DERIVE_NAV };
/* The sink classes: one row per lexical context the solver breaks out of, holding every fact about the sink
   rather than about a run, which together are the sink's fire oracle. `fires_on` is read off that oracle:
     - eval evaluates its own argument. 19.2.1 and 20.2.1.1.1 announce the source to this file and then compile
       and run it on the flow's own tramp chain, in the scope and strictness the spec gives it;
     - a markup sink's own fragment parse builds the breakout, and its handler runs when the browser component
       that owns the event dispatches it; the derived escapes end in an element that fires on insertion;
     - a navigation sink's `javascript:` URL is run by the browser's own navigation, HTML §7.4.2.3.2 "Evaluate a
       javascript: URL", which §7.4.2.2 "Beginning navigation" queues as a task; url_escape_rung only reads
       whether the address survived as one.
   Whether a policy lets the breakout run is no column: the browser's own checks refuse it on the candidate's path
   (solve_policy_refused), so a fire ran past every policy and Trusted Types requirement there is. A parked
   candidate's sink rebinds by name in solve_resume_candidate, which hands back this table's own name pointer. */
struct SinkClass {
    const char       *name;      /* the display name a report and a parked entry carry */
    int               derive;    /* SINK_DERIVE_*: which parser reads this sink's own output for its context */
    const char       *fires_on;  /* what makes the fired breakout RUN, from the oracle above */
};
static const SinkClass SINKS[] = {
    [SINK_EVAL] = { "eval",      SINK_DERIVE_JS,   "sink-evaluates" },
    [SINK_HTML] = { "innerHTML", SINK_DERIVE_HTML, "parse-insert"   },
    [SINK_URL]  = { "location",  SINK_DERIVE_NAV,  "navigation"     },
    /* A request whose scheme and host an attacker source decides names no endpoint of the app, so it is a
       finding and never an API record; the proof is the request leaving the engine for the attacker's host.
       A request the attacker only shapes inside the app's own endpoint is a marked API record
       (solver/endpoint.c), not this row. */
    [SINK_REQUEST] = { "request", SINK_DERIVE_URL,  "request-observed" },
};
#define SINK_CLASS_N ((int)(sizeof SINKS / sizeof SINKS[0]))

/* The delivery probe's token. The context probe answers which state the attacker's bytes land in, and is ASCII
   alphanumeric so it cannot change the parse it measures; this probe answers which bytes arrive at all, so it
   carries `<` and has to be a separate probe. It is this file's and not a class's, because byte provenance has
   no language: one token serves every class and is read at the one point every class's sink reaches
   (filter_survived). */
#define SOLVE_BYTES_LOCATOR "apiclientbytes"

/* A fresh analysis marker into `out`: SOLVE_WITNESS_MARKER_DIGITS uniform decimal digits from the host's
   entropy (getentropy, which emscripten answers from crypto.getRandomValues), the first not zero. Rejection
   sampling keeps each digit uniform: 250 is the largest multiple of ten an octet holds. */
static void witness_marker_mint(char out[SOLVE_WITNESS_MARKER_DIGITS + 1])
{
    int n = 0;

    while (n < SOLVE_WITNESS_MARKER_DIGITS) {
        unsigned char b[32];

        CHECK(getentropy(b, sizeof b) == 0, "the host refused the entropy an analysis marker is minted from");
        for (size_t i = 0; i < sizeof b && n < SOLVE_WITNESS_MARKER_DIGITS; i++)
            if (b[i] < 250 && (n > 0 || b[i] % 10 != 0)) out[n++] = (char)('0' + b[i] % 10);
    }
    out[n] = 0;
}

void solve_set_witness_marker(const char *marker)
{
    CHECK(witness_marker_is(marker), "a witness marker was stated outside its class: fifteen decimal digits, the "
                                     "first not zero");
    memcpy(g_witness_marker, marker, SOLVE_WITNESS_MARKER_DIGITS + 1);
    snprintf(g_witness, sizeof g_witness, "%s%s%s", WITNESS_HEAD, marker, WITNESS_TAIL);
    /* A probe is inert by construction: one carrying the witness would be recorded as a breakout arriving. */
    DCHECK(!strstr(SOLVE_BYTES_LOCATOR, g_witness_marker) && !strstr(SOLVE_HTML_LOCATOR, g_witness_marker) &&
           !strstr(SOLVE_JS_LOCATOR, g_witness_marker) && !strstr(SOLVE_URL_LOCATOR, g_witness_marker),
           "an @S locator carries the witness marker's bytes");
}

/* The marker of the proof the person opened, 0 for none or once it was received. */
static double g_proof_marker;

void solve_watch_proof(const char *marker)
{
    CHECK(witness_marker_is(marker), "a proof to watch for was stated with a marker outside the witness's class");
    g_proof_marker = strtod(marker, NULL);
}

void solve_message_delivered(JSContext *ctx, JSValueConst target, JSValueConst data)
{
    double v;

    if (g_proof_marker == 0 || !JS_IsNumber(data) || !window_proxy_is_top_level(target)) return;
    if (JS_ToFloat64(ctx, &v, data) < 0 || v != g_proof_marker) return;
    DCHECK(!engine_session_forks(), "a proof the person opened was watched for in a solving instance");
    g_proof_marker = 0;
    engine_host_notify(ctx, "proof.ran");
}

/* The probe's index for the K'th declared byte: one character, so the byte after it is read exactly. A digit
   or a lowercase letter, which the token's own alphabet already is. */
static const char BYTES_PROBE_INDEX[] = "0123456789abcdefghijklmnopqrstuvwxyz";
static char bytes_probe_index(size_t k)
{
    DCHECK(k < sizeof BYTES_PROBE_INDEX - 1,
           "a source declared more percent-encoded bytes than the delivery probe can index — each byte is "
           "addressed by ONE index character appended to the token, so a byte past the alphabet would be read "
           "back as another");
    return BYTES_PROBE_INDEX[k];
}

/* Build the delivery probe: `apiclientbytesK` followed by the K'th byte of `encodes`, for each byte, so the
   answer is read per byte instead of aligned through a mangled string. Percent-encoded, dropped,
   entity-escaped and moved all read as "not delivered" (solve_filter.h says why). `encodes` is the source's
   own declaration from concolic.c's registry. Caller frees. */
static char *bytes_probe(const char *encodes) {
    size_t tl = sizeof SOLVE_BYTES_LOCATOR - 1, n, i, o = 0;
    char *s;

    DCHECK(encodes != NULL && *encodes,
           "the @S byte-delivery probe was built for a source that declares no percent-encode set — there is "
           "then no byte whose arrival is in question, and the probe would be a document re-run measuring "
           "nothing");
    n = strlen(encodes);
    s = reclaim_malloc(n * (tl + 2) + 1);
    CHECK(s != NULL, "solve: OOM building the @S byte-delivery probe");
    for (i = 0; i < n; i++) {
        memcpy(s + o, SOLVE_BYTES_LOCATOR, tl); o += tl;
        s[o++] = bytes_probe_index(i);
        s[o++] = encodes[i];
    }
    s[o] = 0;
    return s;
}

/* The context probe a derived class's search opens with: an inert locator injected in place of a breakout, so
   one re-run of the real page shows where the attacker's bytes land after the page's own filters,
   concatenations and re-encodings. It is a candidate flow like any other and counts in `tried`. */
static const char *derive_probe(int derive) {
    switch (derive) {
    case SINK_DERIVE_HTML: return SOLVE_HTML_LOCATOR;
    case SINK_DERIVE_JS:   return SOLVE_JS_LOCATOR;
    case SINK_DERIVE_URL:  return SOLVE_URL_LOCATOR;
    case SINK_DERIVE_NAV:  return SOLVE_NAV_LOCATOR;
    default: break;
    }
    DFAIL("a sink class declared a context derivation this file has no probe for - the probe is the run the "
          "derivation reads its context from, so a derivation without one seeds no candidates at all and the "
          "sink reports as parked forever");
    return NULL;
}

/* CHECK, not DCHECK: every report row is written from this table, so an index it does not have would read past
   its data. */
static const SinkClass *sink_class(int sink) {
    CHECK(sink >= 0 && sink < SINK_CLASS_N,
          "an @S record named a sink class this table does not have — the whole report is written from it");
    return &SINKS[sink];
}
static const char *sink_name(int sink) { return sink_class(sink)->name; }

static int write_site_same(SolveWriteSite a, SolveWriteSite b) { return a.frames == b.frames && a.path == b.path; }

/* Whether two sources are one to the product, two events of one sequence among them: their writes are routes of one search,
   and a finding or a row of one is the other's. */
static int same_source(const char *a, const char *b) {
    return !strcmp(a, b) || !strcmp(concolic_source_identity(a), concolic_source_identity(b));
}

/* Whether `src` is of the sequence `id` names (concolic_source_sequence). */
static int same_sequence(const char *src, const char *id) {
    char *other = concolic_source_sequence(src);
    int same = !strcmp(other, id);

    free(other);
    return same;
}

/* Of two sources of one sequence, whether `src` is no earlier than `other`: of two elements of a list, the one at the
   higher index. */
static int sequence_later(const char *src, const char *other) {
    size_t i = 0;

    while (src[i] && src[i] == other[i]) i++;
    while (i && src[i - 1] >= '0' && src[i - 1] <= '9') i--;
    if (src[i] < '0' || src[i] > '9' || other[i] < '0' || other[i] > '9') return 1;
    return strtoul(src + i, NULL, 10) >= strtoul(other + i, NULL, 10);
}

/* The identity of a search (NOVELTY_SINK) or of its fired finding (NOVELTY_FINDING): the class and the name the
   product knows the source by (concolic_source_identity). `sink_search` and record_sink's store are keyed by the
   injection source, which is finer: each event of one sequence is its own unknown, injected at its own read. So
   one identity can stand for several entries, and each credit site asks identity_held_elsewhere first. */
static NoveltyId sink_identity(NoveltyKind kind, int sink, const char *src) {
    const char *f[2] = { sink_name(sink), concolic_source_identity(src) };
    return novelty_id(kind, f, 2);
}
/* A fired finding's. One whose attack opens a document no run asked for is another finding than the one that states
   none, so a document loaded from that address finds the second new (route_seed_claimed). */
static NoveltyId finding_identity(const Finding *f) {
    const char *k[3] = { sink_name(f->cls), concolic_source_identity(f->source), "not-asked" };
    return novelty_id(NOVELTY_FINDING, k, f->claims ? 3 : 2);
}

/* Whether an entry other than the one at `self` of class `sink` already holds `src`'s identity: an opened search
   when `findings` is 0, a stored finding when it is 1. */
static int identity_held_elsewhere(int findings, int sink, const char *src, const void *self) {
    const char *id = concolic_source_identity(src);
    int n = findings ? g_sinks_n : g_pending_n;
    char *seq = findings ? NULL : concolic_source_sequence(src);
    int held = 0;

    for (int i = 0; !held && i < n; i++) {
        const void *at = findings ? (const void *)&g_sinks[i] : (const void *)&g_pending[i];
        int cls = findings ? g_sinks[i].cls : g_pending[i].sink;
        const char *other = findings ? g_sinks[i].source : g_pending[i].src;

        if (at == self || cls != sink || (!findings && !g_pending[i].opened)) continue;
        held = !strcmp(concolic_source_identity(other), id) ||
               (seq && write_site_same(g_pending[i].at, ((const Cand *)self)->at) && same_sequence(other, seq));
    }
    free(seq);
    return held;
}

/* The class of a candidate flow's marker target (`fire.sink`). The flow holds this table's own name pointer, so the binding is
   identity rather than a string compare, and any other pointer is a candidate this table did not seed. */
static int sink_class_of_name(const char *name) {
    int i;
    for (i = 0; i < SINK_CLASS_N; i++) if (SINKS[i].name == name) return i;
    DFAIL("a candidate flow carried a sink name that is not one of the sink classes' own — the name is this "
          "table's pointer, so a flow holding another was built somewhere that does not go through it (a cold "
          "resume rebinding a parked candidate BY NAME must land back on this table's row)");
    return -1;
}

/* Defined after SINKS so the one entry every session passes through can assert the table. */
void solve_init(JSContext *ctx) {
    char marker[SOLVE_WITNESS_MARKER_DIGITS + 1];

    /* The analysis marker is this instance's own and no other party's: a verify session fires its finding's
       recipe under a marker it minted (solve_recipe_member), so nothing outside the engine needs this one. */
    witness_marker_mint(marker);
    solve_set_witness_marker(marker);
    g_pending = NULL; g_pending_n = g_pending_cap = 0;
    g_cands_seeded = 0;
    g_sinks = NULL; g_sinks_n = g_sinks_cap = 0;
    g_sinks_taken = 0;
    g_seeds_released = 0;
    g_seed_q = NULL; g_seed_n = g_seed_cap = 0;
    g_seed_due = 0;
    g_seed_visits = g_seed_ready = 0;
    /* Every row is whole and gets its breakouts from exactly one source: a class with both would derive and then
       also spray its list, and one with neither is seeded nothing and parks forever. */
    for (int i = 0; i < SINK_CLASS_N; i++) {
        DCHECK(SINKS[i].name && SINKS[i].fires_on,
               "a sink class was declared without its display name or the fire semantics its oracle gives it — "
               "a PoC cannot state how it reproduces without that row being whole");
        DCHECK(SINKS[i].derive >= SINK_DERIVE_HTML && SINKS[i].derive <= SINK_DERIVE_NAV,
               "a sink class declared no context derivation — its breakouts come from the parser that reads its "
               "own output, and a class with none is seeded no candidates");
    }
    /* The two context locators partition their probes, so neither may contain the other: a page that writes one
       source into both an eval sink and a markup sink runs each probe past the other class's sink, and
       candidate_search declines that write by class. */
    DCHECK(!strstr(SOLVE_JS_LOCATOR, SOLVE_HTML_LOCATOR) && !strstr(SOLVE_HTML_LOCATOR, SOLVE_JS_LOCATOR) &&
           !strstr(SOLVE_URL_LOCATOR, SOLVE_HTML_LOCATOR) && !strstr(SOLVE_HTML_LOCATOR, SOLVE_URL_LOCATOR) &&
           !strstr(SOLVE_URL_LOCATOR, SOLVE_JS_LOCATOR)   && !strstr(SOLVE_JS_LOCATOR, SOLVE_URL_LOCATOR),
           "the @S context locators are not distinct — one contains another, so the substring "
           "test that routes a probe's output to its own derivation answers for both");
    /* The delivery locator is a third, distinct from both, so a probe built to carry `<` is never routed into a
       context derivation. */
    DCHECK(!strstr(SOLVE_BYTES_LOCATOR, SOLVE_HTML_LOCATOR) && !strstr(SOLVE_HTML_LOCATOR, SOLVE_BYTES_LOCATOR) &&
           !strstr(SOLVE_BYTES_LOCATOR, SOLVE_JS_LOCATOR)   && !strstr(SOLVE_JS_LOCATOR, SOLVE_BYTES_LOCATOR) &&
           !strstr(SOLVE_BYTES_LOCATOR, SOLVE_URL_LOCATOR)  && !strstr(SOLVE_URL_LOCATOR, SOLVE_BYTES_LOCATOR),
           "the @S byte-delivery locator is not distinct from a context locator — one contains the other, so a "
           "probe built to carry the bytes a source encodes would be routed into a context derivation and the "
           "state it reported would be a state of the probe rather than of the page");
    /* The eval sink's seam. Markup and URL sinks are reached from the host components that perform them; eval and
       the Function constructor are ECMAScript intrinsics, so the engine announces them (JSEvalSinkFunc) and the
       detector is registered here, beside the marker they fire. */
    JS_SetEvalSinkHook(solve_eval_sink);
    (void)ctx;
}

/* The search for (source, class, write, route), or NULL. This is the read half, separate from sink_search because a
   lookup that created an entry would fabricate a search with no breakouts, no path and nothing to seed, which every
   later reader of g_pending would take for a detected sink. */
static Cand *search_at(const char *src, int sink, SolveWriteSite at, int route) {
    for (int i = 0; i < g_pending_n; i++) {
        Cand *e = &g_pending[i];

        if (e->sink == sink && e->route == route && e->at.frames == at.frames && e->at.path == at.path &&
            !strcmp(e->src, src))
            return e;
    }
    return NULL;
}

/* The first search for (source, class), whichever write it is at, or NULL: at `src` itself, which all share their delivery
   root, or at any source that is one with it to the product (same_source). */
static Cand *search_exact(const char *src, int sink) {
    for (int i = 0; i < g_pending_n; i++)
        if (g_pending[i].sink == sink && !strcmp(g_pending[i].src, src)) return &g_pending[i];
    return NULL;
}
static Cand *search_any(const char *src, int sink) {
    for (int i = 0; i < g_pending_n; i++)
        if (g_pending[i].sink == sink && same_source(g_pending[i].src, src)) return &g_pending[i];
    return NULL;
}

/* Find or create the search for (source, class, write, route), saying in `*created` which it did. Creating the slot is not
   opening the search: only detection opens one (add_pending), because a cold resume re-registers a candidate
   of a search an earlier session opened. Named for what it returns, since `pending_entry` is pending.h's
   reply register. */
static Cand *sink_search(const char *src, int sink, SolveWriteSite at, int route, int *created) {
    Cand *e;
    int prev;

    DCHECK(src && created, "a sink was registered as pending with no source, or with nowhere to say whether "
                           "this call is the one that opened its search");
    *created = 0;
    if ((e = search_at(src, sink, at, route)) != NULL) return e;
    e = route ? search_at(src, sink, at, route - 1) : NULL;
    prev = e ? (int)(e - g_pending) + 1 : 0;
    if (g_pending_n >= g_pending_cap) { g_pending_cap = g_pending_cap ? g_pending_cap * 2 : 8; g_pending = realloc(g_pending, (size_t)g_pending_cap * sizeof(Cand)); CHECK(g_pending, "solve: OOM pending"); }
    /* The whole slot at once. `g_pending` is realloc'd and never zeroed, so a new slot holds allocator memory. A
       compound literal assigned wholesale zero-initialises every member it does not name, so an omitted member
       is unspellable rather than audited. Zeroing at the grow instead would turn a missed member into a
       plausible 0 rather than loud garbage, and would still leave the -1 members to name.
       Every latch, ratchet, observation count and size in Cand has blank 0. The members named are those whose
       blank is not 0: `surv_at`/`surv_out` here, and `deliv`, whose blank is all ones and which the
       solve_delivered_all call below writes as part of this birth. A further such member is the one edit that
       must be made here.
       The root is not learned here. The creating callers reach it by their own routes (add_pending off the
       value, solve_resume_candidate off the park record) and state it before the entry is visible. */
    e = &g_pending[g_pending_n++];
    *e = (Cand){
        .src = reclaim_strdup(src),
        .sink = sink,
        .at = at,
        .route = route,
        .prev = prev,
        /* No run has been observed yet: -1 rather than 0, as in FilterObs, because 0 is a real offset. */
        .surv_at = -1, .surv_out = -1,
    };
    CHECK(e->src, "solve: OOM pending");
    /* Everything delivers until something contradicts it, the sound-only direction (solve_filter.h): a search
       told nothing keeps every arm. The root's carrier refusals are knowable without a run, but the root is
       not known here, so cand_learn_root seeds that half. Asserted, because this is the one member the literal
       cannot state: a missing fill is an all-zero table, which refuses every byte, withdraws every candidate at
       both doors and reads as a search whose every payload the root contradicted. */
    solve_delivered_all(&e->deliv);
    DCHECK(solve_delivered_ok(&e->deliv, "<>\"'&"),
           "a freshly opened @S search refused bytes a breakout is made of — the birth above writes every "
           "member of Cand whose blank is 0 and this table's blank is all ONES, so an all-zero table here is a "
           "missing solve_delivered_all rather than a narrowing: it would withdraw every candidate at both "
           "doors and report a search whose every payload the root had contradicted");
    *created = 1;
    return e;
}

/* Add a candidate to a search, deduped by its text: a probe run reaches one sink as often as the page writes
   it, two occurrences can land in one state, and a duplicate would cost a whole re-run of the page that can
   only reproduce a result already had. */
static void push_breakout(Cand *e, const char *payload, int kind) {
    DCHECK(e && payload && *payload, "a breakout was queued onto no sink, or with no bytes in it");
    /* The kind is the pusher's statement and cannot be recovered from the bytes afterwards. The seeder, the
       arrival assert and the report each answer differently for a probe and an escape, so a third value is
       refused. */
    DCHECK(kind == CAND_PROBE || kind == CAND_ESCAPE,
           "a candidate was queued as neither an instrument nor an attack — a probe is inert and is never "
           "withdrawn and never counted as an arrival, an escape is the opposite on all three, and there is no "
           "third thing for this list to hold");
    /* An entry keeps the kind it was first pushed with. The producers that can collide (a derivation, a
       re-derivation under a narrowed table) all push escapes, while a probe is built from this
       file's own locators, which no derivation emits. Asserted, because that argument rests on the locator
       vocabulary and a class added later owns its own. */
    for (int i = 0; i < e->npl; i++)
        if (!strcmp(e->pl[i].bytes, payload)) {
            DCHECK(e->pl[i].kind == kind,
                   "one candidate's bytes have been queued as an instrument by one producer and as an attack "
                   "by another — a probe carries this file's own locator and a derivation constructs from the "
                   "sink's grammar, so identical bytes from both means a class's probe vocabulary has come to "
                   "overlap its escapes and every reader of the kind now answers for whichever pushed first");
            return;
        }
    if (e->npl >= e->plcap) {
        e->plcap = e->plcap ? e->plcap * 2 : 8;
        e->pl = realloc(e->pl, (size_t)e->plcap * sizeof(CandPayload));
        CHECK(e->pl, "solve: OOM recording a breakout for a sink search");
    }
    /* Born whole, for sink_search's reason: `pl` is realloc'd and never zeroed. `surv` has blank 0, so the
       literal names only what this call computes. */
    e->pl[e->npl] = (CandPayload){ .bytes = reclaim_strdup(payload), .kind = kind };
    CHECK(e->pl[e->npl].bytes, "solve: OOM recording a breakout for a sink search");
    e->npl++;
    seeds_file(e);
}

/* How many of this search's candidates are probes, read off their labels: the report's `probes`. */
static int cand_probes(const Cand *e) {
    int n = 0;
    DCHECK(e != NULL, "the probe count was asked of no search");
    for (int i = 0; i < e->npl; i++) if (e->pl[i].kind == CAND_PROBE) n++;
    return n;
}

/* Does this search hold the delivery probe? Read off its entries by the probe's own locator, the partition
   observe_delivery routes on, rather than by restating add_pending's rule for pushing one. It makes
   `deliveryProbed` absent rather than 0 for a search that has no such probe: a source that declares no
   percent-encode set. */
static int bytes_are_delivery_probe(const char *bytes) {
    return !strncmp(bytes, SOLVE_BYTES_LOCATOR, sizeof SOLVE_BYTES_LOCATOR - 1);
}

static int cand_has_delivery_probe(const Cand *e) {
    DCHECK(e != NULL, "the delivery-probe question was asked of no search");
    if (e->resumed_bytes_probe) return 1;
    for (int i = 0; i < e->npl; i++)
        if (e->pl[i].kind == CAND_PROBE && e->pl[i].bytes && bytes_are_delivery_probe(e->pl[i].bytes)) return 1;
    return 0;
}

/* Has this search constructed an escape? Asked of the entries, so it holds whatever order the producers push in. */
static int cand_has_escape(const Cand *e) {
    DCHECK(e != NULL, "the escape question was asked of no search");
    for (int i = 0; i < e->npl; i++) if (e->pl[i].kind == CAND_ESCAPE) return 1;
    return 0;
}

/* Whether `a` and `b` are one candidate's bytes: equal but for the markers in their witnesses' slots, since the
   marker is a slot of the witness's class (a re-fire carries the session's, solve_refire). */
static int bytes_same_but_marker(const char *a, const char *b) {
    const size_t h = sizeof WITNESS_HEAD - 1;

    while (*a && *b) {
        if (!strncmp(a, WITNESS_HEAD, h) && !strncmp(b, WITNESS_HEAD, h) &&
            strspn(a + h, "0123456789") == SOLVE_WITNESS_MARKER_DIGITS &&
            strspn(b + h, "0123456789") == SOLVE_WITNESS_MARKER_DIGITS) {
            a += h + SOLVE_WITNESS_MARKER_DIGITS;
            b += h + SOLVE_WITNESS_MARKER_DIGITS;
            continue;
        }
        if (*a++ != *b++) return 0;
    }
    return *a == *b;
}

/* The kind of these exact bytes in this search's record, or 0 for a breakout it does not hold. The cold tier is the
   one legitimate producer of bytes with no row: a resumed candidate's payload rides the flow rather than this record
   (solve.h, on `payloads` being empty beside a non-zero `tried`). A probe's bytes say themselves that they are one;
   callers read 0 against Flow.cand_resumed, never as "not found". */
static int cand_kind_of(const Cand *e, const char *bytes) {
    DCHECK(e != NULL && bytes != NULL, "a candidate's kind was asked of no search, or about no bytes");
    for (int i = 0; i < e->npl; i++) if (bytes_same_but_marker(e->pl[i].bytes, bytes)) return e->pl[i].kind;
    return bytes_are_delivery_probe(bytes) || !strcmp(bytes, derive_probe(sink_class(e->sink)->derive)) ? CAND_PROBE
                                                                                                        : 0;
}

/* Can this search account for the bytes that just arrived at its sink? breakout_arrived's condition, as one
   side-effect-free call so it can sit inside the DCHECK and cost nothing in a release build (check.h). */
static int cand_arrival_is_attack(const Cand *e, const Flow *f) {
    int kind;
    DCHECK(e != NULL && f != NULL && f->cand_payload != NULL,
           "the arrival question was asked of no search, or of a flow carrying no payload — the caller has "
           "already CHECKed both, so reaching here without them means a second route into this rung");
    kind = cand_kind_of(e, f->cand_payload);
    return kind == CAND_ESCAPE || (kind == 0 && f->cand_resumed);
}

/* The search learns how its attacker bytes arrive, from the value that arrived. One envelope states one
   percent-encode set and one address component, so a second, different root is refused. A derivation over
   several operands unions their roots (concolic.h's derived_root_join) while taking `src` from the first, so
   one injection identity can bring two roots here.
   Named residual: not covered — an injection identity whose value entered through two components; next diff —
   one candidate seeded per declaring member, each carrying its own envelope, and the one that fires emitted
   (the remedy root_declared_row and concolic_deliver also name); absence shows as this assert firing on a
   value composed from two attacker sources. */
static void cand_learn_root(Cand *e, const char *root) {
    DCHECK(e && root, "a sink search was told how its bytes arrive by nothing, or was told nothing");
    if (!e->root) {
        const char *enc = concolic_source_encodes(root);

        e->root = reclaim_strdup(root);
        CHECK(e->root, "solve: OOM recording a sink's delivery root");
        /* The source's transform is known from here: its declared bytes carry no escape until a run shows them
           arriving. */
        if (enc && *enc) solve_delivered_await(&e->deliv, enc);
    }
    else DCHECK(!strcmp(e->root, root),
           "one sink search has been handed two different delivery ROOTS for one injection identity — the root "
           "is a SET a derivation UNIONS rather than replaces, so one injection identity CAN name a value that "
           "entered through two components — and one envelope states one percent-encode set and one address "
           "component, so the report would carry whichever detection "
           "ran last");
}

/* Has this search fired? Derived from the finding store, where a fire is recorded (record_sink), with
   record_sink's own dedup comparison, so the two cannot disagree. Asked of the fire rather than of `reinject`
   or cand_has_escape, both of which a cold-resumed search falsifies: it is born without a path, and its
   payload rides the flow with no row in `pl`. A search a fire settled without a finding (`settled`) is answered 1
   too: it seeds nothing further either. */
static int search_solved(const Cand *e) {
    DCHECK(e != NULL && e->src != NULL,
           "the solved question was asked of no search, or of one with no injection identity — the finding "
           "store is keyed by (class, source) and a search with no source could not be found in it, so the "
           "answer would be a confident `no` about a search that may well have fired");
    for (int i = 0; i < g_sinks_n; i++)
        if (g_sinks[i].cls == e->sink && same_source(g_sinks[i].source, e->src)) return 1;
    return e->settled;
}

/* Whether no fire of `e` can add to what is held: one settled it (`settled`), or its finding relies on nothing. */
static int search_exhausted(const Cand *e) {
    if (e->settled) return 1;
    for (int i = 0; i < g_sinks_n; i++)
        if (g_sinks[i].cls == e->sink && same_source(g_sinks[i].source, e->src)) return g_sinks[i].relies == 0;
    return 0;
}

/* Declared here because the detection's half, above the definitions, asks whether a search still seeds and whether its
   identity is solved. */
static int search_seeds(const Cand *e);
static int search_pending(const Cand *e);
/* The flows of `e` that have not ended: every one born, seeded, resumed or forked, less every exit. */
static long cand_live(const Cand *e) {
    return (long)e->tried + e->forked - e->ends - e->contradicted - e->measured - e->retired;
}
static int solved(int cls, const char *src);

/* One principal's pins, called back by concolic_principal_pins; appended to `user` unless an equal row is
   already there, so a re-detection of one path adds nothing. */
static void sender_pin_row(void *user, const char *src, const ConcolicPrincipalPin *pin, int n) {
    SenderPins *sp = (SenderPins *)user;

    DCHECK(sp != NULL && src != NULL && *src && pin != NULL && n > 0,
           "a principal's pins arrived for no list, with no principal named, or with no pins");
    for (int k = 0; k < n; k++) {
        const ConcolicPrincipalPin *q = &pin[k];
        int dup = 0;
        SenderPin *a;

        for (int i = 0; i < sp->n && !dup; i++) {
            const ConcolicPrincipalPin *h = &sp->row[i].pin;
            dup = !strcmp(sp->row[i].principal, src) && h->kind == q->kind && h->loose == q->loose &&
                  !strcmp(h->tok, q->tok) && (h->subject ? q->subject && !strcmp(h->subject, q->subject)
                                                         : !q->subject);
        }
        if (dup) continue;
        a = realloc(sp->row, (size_t)(sp->n + 1) * sizeof *a);
        CHECK(a, "solve: OOM recording the sender a path reaching a sink demands");
        sp->row = a;
        a[sp->n].principal = reclaim_strdup(src);
        CHECK(a[sp->n].principal, "solve: OOM naming the principal a path pinned");
        concolic_principal_pin_copy(&a[sp->n].pin, q);
        sp->n++;
    }
}

/* Take the running flow's principal pins into `sp`, answering how many rows that added. */
static int sender_pins_learn(SenderPins *sp) {
    int before = sp->n;
    concolic_principal_pins(sender_pin_row, sp);
    return sp->n - before;
}

static void sender_pins_free(SenderPins *sp) {
    for (int i = 0; i < sp->n; i++) {
        free(sp->row[i].principal);
        concolic_principal_pin_release(&sp->row[i].pin);
    }
    free(sp->row);
    sp->row = NULL; sp->n = 0;
}

static void sender_demand_free(SenderDemand *d) {
    for (int i = 0; i < d->n; i++) sender_pins_free(&d->set[i]);
    free(d->set);
    d->set = NULL; d->n = 0;
}

/* Pin `p` spelled as the one string a set is compared and named by. Owned. A subject that is the empty string and an
   absent one are two pins, so the present one carries a prefix. */
static char *sender_pin_spell(const SenderPin *p) {
    char *out = composef("%zu:%s|%d|%d|%zu:%s|%s%s", strlen(p->principal), p->principal, (int)p->pin.kind,
                         (int)p->pin.loose, strlen(p->pin.tok), p->pin.tok, p->pin.subject ? "s" : "n",
                         p->pin.subject ? p->pin.subject : "");

    CHECK(out, "solve: OOM spelling a sender a path pinned");
    return out;
}

static int spelling_order(const void *a, const void *b) {
    return strcmp(*(char *const *)a, *(char *const *)b);
}

/* The spellings of `sp`'s pins, sorted; owned, with spellings_free. */
static char **sender_set_spell(const SenderPins *sp) {
    char **v = reclaim_malloc((size_t)sp->n * sizeof *v);

    CHECK(v, "solve: OOM spelling the senders a path pinned");
    for (int i = 0; i < sp->n; i++) v[i] = sender_pin_spell(&sp->row[i]);
    qsort(v, (size_t)sp->n, sizeof *v, spelling_order);
    return v;
}

static void spellings_free(char **v, int n) {
    for (int i = 0; i < n; i++) free(v[i]);
    free(v);
}

/* Whether every pin of `a` is one of `b`'s, both sorted. */
static int sender_set_within(char **a, int na, char **b, int nb) {
    int i = 0;

    for (int k = 0; k < nb && i < na; k++) i += !strcmp(a[i], b[k]);
    return i == na;
}

/* Take the running flow's pins as one more way to search `e`'s sink: every sender it pinned is needed together. A set
   that contains another asks more for the same sink, so it is not kept beside it. Answers whether the set is new here,
   with its NOVELTY_SENDER identity (the search's class and source, then its pins in order) in `*id`. */
static int sender_demand_learn(Cand *e, NoveltyId *id) {
    SenderDemand *d = &e->snd;
    SenderPins got = { 0 }, *grown;
    char **mine;
    const char **f;
    int kept = 0;

    sender_pins_learn(&got);
    DCHECK(got.n > 0, "a detection behind a pinned principal pinned no sender");
    mine = sender_set_spell(&got);
    for (int i = 0; i < d->n; i++) {
        char **held = sender_set_spell(&d->set[i]);
        const int covers = sender_set_within(held, d->set[i].n, mine, got.n),
                  covered = !covers && sender_set_within(mine, got.n, held, d->set[i].n);

        spellings_free(held, d->set[i].n);
        if (covers) {
            DCHECK(kept == i, "a held set of senders lies between two that contain each other");
            spellings_free(mine, got.n);
            sender_pins_free(&got);
            return 0;
        }
        if (covered) sender_pins_free(&d->set[i]);
        else d->set[kept++] = d->set[i];
    }
    d->n = kept;
    grown = realloc(d->set, (size_t)(d->n + 1) * sizeof *grown);
    CHECK(grown, "solve: OOM recording the senders a path reaching a sink demands");
    d->set = grown;
    d->set[d->n++] = got;
    f = reclaim_malloc((size_t)(got.n + 2) * sizeof *f);
    CHECK(f, "solve: OOM naming the senders a search waits on");
    f[0] = sink_name(e->sink);
    f[1] = e->src;
    for (int i = 0; i < got.n; i++) f[i + 2] = mine[i];
    *id = novelty_id(NOVELTY_SENDER, f, got.n + 2);
    free(f);
    spellings_free(mine, got.n);
    return 1;
}

/* Decide what the path every candidate of this search replays demanded of an attacker's principal: the verdict
   and its evidence, written together while the flow that froze the path exists. */
static void cand_learn_principal_gates(Cand *e) {
    DCHECK(e != NULL, "the demands of a path were decided for no search");
    DCHECK(e->pg_demand == PG_UNEXAMINED,
           "a search's principal demands were decided twice for one route — this runs past the capture's "
           "returns, so a second verdict describes a path this search no longer stands on, exactly as a second "
           "recorded length would");
    /* A pinned principal is stated as PG_UNFORGEABLE with its pins rather than left as an empty set. A pinned
       detection never opens a search (detect_sink), but this capture also has the witness door
       (derive_from_witness, a resumed search's own context probe), which detection never sees. Stating it as
       `none` would offer any sender to a path whose sender must be the pinned one. */
    DCHECK(e->pp.n == 0, "a search's verdict pins were taken before its verdict was decided");
    e->pg_demand = sender_pins_learn(&e->pp) ? PG_UNFORGEABLE : PG_NONE;
}

/* Give back the route search `e` stands on, for cand_learn_path to capture another: its frozen path, its chain of
   drives and everything the capture composed off the flow that froze them. The cursors return to 0, so every
   candidate and verification the search holds is seeded once on the next route; those already seeded keep
   replaying this one, and their fires stay counts. */
static void cand_route_logs_free(Cand *e) {
    for (int i = 0; i < e->op_n; i++) free(e->op_log[i]);
    free(e->op_log);
    free(e->op_at);
    free(e->op_sent);
    e->op_log = NULL;
    e->op_at = NULL;
    e->op_sent = NULL;
    e->op_n = 0;
    journal_release(&e->journal);
    act_replay_path_release(&e->person);
}

static void cand_route_release(Cand *e) {
    DCHECK(e != NULL && e->reinject != NULL, "a route was released from a search that stands on none");
    decide_blob_free(e->reinject);
    e->reinject = NULL;
    e->reinject_len = 0;
    flow_route_drop(e->route_acct); e->route_acct = NULL;
    flow_priced_route_free(e->route_priced); e->route_priced = NULL;
    if (e->cut) { source_cut_drop(e->cut); e->cut = NULL; }
    source_cut_log_free(e->deliv_log); e->deliv_log = NULL;
    cand_route_logs_free(e);
    free(e->chain); free(e->chain_doc); free(e->chain_again);
    e->chain = NULL; e->chain_doc = NULL; e->chain_again = NULL; e->chain_n = 0;
    e->route_on_drive = 0;
    e->origin_none = 0;
    e->worth = (RouteWorth){ 0 };
    e->click_none = 0;
    e->pg_demand = PG_UNEXAMINED;
    sender_pins_free(&e->pp);
    free(e->dl_tmpl); e->dl_tmpl = NULL;
    free(e->url_head); e->url_head = NULL;
    concolic_compose_free(e->around); e->around = NULL;
    /* A composer still out composes for its own world only (cand_composed), never for the next route. */
    delivery_compose_free(e->compose); e->compose = NULL; e->compose_tag = 0;
    for (int k = 0; k < e->ngate; k++) { free(e->gate_src[k]); free(e->gate_val[k]); }
    free(e->gate_src); free(e->gate_val);
    e->gate_src = NULL; e->gate_val = NULL; e->ngate = 0;
    concolic_probe_gone(e->asks);
    input_probe_free(e->asks);
    e->asks = NULL;
    e->asks_settled = e->asks_gated = e->path_probed = 0;
    free(e->serve_method); free(e->serve_url);
    e->serve_method = NULL; e->serve_url = NULL;
    e->seeded = 0; e->seeded_var = 0; e->vf_seeded = 0;
}

/* The drives `f` has called (its chain's called members: each body's locator, its document's handle and its
   `orphan_again`) into owned copies at `*chain`, `*doc` and `*again`, answering their count; all NULL for 0. */
static int chain_take(const Flow *f, uint64_t **chain, uint32_t **doc, unsigned char **again) {
    int called = f ? flow_drives_called(f) : 0;

    *chain = NULL; *doc = NULL; *again = NULL;
    if (called <= 0) return 0;
    *chain = reclaim_malloc((size_t)called * sizeof **chain);
    *doc = reclaim_malloc((size_t)called * sizeof **doc);
    *again = reclaim_malloc((size_t)called * sizeof **again);
    CHECK(*chain && *doc && *again, "solve: OOM freezing a chain of drives");
    memcpy(*again, f->orphan_again, (size_t)called * sizeof **again);
    memcpy(*chain, f->orphan_chain, (size_t)called * sizeof **chain);
    memcpy(*doc, f->orphan_chain_doc, (size_t)called * sizeof **doc);
    return called;
}

/* Take the re-injection path of the flow standing at this search's sink, reached from two doors. One is detection
   (add_pending). The other is this search's own context probe coming back (derive_from_witness), the only door a
   cold-resumed session reaches, since a verifying flow does not detect; without it a resumed search never held a
   path and queue_derived dropped every escape derived from its witness. Either flow demonstrably reached this sink
   with this source, which is the only property a replayed path needs. It cannot re-open a fired search, because
   the guard is the fire itself (search_solved), and it pushes nothing, which keeps solve_resume_candidate's door
   free of seeding.
   It is one capture per route, and a route of more worth (RouteWorth) supersedes one of less, in whichever order the
   scheduler reached the two. */
/* One attacker source's minimal input class on a route (concolic.h's ConcolicInputClass); `src` owned. */
typedef struct RouteInput { char *src; ConcolicInputClass cls; } RouteInput;

static void route_input_add(Cand *e, const char *src, ConcolicInputClass cls) {
    RouteInput *g;

    for (int i = 0; i < e->route_nin; i++)
        if (!strcmp(e->route_in[i].src, src)) {
            if (cls > e->route_in[i].cls) e->route_in[i].cls = cls;
            return;
        }
    g = realloc(e->route_in, (size_t)(e->route_nin + 1) * sizeof *g);
    CHECK(g, "solve: OOM recording a route's input classes");
    e->route_in = g;
    g[e->route_nin].src = reclaim_strdup(src);
    CHECK(g[e->route_nin].src, "solve: OOM recording a route's input classes");
    g[e->route_nin++].cls = cls;
}
static void route_input_visit(void *ud, const char *src, ConcolicInputClass cls) { route_input_add(ud, src, cls); }
/* A declared source of the search's root with a browser delivery, at the class the path holds over it. */
static void route_root_visit(void *ud, const char *p, size_t n) {
    const char *kind = NULL;
    char prefix = 0, *m = reclaim_strndup(p, n);

    CHECK(m, "solve: OOM reading a route's root");
    if (concolic_source_delivery(m, &kind, &prefix)) route_input_add(ud, m, concolic_input_class(m));
    free(m);
}
static int route_input_cmp(const void *x, const void *y) {
    return strcmp(((const RouteInput *)x)->src, ((const RouteInput *)y)->src);
}
static void route_inputs_free(Cand *e) {
    for (int i = 0; i < e->route_nin; i++) free(e->route_in[i].src);
    free(e->route_in);
    e->route_in = NULL;
    e->route_nin = 0;
}
/* The input classes of the running exploring flow, standing at search `e`'s sink with its root unknown, as `e`'s
   route's: the declared sources of the root and every attacker source the path constrained, as endpoint.c reads
   a sighting's. */
static void route_inputs_take(Cand *e) {
    DCHECK(flow_running() && !flow_running()->cand_src,
           "a route's input classes were read in a candidate world, whose delivered sources hold no constraint");
    route_inputs_free(e);
    concolic_root_declared_each(e->root, route_root_visit, e);
    concolic_input_constrained_each(route_input_visit, e);
    if (e->route_nin > 1) qsort(e->route_in, (size_t)e->route_nin, sizeof *e->route_in, route_input_cmp);
    e->route_in_asked = 1;
}

typedef struct { uint64_t serial, src; int cursor, acts; RouteWorth w; } WorthRead;
static WorthRead g_worth_read;
/* What the running path is worth to a search of `src`. */
static RouteWorth route_worth_of(const Flow *f, const char *src) {
    /* The last answer, for a path that writes often between two decisions. */
    WorthRead last = g_worth_read;
    const int cursor = decide_cursor(), acts = act_list_n(f);
    const uint64_t of = hash_mix_text(HASH_SEED, src);

    if (last.serial == f->serial && last.src == of && last.cursor == cursor && last.acts == acts) return last.w;
    last.w = (RouteWorth){ !act_list_drivable(f) ? ROUTE_NO_ACT : f->orphan ? ROUTE_DRIVEN : ROUTE_UNDRIVEN };
    last.w.rests = attack_rests(f, &last.w.inputs);
    last.w.arms = concolic_attacker_arms(src);
    last.serial = f->serial; last.src = of; last.cursor = cursor; last.acts = acts;
    g_worth_read = last;
    return last.w;
}

/* Orders the routes of search `e`'s call path, the ones that rest on least first and then as they came: each one's `prev`. */
static void routes_order(const Cand *e) {
    int before = 0, *at = reclaim_malloc((size_t)g_pending_n * sizeof *at), n = 0;

    CHECK(at, "solve: OOM ordering a search's routes");
    for (int i = 0; i < g_pending_n; i++) {
        const Cand *c = &g_pending[i];
        int k = n;

        if (c->sink != e->sink || c->at.frames != e->at.frames || c->at.path != e->at.path || !same_source(c->src, e->src)) continue;
        for (; k > 0 && route_worth_cmp(c->worth, g_pending[at[k - 1]].worth) < 0; k--) at[k] = at[k - 1];
        at[k] = i;
        n++;
    }
    for (int k = 0; k < n; k++) {
        g_pending[at[k]].prev = before;
        before = at[k] + 1;
    }
    free(at);
}

static void cand_learn_path(Cand *e) {
    const Flow *f = flow_running();
    RouteWorth worth;

    DCHECK(e != NULL, "a re-injection point was taken for no search");
    CHECK(f != NULL, "a re-injection point was taken with no flow standing at the sink — both doors run inside "
                      "the flow that reached it, and the path frozen would be the last flow's");
    if (!e->reinject && search_solved(e)) return;   /* a solved search seeds no further candidates — see record_sink */
    /* A candidate's path rests on less than the one it replays, since what it delivers is decided. */
    if (e->reinject && f->cand_src) return;
    worth = route_worth_of(f, e->src);
    if (e->reinject) {
        if (route_worth_cmp(worth, e->worth) >= 0) return;   /* the route stands */
        cand_route_release(e);
    }
    e->worth = worth;
    e->fired_undelivered = 0;
    routes_order(e);
    e->taken++;
    /* A resumed search's probe may read further writes of its own route, whose contexts its candidates need too. */
    e->end = f->pc.sink_writes;
    if (f->cand_src && f->cand_write.end > e->end) e->end = f->cand_write.end;
    e->route_by = f->serial;
    e->route_work = f->pc.path_work;
    if (f && !f->cand_src && e->root) route_inputs_take(e);
    e->reinject = decide_freeze_path();
    e->path_probed = f->cand_src && f->cand_write.probes;
    if (f->cand_src) flow_running()->cand_write.taken = e->taken;   /* its own path from here */
    DCHECK(e->route_acct == NULL,
           "a search's route account was taken twice for one route — it is taken with the path");
    e->route_acct = flow_route_hold(f);
    DCHECK(e->route_priced == NULL, "a search's route priced decisions were taken twice for one route");
    e->route_priced = flow_priced_freeze(f);
    /* And the snapshot on this path that precedes every read of the source the payload is delivered at: a
       candidate forked off it answers each of those reads with the delivery, and replays the path from there. */
    DCHECK(e->cut == NULL, "a search's cut was taken twice for one route — it is taken with the path");
    {
        const char *base = e->root ? concolic_delivery_base(e->root) : NULL;

        e->cut = base && f ? source_cut_of(f, base) : NULL;
        if (e->cut) source_cut_hold_search(e->cut);
        DCHECK(e->deliv_log == NULL, "a search's delivery log was taken twice for one route");
        e->deliv_log = f ? source_cut_log_freeze(f) : NULL;
        DCHECK(e->op_log == NULL && e->op_at == NULL && e->op_sent == NULL && e->op_n == 0,
               "a search's operation log was taken twice for one route");
        if (f && f->op_log_n) {
            e->op_log = reclaim_calloc((size_t)f->op_log_n, sizeof *e->op_log);
            e->op_at = reclaim_calloc((size_t)f->op_log_n, sizeof *e->op_at);
            e->op_sent = reclaim_calloc((size_t)f->op_log_n, sizeof *e->op_sent);
            CHECK(e->op_log != NULL && e->op_at != NULL && e->op_sent != NULL,
                  "solve: OOM freezing a route's operation log");
            for (e->op_n = 0; e->op_n < f->op_log_n; e->op_n++) {
                e->op_at[e->op_n] = f->op_at[e->op_n];
                e->op_sent[e->op_n] = f->op_sent[e->op_n];
                e->op_log[e->op_n] = reclaim_strdup(f->op_log[e->op_n]);
                CHECK(e->op_log[e->op_n] != NULL, "solve: OOM freezing a route's operation log");
            }
        }
        DCHECK(journal_n(&e->journal, JOURNAL_JOIN) == 0, "a search's journal was taken twice for one route");
        if (f) journal_share_kind(&e->journal, &f->journal, JOURNAL_JOIN);
        if (f) act_replay_path_share(&e->person, &f->person, 0);
    }
    /* And the path's length, taken here where the path exists: it is what `runwayArms` reports, and record_sink
       gives the blob back at the fire, so a length read later would be 0 for the searches that succeeded.
       decide_freeze_path CHECKs its allocation and never returns NULL, so the accessor's own CHECK adds no
       release failure mode. A length of 0 is a legitimate answer, from a flow that decided nothing: the
       `runwayArms:0` reading. */
    {
        long arms = 0;
        DCHECK(e->reinject_len == 0,
               "a search's recorded path length was written twice — the pointer tested above is what makes "
               "this the ONE capture, so a second write means this entry reached the capture holding no path "
               "while a length from an earlier one still stood, and that first value described a path this "
               "search no longer stands on");
        decide_blob_stats(e->reinject, &arms, NULL);
        DCHECK(arms >= 0 && arms <= 0x7fffffff,
               "a frozen decision path reports a length that is not a count of slots — `runwayArms` is read "
               "as whether this search offered its candidates any arm at all, so a negative value or one "
               "truncated by the store would publish that answer on something that is not a length, and 0 is "
               "the reading the whole pair turns on");
        e->reinject_len = (int)arms;
    }
    e->route_on_drive = f && f->orphan;
    DCHECK(e->chain == NULL && e->chain_doc == NULL && e->chain_n == 0,
           "a search's chain of drives was frozen twice for one route — it is taken with the path capture above");
    e->chain_n = chain_take(f, &e->chain, &e->chain_doc, &e->chain_again);
    /* And what that path demanded of an attacker's principal, taken now because the registry name and the
       constraint rows are borrowed from this flow. It runs past the capture's two returns, so a search that
       already holds a path already holds that path's demands. */
    cand_learn_principal_gates(e);
    /* And the messages the path's acts posted, composed while their domains are this flow's. */
    DCHECK(e->dl_tmpl == NULL && e->url_head == NULL && e->around == NULL && e->compose == NULL,
           "a route was captured over what an earlier route composed — cand_route_release gives both back");
    if (f && f->orphan)
        e->dl_tmpl = act_list_message_deliveries(f, e->src, MSG_PAYLOAD_SLOT);
    /* And the other attacker sources the path pinned, which every candidate delivers; and the URL component the
       path's search facets shape and the other bases it filed facets on, captured while the facets are this
       flow's and composed by the route's first candidate (`compose`). */
    if (e->root) {
        int captured;
        ConcolicCompose *head;
        HeadsTaken h = { 0 };

        template_origins(e->dl_tmpl, &h);
        e->around = concolic_compose_around(e->root, e->src, &captured);
        head = captured ? NULL : concolic_compose_head(e->root, e->src);

        concolic_path_gates(e->root, gate_learn, e);
        concolic_path_asks(e->root, ask_take, e);
        concolic_path_heads(e->root, heads_take, &h);
        for (int i = 0; e->asks && i < e->asks->n; i++)
            for (int k = 0; k < e->asks->ask[i].n; k++) {
                InputPiece *p = &e->asks->ask[i].p[k];
                char label[32];

                if (!p->compose) continue;
                snprintf(label, sizeof label, "%c%d:%d", ASK_LABEL, i, k);
                heads_add(&h, label, p->compose, 0);
                p->compose = NULL;
            }
        e->compose = heads_delivery(head, &h);
    }
    seeds_file(e);
    if (e->path_probed) asks_settle(e);
}

/* The strings the detections read, each by its identity, class, call path and display shape, and the route of the
   search that reads it: a string of a shape already searched at its call path has that search's context. Open
   addressing over a power-of-two capacity, `entry` one past the route's index in g_pending; owned, released at solve_free. */
typedef struct { uint64_t key; int entry; } WriteShape;
static WriteShape *g_shapes = NULL;
static size_t g_shapes_n = 0, g_shapes_cap = 0;

static uint64_t write_shape_key(const char *src, int sink, SolveWriteSite at, const char *shape) {
    const char *text[2] = { src, shape };
    uint64_t h = 14695981039346656037ULL;

    h = (h ^ (uint64_t)sink) * 1099511628211ULL;
    h = (h ^ (uint64_t)at.frames) * 1099511628211ULL;
    h = (h ^ at.path) * 1099511628211ULL;
    for (int k = 0; k < 2; k++) {
        for (const unsigned char *p = (const unsigned char *)text[k]; *p; p++) h = (h ^ *p) * 1099511628211ULL;
        h = (h ^ 0x100) * 1099511628211ULL;
    }
    return h;
}

static WriteShape *write_shape_slot(uint64_t key) {
    size_t i = (size_t)key & (g_shapes_cap - 1);

    while (g_shapes[i].entry && g_shapes[i].key != key) i = (i + 1) & (g_shapes_cap - 1);
    return &g_shapes[i];
}

static void write_shapes_grow(void) {
    WriteShape *old = g_shapes;
    size_t cap = g_shapes_cap;

    if (cap && g_shapes_n * 2 < cap) return;
    g_shapes_cap = cap ? cap * 2 : 64;
    g_shapes = reclaim_calloc(g_shapes_cap, sizeof *g_shapes);
    CHECK(g_shapes, "solve: OOM recording a write's shape");
    for (size_t i = 0; i < cap; i++)
        if (old[i].entry) *write_shape_slot(old[i].key) = old[i];
    free(old);
}

/* Whether search `e` has a run to come. */
static int search_running(const Cand *e) { return search_pending(e) || e->compose_tag || cand_live(e) > 0; }

/* The search a detection of `src` at `at` belongs to, whose value spells `shape`: the one that reads that shape at that
   call path already, on a route that rests on nothing the one whose path decided the same over the attackers' sources, or
   else the shape's one route that rests on something, which it supersedes (cand_learn_path); else the last route there while
   it has seeded nothing and the detecting flow is the one that froze it, which then freezes it again here, since a candidate
   passes every earlier write of its route on the way; else the first one no detection opened (a resume made it), or a new one.
   Shapes and decisions are read as the sequence's where `src` is one event of it (concolic_event_normal). A route delivers at
   the event its own path read, so another event's path is no replacement for it: it is one more sighting of a route that is
   worth as much and has a run to come, and a new route otherwise. NULL for such a sighting, and where the identity is solved
   and holds no search there. */
static Cand *detection_search(const char *src, int sink, SolveWriteSite at, const char *shape, int *created) {
    const Flow *f = flow_running();
    Cand *e = NULL, *last = NULL;
    WriteShape *w;
    int route = 0;
    const RouteWorth worth = f ? route_worth_of(f, src) : (RouteWorth){ 0 };
    char *spelling = concolic_event_normal(shape, src);
    const uint64_t spelled = write_shape_key(concolic_source_identity(src), sink, at, spelling ? spelling : shape);
    const uint64_t key = f && worth.rests == 0 ? (spelled ^ worth.arms ^ 0x100) * 1099511628211ULL : spelled;

    free(spelling);
    write_shapes_grow();
    w = write_shape_slot(key);
    if (w->entry) e = &g_pending[w->entry - 1];
    else if (key != spelled && (w = write_shape_slot(spelled))->entry && g_pending[w->entry - 1].worth.rests > 0) {
        e = &g_pending[w->entry - 1];
        w = write_shape_slot(key);
        *w = (WriteShape){ key, (int)(e - g_pending) + 1 };
        g_shapes_n++;
    }
    if (e && !strcmp(e->src, src)) return e;
    if (e && (search_solved(e) || (search_running(e) && route_worth_cmp(worth, e->worth) >= 0))) return NULL;
    e = NULL;
    for (int i = 0; i < g_pending_n && !e; i++) {
        Cand *c = &g_pending[i];

        if (c->sink != sink || !write_site_same(c->at, at) || !same_source(c->src, src)) continue;
        if (c->route >= route) route = c->route + 1;
        if (strcmp(c->src, src)) continue;
        if (c->opened) last = c;
        else e = c;
    }
    if (!e && solved(sink, src)) return last;
    if (!e && last && last->tried == 0 && search_seeds(last) && f && last->route_by == f->serial &&
        route_worth_cmp(worth, last->worth) <= 0) {
        cand_route_release(last);
        e = last;
    }
    if (!e) e = sink_search(src, sink, at, route, created);
    w = write_shape_slot(key);
    if (!w->entry) g_shapes_n++;
    *w = (WriteShape){ key, (int)(e - g_pending) + 1 };
    return e;
}

/* A detected sink opens its search with the probes whose runs its class's derivation reads. Answers the search, NULL
   where the identity is solved and the write holds none. */
static Cand *add_pending(const char *src, const char *root, int sink, SolveWriteSite at, const char *shape) {
    int created = 0;
    Cand *e = detection_search(src, sink, at, shape, &created);
    const SinkClass *sc;

    if (!e) return NULL;
    e->by_recipe = 0;
    /* Before the early returns, because most detections find this entry rather than create it; on a found entry
       this is the equality assert that says both ends of the cold tier agree on how these bytes arrive. */
    cand_learn_root(e, root);
    /* Opening is a property of the search, not of who made the slot. In a resuming session cold_resume runs at
       engine init and creates the slot before any detection, so a `created` test here would leave the search
       with no probe, no vectors and no path, and the report would say `payloads:[]`. An opened search still
       offers this detection's route to the capture, which takes it where it supersedes the frozen one. */
    if (e->opened) { cand_learn_path(e); return e; }
    /* A search that already fired is not opened either. The cold tier can finish a search before this session's
       first detection, when a resumed candidate fires before any exploration flow re-reaches the sink; opening
       it would pay a credit for nothing new, push a probe nobody seeds and then assert a path record_sink has
       taken back. This is not a seen-set: what closes a search is emitted output, the detecting flow runs on,
       and detect_sink has already counted the arrival. */
    if (search_solved(e)) return e;
    /* A detection opening an entry it did not create means the cold tier or a pinned detection made it, which
       leaves one of three numbers: a resumed record raises `tried`, a withdrawn one raises `resumed_withdrawn`,
       and a pinned detection records a sender. Any other entry was made by another door. */
    DCHECK(created || e->tried > 0 || e->resumed_withdrawn > 0 || e->snd.n > 0,
           "a sink search is being opened on an entry this detection did not create and nothing accounts for — "
           "g_pending's other writers are the cold tier's rebuild, which either RESUMES a record (raising "
           "`tried`) or WITHDRAWS one whose delivery table refuses its payload (raising `resumed_withdrawn`), and a "
           "pinned detection, which records a sender (`snd`). An entry with none of the three was put there by "
           "another door and is about to be handed a context probe and a re-injection point on behalf of a "
           "search nobody opened");
    e->opened = 1;
    /* The re-injection path is taken here for every class, at the moment a flow stands at this sink holding the
       value that reached it: a candidate with no path re-forks the document's whole gate tree (2^K flows behind
       K gates) whatever seeded it. It is the detecting flow's path, sound for every candidate for the reason
       given at Cand.reinject. cand_learn_path is the capture; derive_from_witness is its other door. */
    DCHECK(flow_running() != NULL,
           "an attacker source reached a sink with no flow running — a concolic value is minted by a flow and "
           "carried by one, so there is no route to this line from outside the scheduler, and the path about to "
           "be frozen would be whatever chain the previously-switched-in flow left behind");
    /* The flow that made the observation is paid for it. The credit is at the open rather than at the slot's
       creation, because a cold resume creating the slot observes nothing and runs with no flow; it sits below
       the assert so a missing flow aborts instead of silently skipping the payment. A search the product already
       holds, opened by another document or session or at another event of the same sequence (a listener's next
       event), is paid nothing (solver/novelty.h). */
    novelty_credit(NOVELTY_SINK,
                   !identity_held_elsewhere(0, sink, src, e) &&
                       novelty_note(NOVELTY_SINK, sink_identity(NOVELTY_SINK, sink, src)));
    cand_learn_path(e);
    sc = sink_class(sink);
    /* The probes, labelled as probes, so the label rather than the push order carries the fact. */
    push_breakout(e, derive_probe(sc->derive), CAND_PROBE);
    /* And the delivery probe, whose table the derivation reads to choose between spellings of one exit. Skipped
       where the source declares no percent-encode set, such as server-injected page state (`window.__FLAGS`),
       since no byte's arrival is then in question. */
    {
        const char *enc = concolic_source_encodes(root);
        if (enc && *enc) {
            char *bp = bytes_probe(enc);
            push_breakout(e, bp, CAND_PROBE);
            free(bp);
        }
    }
    /* Asked through search_seeds, this file's one spelling of the question. */
    DCHECK(e->npl > 0 && search_seeds(e),
           "a search was opened with no candidate to run or with no path to run it on — the class's probes "
           "are pushed above and this call is the one moment a "
           "flow stands at the sink, so either missing means the search would re-search the document's whole "
           "gate tree for an arm the detection already took. A search record_sink has CLOSED is not a "
           "counterexample and never reaches this line: it is refused at the solved return above, which is "
           "what lets the release that clears this path go on being the closure");
    return e;
}

/* One installed gate as the record states it: the source, the String its read answered on the path, and the
   delivery a reproduction performs for it, in emit_delivery's grammar. */
static void gate_json(void *ud, const char *src, const char *equals) {
    JsonBuf *b = ud;
    const char *kind = NULL, *key;
    char prefix = 0;

    if (!concolic_source_delivery(src, &kind, &prefix)) kind = "state";
    DCHECKF(prefix || strcmp(kind, "state") || concolic_source_precondition(src),
            "the gate `%s` the run delivered is neither an attacker's source nor state", src);
    if (b->n > 1) json_buf_raw(b, ",");
    json_buf_raw(b, "{"); json_buf_key(b, "source"); json_buf_str(b, src);
    json_buf_raw(b, ","); json_buf_key(b, "equals"); json_buf_str(b, equals);
    json_buf_raw(b, ","); json_buf_key(b, "delivery"); json_buf_str(b, kind);
    if (prefix) {
        char p[2] = { prefix, 0 };

        json_buf_raw(b, ","); json_buf_key(b, "deliveryPrefix"); json_buf_str(b, p);
        if ((key = concolic_source_delivery_key(src)) != NULL) {
            json_buf_raw(b, ","); json_buf_key(b, "deliveryKey"); json_buf_str(b, key);
        }
    }
    json_buf_raw(b, "}");
}

/* The running flow's installed gates as a JSON array, owned, NULL for none. */
static char *gates_json(void) {
    JsonBuf b = { 0 };
    char *out;

    if (!concolic_gates_each(NULL, NULL)) return NULL;
    json_buf_raw(&b, "[");
    concolic_gates_each(gate_json, &b);
    json_buf_raw(&b, "]");
    out = json_buf_take(&b);
    CHECK(out != NULL, "solve: OOM stating a fired PoC's gates");
    return out;
}

/* A truth an act of the fired path makes hold (FlowAct's `entail_key`/`entail_arm`), borrowed from the act. */
typedef struct { const char *key; int arm; } FiredEntailed;

static int fired_entailed_cmp(const void *a, const void *b)
{
    return strcmp(((const FiredEntailed *)a)->key, ((const FiredEntailed *)b)->key);
}

/* The truths `f`'s acts make hold, sorted by key, malloc'd (NULL for none), `*n` of them. One question two acts
   answer differently would be a path whose acts contradict each other. */
static FiredEntailed *fired_entailed_of(const Flow *f, int *n)
{
    FiredEntailed *e = NULL;
    int total = 0, at = 0;

    for (int i = 0; i < f->recipe_acts_n; i++) total += f->recipe_acts[i].entail_n;
    *n = total;
    if (!total) return NULL;
    e = malloc((size_t)total * sizeof *e);
    CHECK(e != NULL, "solve: OOM indexing what a fired path's acts entail");
    for (int i = 0; i < f->recipe_acts_n; i++)
        for (int k = 0; k < f->recipe_acts[i].entail_n; k++)
            e[at++] = (FiredEntailed){ f->recipe_acts[i].entail_key[k], f->recipe_acts[i].entail_arm[k] };
    qsort(e, (size_t)total, sizeof *e, fired_entailed_cmp);
    for (int i = 1; i < total; i++)
        DCHECKF(strcmp(e[i - 1].key, e[i].key) || e[i - 1].arm == e[i].arm,
                "two acts of one path make the question %s take both arms", e[i].key);
    return e;
}

/* One decided truth of the fired path as a forced arm of its recipe: a question it forked at (a slot of its
   vector, looked up in `asked`) that no example answered, over a subject no delivered source roots, which no act of
   the path makes hold (`entailed`, sorted by key): the recipe states that act, whose replay re-derives the truth. */
typedef struct { Recipe *r; DecideAsked *asked; const FiredEntailed *entailed; int nentailed; } FiredAnswers;
static void fired_answer(const char *key, int truth, int seen, void *ud)
{
    const FiredAnswers *fa = ud;
    const FiredEntailed want = { key, truth }, *e;
    uint32_t roots;

    if (seen || !decide_asked_in(fa->asked, key, &roots) ||
        concolic_root_sig_delivered(roots) != CONCOLIC_ROOT_SIG_NONE)
        return;
    e = fa->nentailed ? bsearch(&want, fa->entailed, (size_t)fa->nentailed, sizeof *e, fired_entailed_cmp) : NULL;
    if (e && e->arm == truth) return;
    recipe_add_answer(fa->r, key, truth);
}

/* One environment value the fired path read, as its recipe's `E` entry. */
static void fired_env(const char *api, uint32_t call, const char *value, void *ud)
{
    recipe_add_env(ud, api, call, value);
}

/* The entries of `r` the running candidate world `f` states of itself: its payload, its further deliveries, the
   drives it called, the acts performed on it, the forced arms it took, the replies it consumed and the environment
   values it read. */
static void recipe_of_world(JSContext *ctx, const Flow *f, Recipe *r)
{
    uint64_t *chain;
    uint32_t *doc;
    unsigned char *again;
    int called, *at = NULL;

    recipe_pieced_of(&r->payload, f->cand_payload);
    for (int i = 0; i < f->cand_dn; i++) recipe_add_delivery(r, f->cand_dsrc[i], f->cand_dval[i]);
    called = chain_take(f, &chain, &doc, &again);
    for (int i = 0; i < called; i++) recipe_add_drive(r, chain[i], world_doc_seed_path(doc[i]), again[i]);
    free(chain); free(doc); free(again);
    {
        int nentailed;
        FiredEntailed *entailed = fired_entailed_of(f, &nentailed);
        FiredAnswers fa = { r, decide_running_asked_index(), entailed, nentailed };

        concolic_truths_each(fired_answer, &fa);
        decide_asked_free(fa.asked);
        free(entailed);
    }
    DCHECK(r->nreply == 0, "a world's replies were appended to a recipe that already holds some");
    trail_replies(ctx, f, r, &at);
    recipe_acts_of(f, r, r->nreply, at);
    free(at);
    env_record_each_read(fired_env, r);
}

char *solve_record_recipe(JSContext *ctx, const char *head, char *const *gsrc, char *const *gval, int ngate,
                          size_t *len, char digest[65])
{
    const Flow *f = flow_running();
    Recipe *r = recipe_new();
    char *text;

    CHECK(f != NULL && f->cand_src != NULL && f->cand_payload != NULL,
          "a record's recipe was taken with no candidate flow switched in");
    r->sink = reclaim_strdup(SOLVE_RECIPE_RECORD);
    r->src = reclaim_strdup(f->cand_src);
    r->root = reclaim_strdup(f->cand_src);
    r->chain = concolic_source_chain(f->cand_src, gsrc, ngate);
    r->head = head ? reclaim_strdup(head) : NULL;
    CHECK(r->sink && r->src && r->root && (!head || r->head), "solve: OOM composing a record's recipe");
    for (int i = 0; i < ngate; i++) recipe_add_gate(r, gsrc[i], gval[i]);
    recipe_of_world(ctx, f, r);
    text = recipe_write(r, len);
    recipe_digest_hex(text, *len, digest);
    recipe_free(r);
    return text;
}

/* The running flow's recipe (solver/recipe.h), which just fired search `e`'s finding `fd`: the inputs a re-fire
   executes, into `fd`'s recipe, its length, its digest and the marker its witness fired under, empty for the
   request class, whose fire is the request leaving for the attacker's host and whose breakout carries no witness.
   Its re-fire needs no slot either: the re-fire's record is the member's (refire_of), and live verify attributes
   the request to its session by the document it delivered (offscreen-brain.js _probeRequestHits). */
static void fired_recipe(JSContext *ctx, const Cand *e, Finding *fd)
{
    const Flow *f = flow_running();
    Recipe *r = recipe_new();
    CandWitness w;

    CHECK(f != NULL && f->cand_payload != NULL, "a fire's recipe was taken with no candidate flow switched in");
    if (cand_witness(f, w)) {
        memcpy(fd->marker, witness_marker_of(w), SOLVE_WITNESS_MARKER_DIGITS);
        fd->marker[SOLVE_WITNESS_MARKER_DIGITS] = 0;
    } else {
        DCHECKF(e->sink == SINK_REQUEST, "a %s fire's recipe was taken from a candidate carrying no witness — that "
                "class's fire is the witness running", sink_name(e->sink));
        fd->marker[0] = 0;
    }
    r->sink = reclaim_strdup(sink_name(e->sink));
    r->src = reclaim_strdup(f->cand_src);
    r->root = reclaim_strdup(e->root);
    r->chain = concolic_source_chain(e->root, f->cand_gsrc, f->cand_gn);
    r->head = f->cand_head ? reclaim_strdup(f->cand_head) : NULL;
    CHECK(r->sink && r->src && r->root && (!f->cand_head || r->head), "solve: OOM composing a fired recipe");
    r->lead = f->cand_lead;
    if (f->cand_write.frames) recipe_set_write(r, f->cand_write.frames, f->cand_write.path, f->cand_write.end);
    /* The gates the fired candidate delivered, which its search may have outgrown since its seed. */
    for (int i = 0; i < f->cand_gn; i++) recipe_add_gate(r, f->cand_gsrc[i], f->cand_gval[i]);
    for (int i = 0; i < f->cand_con; i++) recipe_add_cosource(r, f->cand_co[i]);
    if (f->cand_serve_url)
        recipe_add_serve(r, f->cand_serve_method, f->cand_serve_url, f->cand_serve_src);
    recipe_of_world(ctx, f, r);
    fd->recipe = recipe_write(r, &fd->recipe_len);
    recipe_digest_hex(fd->recipe, fd->recipe_len, fd->digest);
    recipe_free(r);
}

/* The facts of leaving request `req` a request finding states, copied; NULL strings where the allocator refused,
   which record_sink's store check refuses. The park placed both enums before the request left
   (solver/engine.c's pending_park_request) and declined an address with no bytes. */
static RequestLeft request_left_of(const FetchRequest *req) {
    DCHECK(req->destination != NULL && req->credentials != FETCH_CREDENTIALS_UNPLACED &&
               (req->address == FETCH_ADDRESS_CONCRETE || req->address == FETCH_ADDRESS_EXAMPLE),
           "a request left the engine with no destination, no credentials mode, or an address that is not bytes");
    return (RequestLeft){ .method = reclaim_strdup(req->method), .url = reclaim_strdup(req->url),
                          .destination = reclaim_strdup(req->destination), .credentials = req->credentials,
                          .address = req->address };
}

/* A finding's minimal input class per attacker source: its search's route's classes, with the root's declared
   sources raised to `domain`, since the payload a fire needs there is bytes of a string domain. Owned, sorted by
   source as the route's are, `*n` of them. */
typedef struct { RouteInput *in; int n; } FindingInputs;

static void finding_root_visit(void *ud, const char *p, size_t len) {
    FindingInputs *fi = ud;

    for (int i = 0; i < fi->n; i++)
        if (strlen(fi->in[i].src) == len && !memcmp(fi->in[i].src, p, len) && fi->in[i].cls < CONCOLIC_INPUT_DOMAIN)
            fi->in[i].cls = CONCOLIC_INPUT_DOMAIN;
}

static RouteInput *finding_inputs_of(const Cand *twin, int *n) {
    FindingInputs fi = { twin->route_nin ? reclaim_malloc((size_t)twin->route_nin * sizeof *fi.in) : NULL,
                         twin->route_nin };

    DCHECK(twin->route_in_asked, "a search fired whose route no exploring flow read the input classes of");
    CHECK(!fi.n || fi.in, "solve: OOM copying a finding's input classes");
    for (int i = 0; i < fi.n; i++) {
        fi.in[i].src = reclaim_strdup(twin->route_in[i].src);
        CHECK(fi.in[i].src, "solve: OOM copying a finding's input classes");
        fi.in[i].cls = twin->route_in[i].cls;
    }
    concolic_root_declared_each(twin->root, finding_root_visit, &fi);
    *n = fi.n;
    return fi.in;
}

/* Gives back search `e`'s re-injection point: the blob pins the frozen segment and every segment below it, and a
   solved search seeds nothing further. Clearing it is what closes the search, since search_seeds reads this NULL; the
   probe's other arms keep arriving after a fire and would otherwise be seeded again. */
static void search_close(Cand *e) {
    seeds_moved();
    if (e->reinject) {
        decide_blob_free(e->reinject); e->reinject = NULL;
        flow_route_drop(e->route_acct); e->route_acct = NULL;
        flow_priced_route_free(e->route_priced); e->route_priced = NULL;
    }
    if (e->cut) { source_cut_drop(e->cut); e->cut = NULL; }
    source_cut_log_free(e->deliv_log); e->deliv_log = NULL;
    cand_route_logs_free(e);
    free(e->chain); free(e->chain_doc); free(e->chain_again);
    e->chain = NULL; e->chain_doc = NULL; e->chain_again = NULL; e->chain_n = 0;
    e->route_on_drive = 0;
}

/* Closes every search of `e`'s identity, whichever write it is at, and takes the fitness of their live candidates, since
   nothing they reach adds to what is held; solve_flow_begin retires any this walk cannot see (a member rebuilt from a
   park record later).
   Named residual. Not covered: a candidate of a search whose finding the product held before this session fired it
   (another document or session) keeps its fitness until its own fire. Next diff builds: the same retirement asked of
   the product's finding identities when a search opens. Absence shows as: a document whose candidates rank on escaped
   rungs for a search `_novelty` reports as an unpaid finding. */
static void search_settled(Cand *e) {
    Flow *m;

    for (int i = 0; i < g_pending_n; i++)
        if (g_pending[i].sink == e->sink && same_source(g_pending[i].src, e->src)) {
            g_pending[i].settled |= e->settled;
            search_close(&g_pending[i]);
        }
    for (int i = 0; (m = flow_at(i)) != NULL; i++)
        if (m->cand_src && m->fire.kind == FIRE_SINK && same_source(m->cand_src, e->src) &&
            sink_class_of_name(fire_target_sink(&m->fire)) == e->sink)
            flow_retire_fitness(m);
}

static void finding_free(Finding *f) {
    free(f->source); free(f->root); free(f->poc); free(f->acts);
    free(f->gates); free(f->attack);
    free(f->recipe);
    free(f->left.method); free(f->left.url); free(f->left.destination);
    for (int k = 0; k < f->nin; k++) free(f->in[k].src);
    free(f->in);
}

/* How many things the running world's fire relies on beside what no run asked the server: the acts it performed and the
   sources delivered beside the root. The zone counts a stated finding by the same rule (finding_row.rs's relies_on). */
static int world_relies_on(void) {
    return act_list_n(flow_running()) + concolic_gates_each(NULL, NULL);
}

/* `fd`'s recipe with one act left out, for each act and each drive it states, each queued as a member that performs the
   others: one that fires proves the act was not needed (record_sink). An activation is no act of the envelope's own: it
   follows from the act that caused it. What the person did is left out a gesture at a time (person_gesture.h), and once
   whole, since most of it had no part in a fire. */
static int g_leaner_n;
static Recipe *finding_recipe(const Finding *fd) {
    const char *why = NULL;
    Recipe *r = recipe_read(fd->recipe, fd->recipe_len, &why);

    CHECKF(r != NULL, "solve: a fired recipe this engine wrote does not read back: %s", why);
    return r;
}

/* How many acts of `r` from act `i` on are one step: a gesture's for the person's, else one. */
static int recipe_step_len(const Recipe *r, int i) {
    GestureKind g = GESTURE_NONE;
    int n = 1;

    if (strcmp(r->act[i].by, "person")) return 1;
    (void)person_gesture_extends(&g, r->act[i].kind, false);
    while (i + n < r->nact && !strcmp(r->act[i + n].by, "person") &&
           person_gesture_extends(&g, r->act[i + n].kind, !strcmp(r->act[i + n].target, r->act[i + n - 1].target)))
        n++;
    return n;
}

static void finding_leaner(const Finding *fd) {
    Recipe *whole = finding_recipe(fd);
    int persons = 0;

    for (int i = 0; i < whole->nact; i++) persons += !strcmp(whole->act[i].by, "person");
    /* The last round leaves out all the person did. */
    for (int k = 0, step = 1; k < whole->ndrive + whole->nact + (persons > 0); k += step) {
        const int act = k - whole->ndrive, all = act == whole->nact;
        const unsigned long long low = 100000000000000ull;   /* the least marker of the witness class */
        char marker[SOLVE_WITNESS_MARKER_DIGITS + 1], digest[65], *text;
        const char *why = NULL;
        Recipe *r;
        size_t len;
        int asked = 0;

        step = act >= 0 && !all ? recipe_step_len(whole, act) : 1;
        if (act >= 0 && !all && !strcmp(whole->act[act].kind, "activation")) continue;
        r = finding_recipe(fd);
        if (act < 0) recipe_drop_drive(r, k);
        else if (all) { for (int i = r->nact - 1; i >= 0; i--) if (!strcmp(r->act[i].by, "person")) recipe_drop_act(r, i); }
        else for (int i = act + step - 1; i >= act; i--) recipe_drop_act(r, i);
        text = recipe_write(r, &len);
        recipe_free(r);
        recipe_digest_hex(text, len, digest);
        for (int i = 0; !asked && i < g_refires_n; i++)
            asked = g_refires[i].leaner && !strcmp(g_refires[i].digest, digest);
        if (!asked) {
            int queued;

            snprintf(marker, sizeof marker, "%llu",
                     low + (strtoull(g_witness_marker, NULL, 10) - low + (unsigned long long)++g_leaner_n) % (9 * low));
            queued = solve_recipe_member(text, len, marker, &why);
            DCHECKF(queued, "a finding's recipe with one act left out was refused: %s", why);
            if (queued) g_refires[g_refires_n - 1].leaner = 1;
        }
        free(text);
    }
    recipe_free(whole);
}

/* The running candidate world's fire, a proof of (`cls`, `source`). A finding is one record, the proof that relies on
   the fewest things: the first is stored and closes its search, and a later one takes its place where it relies on
   strictly less. */
static void record_sink(JSContext *ctx, int cls, const char *source, const char *poc, char *acts, int under_act) {
    /* A finding is a pending search that solved, so the two lists are one list in two states: the parked emit
       subtracts findings by (class, source), and a finding with no pending twin would report as both fired and
       parked. The twin also supplies the delivery root, because at the marker the value that carried the bytes
       is long since concrete. Both checks are CHECK because both pointers are dereferenced below in release. */
    Cand *twin = flow_search(flow_running());
    CHECK(twin != NULL, "an @S finding was recorded for a sink that was never detected as pending");
    /* The lead the PoC states is the one the firing flow delivered (solve_flow_begin), fixed at its seed. */
    CHECK(flow_running() != NULL, "an @S finding was recorded with no flow switched in");
    /* A proof rests on what its delivery carries and on observations. */
    DCHECKF(concolic_path_proposals(NULL, NULL, NULL) == 0,
            "an @S finding on %s is recorded on a path that read %d attacker source(s) as an example this engine "
            "proposed and the PoC does not deliver — fire_observed must refuse the fire or verify it again with "
            "that source delivered", source, concolic_path_proposals(NULL, NULL, NULL));
    if (g_first_fire_work < 0) g_first_fire_work = engine_work_retired();
    /* Both doors into g_pending state the root (detection off the value, a cold resume off the park record), so
       a NULL here names a third door. */
    CHECK(twin->root != NULL,
           "the search behind a fire-verified @S PoC never learned how its bytes arrive — the finding is the "
           "strongest thing this half of the tool emits, and without the root §S(d)'s reproduction envelope "
           "reports it as an exploit no navigation reaches");
    /* A finding's bytes enter at an attacker source with a browser delivery, one per world: at the root's declared
       source read, which every read of that source answered. An attacker source the path pinned beside the root was
       delivered as a gate (fire_observed), and state the world put in place makes the fire no finding (fire_forced).
       A value the page itself stored from a declared source is that source's, read back after the act of opening
       the page again (attack.h states what is not covered). */
    {
        const char *kind = NULL;
        char prefix = 0;

        DCHECKF(concolic_source_delivery(twin->root, &kind, &prefix) && concolic_candidate_at_root(twin->root),
                "an @S finding is recorded for `%s`, which no component declared as an attacker source with a browser "
                "delivery (concolic_declare_source), or its bytes entered somewhere other than that source's read",
                twin->root);
    }
    sink_class(cls);   /* the row exists before anything is stored against it */
    DCHECK((cls == SINK_REQUEST) == (g_request_left != NULL),
           "a request finding was recorded without the request its fire observed leaving, or another class's "
           "finding with one — request_parked_at holds it across the one fire_observed it calls");
    DCHECK(!under_act || acts != NULL, "a fire verified under an engine drive was stored with no act stated — "
                                       "js_x9 refuses a drive with no user act before it records");
    int held = -1;
    const int relies = world_relies_on();
    for (int i = 0; held < 0 && i < g_sinks_n; i++)
        if (g_sinks[i].cls == cls && same_source(g_sinks[i].source, source)) held = i;
    if (held >= 0 && relies >= g_sinks[held].relies) { free(acts); return; }
    if (g_sinks_n >= g_sinks_cap) { g_sinks_cap = g_sinks_cap ? g_sinks_cap * 2 : 8; g_sinks = realloc(g_sinks, (size_t)g_sinks_cap * sizeof(Finding)); CHECK(g_sinks, "solve: OOM @S store"); }
    Finding fresh, *f = &fresh;
    int nin = 0;
    char *claimed = NULL;
    RouteInput *in = finding_inputs_of(twin, &nin);
    /* Born whole, for sink_search's reason: `g_sinks` is realloc'd and never zeroed. Every blank here is 0 or
       NULL, so the literal names only what is computed. */
    *f = (Finding){
        .cls = cls,
        .search = (int)(twin - g_pending),
        .source = reclaim_strdup(source ? source : "?"),
        .poc = concolic_candidate_poc(twin->root, poc, flow_running()->cand_head, flow_running()->cand_lead),   /* markup, head, lead */
        .root = reclaim_strdup(twin->root),
        .acts = acts,
        .under_act = under_act,
        .gates = gates_json(),
        .attack = attack_json(ctx, flow_running(), &claimed),
        .left = cls == SINK_REQUEST ? request_left_of(g_request_left) : (RequestLeft){ 0 },
        .in = in,
        .nin = nin,
    };
    f->claims = claimed != NULL;
    f->relies = relies + f->claims;
    if (held >= 0 && f->relies >= g_sinks[held].relies) {
        free(claimed);
        finding_free(f);
        return;
    }
    if (claimed) {
        char id[NOVELTY_ID_TEXT];

        novelty_id_spell(id, sizeof id, NOVELTY_FINDING, finding_identity(f));
        route_seed_claimed(ctx, claimed, id);
    }
    free(claimed);
    fired_recipe(ctx, twin, f);
    /* A half-stored finding is a corrupt one, not a lost one: `solved` strcmps the source, and solve_json_array
       writes the PoC and the root straight into the report. */
    CHECK(f->source && f->poc && f->root && f->attack &&
              (cls != SINK_REQUEST || (f->left.method && f->left.url && f->left.destination)),
          "solve: OOM storing a fire-verified @S PoC — the finding is the proof, and a half-stored one corrupts "
          "every later read of the report rather than losing it. The delivery ROOT is part of that proof: §S(d) "
          "requires every emitted PoC to carry its reproduction envelope, and a finding that lost its root "
          "reports as one no navigation reaches");
    if (held >= 0) {
        fresh.first = g_sinks[held].first;
        finding_free(&g_sinks[held]);
        g_sinks[held] = fresh;
        seeds_moved();
        if (g_sinks_taken > held) g_sinks_taken = held;
        finding_leaner(&g_sinks[held]);
        return;
    }
    f = &g_sinks[g_sinks_n++];
    *f = fresh;
    seeds_moved();
    finding_leaner(f);
    /* The flow that proved the exploit is paid for it, as add_pending pays the detection. A candidate flow
       records no endpoints (endpoint_suppress), so without this its reward would rest on the optimism term. A
       finding the product already holds is paid nothing (solver/novelty.h). */
    f->first = !identity_held_elsewhere(1, cls, f->source, f);
    novelty_credit(NOVELTY_FINDING,
                   f->first && novelty_note(NOVELTY_FINDING, finding_identity(f)));
    /* The fire closes every search of the identity, whichever write it is at. */
    search_settled(twin);
}

/* A detection whose path pinned a principal (see detect_sink): the search learns the root the way add_pending
   does, so both doors agree on how these bytes arrive, and records the sender. It seeds nothing and freezes no
   path. The flow is paid when the demand is new against the product (solver/novelty.h's NOVELTY_SENDER), since a
   new sender demand is new output. One credit per detection that learned rows. The identity's senders are one list,
   on its first search, since nothing at the write is run for them. */
static Cand *park_on_sender(const char *src, const char *root, int sink, SolveWriteSite at) {
    int created = 0;
    NoveltyId id;
    Cand *e = search_any(src, sink);

    if (!e) e = sink_search(src, sink, at, 0, &created);

    if (!strcmp(e->src, src)) cand_learn_root(e, root);   /* another event of the sequence has its own */
    if (sender_demand_learn(e, &id)) novelty_credit(NOVELTY_SENDER, novelty_note(NOVELTY_SENDER, id));
    DCHECK(e->snd.n > 0, "a detection behind a pinned principal recorded no sender for its search");
    return e;
}

/* The searches one detection opens. Ordinarily one, at the value's injection identity with its root. But a
   derivation takes its first operand's identity, so a value whose first operand is an environment unknown (a
   random value, a browser fact) joined with a declared source carries an identity no party writes: a candidate
   injected there lands nowhere. When the identity belongs to no member of the root that declares a source and
   some member does, each declaring member is searched at its own identity with itself as the root, so each
   search states its own envelope. `pinned`: the path pinned a principal, so the detection parks on a sender.
   `shape` is the value's display shape. */
typedef struct { const char *src, *root, *shape; int owns, cls, pinned; char *owner; SolveWriteSite at; } DetectIds;

static void detect_id_owned(void *ud, const char *p, size_t n) {
    DetectIds *d = ud;
    if (concolic_src_within(d->src, p, n)) {
        d->owns = 1;
        if (!d->owner) { d->owner = strndup(p, n); CHECK(d->owner, "solve: OOM naming a value's own member"); }
    }
}

SolveWriteSite solve_write_site_here(JSContext *ctx) {
    SolveWriteSite w = { 0, 0 };

    w.frames = JS_RunningCallPathHash(ctx, &w.path);
    return w;
}

SolveWriteSite solve_write_site_of(JSContext *ctx, const lxb_dom_element_t *el, const char *attr) {
    SolveWriteSite w = solve_write_site_here(ctx);
    char *name;

    if (w.frames) return w;
    name = el ? element_creation_name(el) : NULL;
    w.frames = 1;
    w.path = UINT64_C(0xcbf29ce484222325);
    for (const char *s = attr; *s; s++) w.path = (w.path ^ (unsigned char)*s) * UINT64_C(0x100000001b3);
    for (const char *s = name; s && *s; s++) w.path = (w.path ^ (unsigned char)*s) * UINT64_C(0x100000001b3);
    free(name);
    return w;
}

/* One co-source of search `ud`, learned unless it holds that base already. */
static void cosource_learn(void *ud, const char *src) {
    Cand *e = ud;
    char **grown;

    for (int i = 0; i < e->nco; i++)
        if (!strcmp(e->co_src[i], src)) return;
    grown = realloc(e->co_src, (size_t)(e->nco + 1) * sizeof *grown);
    CHECK(grown, "solve: OOM learning a search's co-source");
    e->co_src = grown;
    e->co_src[e->nco] = reclaim_strdup(src);
    CHECK(e->co_src[e->nco], "solve: OOM learning a search's co-source");
    e->nco++;
}

/* Whether a detection of `src` at `at` is another sighting of a search over an earlier element of the list a String was split
   into (concolic_source_sequence): a page's loop over the cookies hands each element to one sink. It is one while that search
   has a run to come or has fired; once it is over with nothing fired, a later element opens the next. An earlier one opens its
   own, since a value that holds it alone is the shortest that gets there. */
static int element_sighted(const char *src, int sink, SolveWriteSite at) {
    char *id = concolic_source_sequence(src);
    int sighting = 0;

    for (int i = 0; !sighting && i < g_sinks_n; i++) {
        const SolveWriteSite w = g_pending[g_sinks[i].search].at;

        sighting = g_sinks[i].cls == sink && write_site_same(w, at) && !same_source(g_sinks[i].source, src) &&
                   same_sequence(g_sinks[i].source, id);
    }
    for (int i = 0; !sighting && i < g_pending_n; i++) {
        const Cand *e = &g_pending[i];

        if (e->sink != sink || !e->opened || !write_site_same(e->at, at) || same_source(e->src, src) ||
            !same_sequence(e->src, id) || !sequence_later(src, e->src))
            continue;
        sighting = search_running(e);
    }
    free(id);
    return sighting;
}

/* `d` is the value that reached the sink; `root` the member this search is delivered through. */
static void detect_open(const char *src, const char *root, const DetectIds *d) {
    Cand *e;

    if (!d->pinned && !search_any(src, d->cls) && element_sighted(src, d->cls, d->at)) return;
    e = d->pinned ? park_on_sender(src, root, d->cls, d->at) : add_pending(src, root, d->cls, d->at, d->shape);

    if (e) concolic_root_cobases(d->root, root, cosource_learn, e);
}

static void detect_open_member(void *ud, const char *p, size_t n) {
    DetectIds *d = ud;
    char *m = strndup(p, n);

    CHECK(m, "solve: OOM naming a declared member's search");
    detect_open(m, m, d);
    free(m);
}

/* A value whose identity is one declared source's, joined with another (`new URL(u, location.href)`, whose
   base joins the query and fragment sources), is searched at its own identity with that member as its root:
   its candidate is delivered through that member alone and the other member's bytes stay the observed ones,
   and a value whose root is one source is that source's however its derivation spells it,
   so a member that cannot reach the sink's context (the base's fragment, which §4.4 drops) opens nothing. */
static void detect_open_searches(const char *src, const char *root, const char *shape, int cls, int pinned,
                                 SolveWriteSite at) {
    DetectIds d = { src, root, shape, 0, cls, pinned, NULL, at };
    int declared = concolic_root_declared_each(root, detect_id_owned, &d);

    DCHECKF(declared > 0, "a search was opened over `%s`, whose root `%s` declares no source — detect_sink "
            "declines such an arrival, since no candidate can be delivered where it is read", src, root);
    if (concolic_root_lone(root) || (d.owns && concolic_root_declared_sources(root) < 2)) detect_open(src, root, &d);
    else if (d.owns) detect_open(src, d.owner, &d);
    else concolic_root_declared_each(root, detect_open_member, &d);
    free(d.owner);
}

/* Detection: the tail the three sink classes share, and the last point at which the value that carried the
   attacker's bytes exists. The search is keyed by the value's injection identity, derived ones included,
   because that is where a substitution has to land; how the bytes arrived is asked with the value's root,
   which every concolic carries (concolic_alloc asserts provenance and root together). */
static void detect_sink(JSContext *ctx, JSValueConst arg, int cls, SolveWriteSite at) {
    const char *shape, *src, *root;

    /* The arrival census is counted here, where the three classes converge, and the concolic test with it, so a
       new class cannot forget either. An empty @S surface means one of four things that take opposite actions:
       no attacker source was read (counted where concolic.h mints one), no sink ran, sinks ran on the page's
       own strings, or tainted input arrived behind an unforgeable check and its search waits on a sender,
       which is a positive result. The counts are exploration-only because every caller returns inside its own
       is_verifying() branch first, so a candidate's own bytes coming back are never counted as the page
       delivering taint.
       The one rule that is not every class's is asserted here rather than asked: ECMAScript §19.2.1.1
       PerformEval ( source, strictCaller, direct ) step 2 makes a concrete non-string offered to eval a call
       that compiles nothing. solve_eval_sink declines it; markup and URL sinks run ToString, so an object with
       a toString is a real vector there and must not be declined. */
    DCHECK(cls != SINK_EVAL || JS_IsString(arg) || concolic_is(arg),
           "a JS-context arrival was recorded for a value ECMAScript §19.2.1.1 PerformEval step 2 hands back "
           "unevaluated — no program is compiled and there is no §12 lexical state for a breakout to escape "
           "from, so this would raise `reached` for a call that is not a code-execution sink at all");
    /* A witness verification re-runs the document to see one request, not to search: a sink it reaches with
       another source's taint is reached by the ordinary flows too, and a search opened here would freeze a path
       whose substituted source no seeded candidate carries. Declined before the census, which counts
       exploration. */
    { const Flow *f = flow_running(); if (f && f->fire.kind == FIRE_REQUEST) return; }
    METRIC_ADD(sink_reached, 1);
    if (!concolic_is(arg)) return;
    METRIC_ADD(sink_tainted, 1);

    shape = concolic_shape_c(arg);
    src   = concolic_src_c(arg);
    root  = concolic_root_c(arg);

    DCHECK(root != NULL,
           "an attacker value reached a sink carrying no delivery ROOT — the reproduction envelope is built "
           "from it, and without one this finding would state that nothing carries these bytes to the victim");
    /* An @S search is over a value another party sets: an attacker source with a browser delivery, or a
       precondition a finding is labelled with, an observed one (a reply's bytes) included. A root that declares
       neither (an environment unknown such as Math.random, a driven body's argument) has no delivery, so no
       candidate can be put where the page reads it and no fire over it is a PoC (record_sink refuses one).
       Counted, so the census still says such a value arrived. */
    if (!concolic_root_delivered_any(root) && concolic_source_precondition(root) == NULL) {
        METRIC_ADD(sink_undeclared, 1);
        return;
    }
    /* Who must be standing here, asked while the flow that arrived still exists. A path that pinned a principal
       is real: the page reaches this sink when a document at the pinned origin posts, and an attacker gets
       there through a gadget at that origin. The search records that sender and is not opened on this path,
       because its candidates replay one frozen path and a sibling flow reaching the sink with no such demand
       must be able to be that path. Counted, because it is a decision rather than an absence. */
    if (concolic_principal_pins(NULL, NULL)) {
        METRIC_ADD(sink_needs_sender, 1);
        detect_open_searches(src ? src : (shape ? shape : "?"), root, shape ? shape : "?", cls, 1, at);
        return;
    }
    detect_open_searches(src ? src : (shape ? shape : "?"), root, shape ? shape : "?", cls, 0, at);
}

/* Does this search still seed? The re-injection path is the answer: a search holds one from the moment a flow
   standing at its sink gives it one (cand_learn_path, at detection or when its own context probe returns)
   until record_sink closes it at the fire. A cold-resumed search acquires a path the same way, so it seeds,
   derives and reports like one detection opened, except that a search the cold tier already solved is never
   opened (add_pending). Not a seen-set: what closes a search is a fire-verified PoC for this exact (source,
   sink), which record_sink would not store twice, so what is declined is a re-run whose only possible result
   is that discard. */
static int search_seeds(const Cand *e) {
    DCHECK(e != NULL, "the seeding question was asked of no search");
    return e->reinject != NULL;
}

/* The derivation's callback for each escape it constructs from a context witness: the escape joins this sink's
   search and the next drain seeds it. The witness is the string the page's own code built around the probe's
   inert locator, with its concatenations, filters and re-encodings all run, so each escape is that state's
   real exit transition. */
static void queue_derived(void *user, const char *breakout) {
    Cand *e = (Cand *)user;

    /* A closed search takes no more breakouts: the probe's other arms keep arriving here after a fire. */
    if (!search_seeds(e)) return;

    /* The capture is not here: cand_learn_path takes the path one call above the derivation, so a search that
       receives a breakout already holds one. This is the two-sided half of the delivery constraint: the
       derivation is handed this search's table and constructs within it, so an escape carrying a refused byte
       is a derivation that ignored the constraint. Deliverability is asked again where it can have changed
       under a queued spelling, because the table is measured and narrows later: at seeding
       (solve_seed_candidates withdraws) and at arrival (breakout_arrived withholds the credit). */
    DCHECK(solve_delivered_ok(&e->deliv, breakout),
           "a derived @S breakout carries a byte this search has OBSERVED does not reach its sink — the "
           "derivation is given the same table and emits nothing outside it, so this escape was constructed "
           "past the constraint and would spend a document re-run to arrive transformed");
    push_breakout(e, breakout, CAND_ESCAPE);
}

/* The emit of a derivation asked only whether an escape exists: it queues nothing. */
static void drop_derived(void *user, const char *breakout) {
    DCHECK(user != NULL && breakout != NULL && *breakout, "a counted derivation emitted no escape");
}

/* Keep the string a context probe's run handed this sink, so the derivation can be re-run on it. Deduped by
   text: the same template rendered twice gives the same witness. */
static void learn_witness(Cand *e, const char *out) {
    DCHECK(e != NULL && out != NULL && *out,
           "a sink search was handed a context witness with no bytes in it — the witness is what a state is "
           "read off, and an empty one would derive a context for a write that never happened");
    /* A witness is produced by one of this search's candidate flows reaching the sink, and solve_flow_begin
       counts a turn at every switch-in of one, so `turns` is already nonzero; otherwise `reached:0,turns:0`
       would read as never scheduled for a search whose probe has run the whole document. */
    DCHECK(e->turns > 0,
           "a sink search learned a context witness while the scheduler has given it no turn — the witness is "
           "produced by one of this search's own candidate flows reaching the sink and solve_flow_begin counts "
           "a turn at every switch-in of one, so `turns` is not counting the flow that produced this and the "
           "parked record's scheduling half is reporting about a different quantity than it names");
    /* The witness is credited on byte provenance at this search's own write: the string holds the running
       candidate's own substituted bytes, that candidate is this search's, and candidate_write admitted the
       write as one a detection of this search stood at. */
    {
        const Flow *f = flow_running();
        DCHECK(f && f->cand_src && f->cand_payload && !strcmp(f->cand_src, e->src) &&
                   concolic_candidate_delivered() && strstr(out, f->cand_payload),
               "a sink search is crediting a context witness whose string does not carry the running "
               "candidate's own substituted bytes, or whose candidate is another search's — a parse context "
               "is learned only from a write the search's own probe reached, so this one would derive escapes "
               "for bytes some other source or the page itself wrote");
    }
    for (int i = 0; i < e->nwit; i++) if (!strcmp(e->wit[i], out)) return;
    if (e->nwit >= e->witcap) {
        e->witcap = e->witcap ? e->witcap * 2 : 4;
        e->wit = realloc(e->wit, (size_t)e->witcap * sizeof(char *));
        CHECK(e->wit, "solve: OOM recording a sink search's context witness");
    }
    e->wit[e->nwit] = reclaim_strdup(out);
    CHECK(e->wit[e->nwit], "solve: OOM recording a sink search's context witness");
    e->nwit++;
}

/* The other contexts this search's delivered value reaches (solver/solve_joint.h): the witnesses of every
   script-context search over the same delivery root. The array is owned by the caller; the strings are the
   searches'. */
static const char **joint_witnesses(const Cand *e, int *n) {
    const char **w = NULL;
    int cap = 0;

    *n = 0;
    for (int i = 0; i < g_pending_n; i++) {
        const Cand *s = &g_pending[i];

        if (s == e || !s->root || !e->root || strcmp(s->root, e->root) != 0) continue;
        if (sink_class(s->sink)->derive != SINK_DERIVE_JS) continue;
        for (int k = 0; k < s->nwit; k++) {
            if (*n == cap) {
                cap = cap ? cap * 2 : 4;
                w = realloc(w, (size_t)cap * sizeof *w);
                CHECK(w, "solve: OOM gathering a search's joint contexts");
            }
            w[(*n)++] = s->wit[k];
        }
    }
    return w;
}

/* Derive this search's breakouts from its witnesses: ECMAScript §12 for the eval sink, §13.2.5 for the markup
   one, each read by the parser that owns the sink's language, under the search's delivery table. There are
   three callers: the context probe arriving, a delivery observation narrowing the table, and a script context
   of the same root arriving (derive_joint_siblings); the last two re-derive from the stored witnesses. That is the near-miss mutation performed by re-derivation, so every escape is
   still the state's own exit and nothing is invented; what comes back joins the search (push_breakout
   dedups) and the next drain seeds it, and a table that yields no new spelling pushes nothing. The
   derivations' return counts are read: an escape constructed but not held by the search afterwards was
   dropped, and the report would state `probes == payloads`. A markup search derives under the joint
   contexts of its root (joint_witnesses). */
static void derive_breakouts(Cand *e) {
    int derive, built = 0, njs = 0;
    const char **js;
    SolveJoint joint;

    derive = sink_class(e->sink)->derive;
    /* The routed classes are named rather than reached by an `else`, so in a release build a class with no
       routed parser constructs nothing instead of handing HTML-tokenizer bytes to the JS derivation. The DFAIL
       is dev-only because SINKS is a static of this build whose columns solve_init asserts at startup. */
    if (derive != SINK_DERIVE_HTML && derive != SINK_DERIVE_JS && derive != SINK_DERIVE_URL &&
        derive != SINK_DERIVE_NAV)
        DFAIL("a sink class stored a context witness and declares no derivation to read it with — a class "
              "whose breakouts are written down never stores one, so this is a class whose derivation column "
              "was set without a parser being routed for it");
    /* Named residual. Not covered: a script or request search's own breakouts are not checked against the
       other script contexts of their root. Next diff builds: solve_js and solve_url taking the joint as
       solve_html does. Absence shows as: a parked eval or request search whose candidate runs end in another
       eval's SyntaxError before reaching its sink. */
    e->nav_why = NULL;
    js = derive == SINK_DERIVE_HTML ? joint_witnesses(e, &njs) : NULL;
    joint.js = js;
    joint.njs = njs;
    g_solver_parses++;
    for (int i = 0; i < e->nwit; i++) {
        if      (derive == SINK_DERIVE_HTML) built += solve_html_breakouts(e->wit[i], &e->deliv, &joint, queue_derived, e);
        else if (derive == SINK_DERIVE_JS)   built += solve_js_breakouts(e->wit[i], &e->deliv, queue_derived, e);
        else if (derive == SINK_DERIVE_URL)  built += solve_url_breakouts(e->wit[i], &e->deliv, queue_derived, e);
        else if (derive == SINK_DERIVE_NAV)
            built += solve_url_nav_breakouts(e->wit[i], &e->deliv, queue_derived, e, &e->nav_why);
    }
    if (built) e->nav_why = NULL;
    /* Why nothing was built, where the delivery is what refuses it: the same witnesses under a table where every
       byte arrives. Asked only once every declared byte is measured, since an awaiting byte is not a refusal. */
    e->enc_why = NULL;
    if (built == 0 && derive != SINK_DERIVE_NAV && !solve_delivered_awaiting(&e->deliv)) {
        SolveDelivered all;
        int open = 0;

        solve_delivered_all(&all);
        for (int i = 0; i < e->nwit && open == 0; i++) {
            if      (derive == SINK_DERIVE_HTML) open += solve_html_breakouts(e->wit[i], &all, &joint, drop_derived, e);
            else if (derive == SINK_DERIVE_JS)   open += solve_js_breakouts(e->wit[i], &all, drop_derived, e);
            else if (derive == SINK_DERIVE_URL)  open += solve_url_breakouts(e->wit[i], &all, drop_derived, e);
        }
        if (open > 0) e->enc_why = "source-encodes";
    }
    g_solver_parses--;
    free(js);
    DCHECK(built == 0 || cand_has_escape(e) || search_solved(e) || !search_seeds(e),
           "a derivation constructed an escape that this search does not hold — the constructed count and the "
           "search's own payload list are the two ends of one hand-off, so a search left holding nothing but "
           "its probes after a derivation that built something has DROPPED it, and the report would state "
           "`probes == payloads` — which a reader takes as the positive statement that this source can carry no "
           "exit from the state its bytes landed in. The third term is the ONE drop this is not: a search "
           "closed by a fire seeds nothing further by design, and a RESUMED one that fired holds no row in "
           "`pl` to show for it, so the list is a proxy for closure that answers `no` about a solved search "
           "and the fire is the fact. A search that gave its route back holds none until a detection gives it one");
}


/* A script context's witness constrains every markup search over the same root, so each one already holding a
   path re-derives with it. A sibling without a path derives when its own probe arrives. */
static void derive_joint_siblings(const Cand *e) {
    for (int i = 0; i < g_pending_n; i++) {
        Cand *s = &g_pending[i];

        if (s == e || !s->root || !e->root || strcmp(s->root, e->root) != 0) continue;
        if (sink_class(s->sink)->derive != SINK_DERIVE_HTML || s->nwit == 0 || !search_seeds(s)) continue;
        derive_breakouts(s);
    }
}

static void derive_from_witness(Cand *e) {
    DCHECK(e != NULL && e->nwit > 0,
           "a derivation was asked to run on a search that holds no witness — the witness is the string the "
           "context probe's own run handed this sink, so without one there is no observation to read a state "
           "off and the re-derivation would be a static shape of the expression");
    /* The second door onto the capture (cand_learn_path): a witness means one of this search's candidate flows
       reached this sink with this source. For a search this session detected it changes nothing unless its route
       supersedes the frozen one; for a resumed one it is the only capture, without which queue_derived would drop
       every escape built below. Taken before the derivation, because the hand-off asserted below needs it. */
    cand_learn_path(e);
    derive_breakouts(e);
    if (sink_class(e->sink)->derive == SINK_DERIVE_JS) derive_joint_siblings(e);
}

/* Which of the bytes the source's component percent-encodes reached the sink: the character-provenance
   observation, taken off the delivery probe's run. The probe wrote `apiclientbytesK` in front of the K'th
   declared byte, so the character after that token in the string a real re-execution handed a real sink is
   that byte or it is not. Percent-encoded, dropped and entity-escaped all read as "did not arrive", since a
   re-encoded byte cannot break a sink out of its context (solve_filter.h). A token that did not arrive says
   nothing about its byte, which keeps awaiting. A change re-runs the derivation on the witnesses: a byte shown
   arriving opens the escapes it spells, one shown not arriving narrows. Withdrawing entries a narrowing
   contradicts is not done here: which entries those are is a pure function of `pl` and the table, so the two
   sites that would spend on one (solve_seed_candidates, breakout_arrived) recompute it. */
static void observe_delivery(Cand *e, const char *out) {
    const char *enc;
    size_t tl = sizeof SOLVE_BYTES_LOCATOR - 1, n, i;
    char tok[sizeof SOLVE_BYTES_LOCATOR + 1];
    int changed = 0;

    DCHECK(e != NULL && out != NULL, "a byte-delivery observation was taken for no search, or off no string");
    enc = concolic_source_encodes(e->root);
    DCHECK(enc != NULL && *enc,
           "a delivery probe reached a sink for a search whose source declares no percent-encode set — the "
           "probe is BUILT out of that set (add_pending), so a search running one without a declaration was "
           "seeded a payload nothing in this file constructs");
    /* Counted before any token is looked for, which separates this observation's absence from its zero:
       reaching here is the probe's bytes turning up in a sink's string (the caller partitioned on its locator),
       and a run that finds no token is the loudest result this instrument has. */
    e->deliv_runs++;
    n = strlen(enc);
    memcpy(tok, SOLVE_BYTES_LOCATOR, tl);
    for (i = 0; i < n; i++) {
        unsigned char b = (unsigned char)enc[i];
        const char *p;

        tok[tl] = bytes_probe_index(i); tok[tl + 1] = 0;
        if (!(p = strstr(out, tok))) continue;          /* this token never arrived: says nothing about the byte */
        /* The probe's own token got here, so the character after it is an observation of that byte. */
        e->deliv_seen = 1;
        changed |= solve_delivered_observe(&e->deliv, (char)b, (unsigned char)p[tl + 1] == b);
    }
    if (changed && e->nwit > 0) derive_from_witness(e);
}

/* What a breakout that arrived in `code` shows of a quote it begins with: a backslash the page wrote before it. The page's
   own backslash before the hole is no such one, since a breakout that begins after it pays the escape it opened. */
static void observe_escape(Cand *e, const char *code, const char *own)
{
    const char *pl = flow_running()->cand_payload, *w = strstr(pl, own);
    const size_t head = w ? (size_t)(w - pl) : 0;

    if (!head || (pl[0] != '\'' && pl[0] != '"' && pl[0] != '`')) return;
    for (const char *m = code; (m = strstr(m, own)) != NULL; m += strlen(own)) {
        if ((size_t)(m - code) <= head || memcmp(m - head, pl, head) || m[-(ptrdiff_t)head - 1] != '\\') continue;
        if (solve_delivered_escape(&e->deliv, pl[0]) && e->nwit > 0) derive_from_witness(e);
        return;
    }
}

/* A breakout of this search just arrived at its own sink. This is the one place `reached` moves, so the classes
   cannot come to disagree about what it counts. */
static void breakout_arrived(Cand *e) {
    /* The bytes that arrived are the running flow's own substitution, from the same flow candidate_search
       resolved `e` from, so they are asked of that flow. CHECK because it is dereferenced below. */
    Flow *f = flow_running();

    DCHECK(e != NULL, "a breakout arrived at no search — the caller resolved one before reading the bytes");
    CHECK(f != NULL && f->cand_payload != NULL,
          "solve: a breakout arrived at a sink with no candidate substitution on the running flow — nothing but "
          "a candidate run injects a marker, and the rung below is paid on whether THIS search still holds "
          "these exact bytes as viable, so an arrival with no payload cannot be told from one it withdrew");
    /* Could this search have produced these bytes? Asked of the entry's label, not of the list's shape:
         CAND_ESCAPE  this search built or stated these bytes as an attack, in either order its producers push;
         0            this session's record has no row for them, which only a cold-resumed candidate may cause,
                      and Flow.cand_resumed states it;
         CAND_PROBE   one of the search's own probes, which carries no marker, so the partition that routed
                      this arrival has broken and a measurement is about to be paid an arrival rung (and, at
                      the URL class, a fire). */
    DCHECK(cand_arrival_is_attack(e, f),
           "a sink recorded a BREAKOUT arriving whose bytes are not an attack of this search — they are "
           "either one of its own inert PROBES, which carries no marker and cannot fire, so the partition "
           "that routed this arrival has broken and a measurement is about to be paid an arrival rung; or "
           "they are bytes this session's record does not hold and the flow carrying them was not rebuilt "
           "from a park record, which means a candidate was assembled outside both of the search's doors "
           "(solve_seed_candidates and solve_resume_candidate) and nothing knows what it is running");
    /* The witness is a strong partition, not a proof: a page's own string can hold its bytes, so the
       substitution must have entered the program. */
    DCHECK(concolic_candidate_delivered(),
           "an @S breakout was recorded as ARRIVING for a flow whose payload has not entered the program — "
           "the marker these bytes were found by is the page's own, so the ladder is about to advance a "
           "candidate for a string it never produced");
    /* And this file's own record of that event: a second door into the substitution shows up here as an arrival
       standing over `substituted:0`. */
    DCHECK(e->substituted > 0,
           "an @S breakout arrived at its own sink for a search that has never recorded a substitution — the "
           "bytes got here, so they entered the program, and concolic_deliver reports every entry to "
           "solve_observe_substitution; the parked card would state that these runs never reached their own "
           "source read");
    /* The arrival rung, written to the comparator only while this search's own measurement leaves these bytes
       able to arrive (flow_observe_rung, so every candidate that reaches the sink outranks those of its search
       that have not). A spelling the table has since contradicted is refused it, because the rung is a distance
       to firing; this prunes a contradicted arm and is no bound, since the table narrows only on a positive
       observation. The report counts every arrival. */
    if (solve_delivered_ok(&e->deliv, f->cand_payload)) flow_observe_rung(f, FLOW_RUNG_ARRIVED);
    e->reached++;
}

/* The filter-survived rung, the one sink rung with no language: asked of every string a write candidate_write
   admitted receives during a candidate run, because the question is how much of the payload is still alive at
   this search's own sink. Below it, FLOW_RUNG_DELIVERED is observed at the source read (concolic.c), so rung 0 is
   bytes that never entered the program, a delivered flow at `cand_surv == 0` is bytes that survived to no
   sink, and a nonzero fraction is this measurement. The search-level pair is the report's ratchet over the
   best observation. CHECKs, because the pointers are dereferenced below. Answers the surviving run, 0 where none
   of the candidate's bytes is in the string. */
/* A candidate of `e` reached the search's own write with its first `units` code units gone and everything after
   them present: a derivation of the page's removes that many units of the delivered value before the write.
   Every candidate seeded from here delivers that many filler units before its payload (concolic_set_candidate),
   so the derivation removes the filler; the seeding cursor returns to 0, as at a route's release, so each
   payload runs behind the lead. The removal is measured off a real run and the lead is decided by the next:
   one that changes nothing leaves the search where it stood. One measurement per search, so a derivation that
   removes by content rather than by position costs one re-seed.
   Named residual. Not covered: a search rebuilt from a park record, which begins with no lead, so candidates
   seeded from it after a resume deliver without one until a run measures it again (a resumed candidate delivers
   the lead its 'c' record carries). Next diff builds: the search's lead on its park record. Absence shows as: a
   resumed search whose `survivedAt` is above 0 while the session that parked it had fired or arrived whole. */
static void search_learn_lead(Cand *e, int units) {
    DCHECK(units > 0, "a lead of no units was learned — the caller measured a head the page removed");
    if (e->lead_tried) return;
    e->lead_tried = 1;
    e->lead = units;
    e->seeded = 0;
    seeds_file(e);
}

static void observe_runway(Cand *e, const Flow *f);

/* Whether candidate `f` stands at the last write its route reads, or past it. */
static int cand_at_end(const Flow *f) { return f->pc.sink_writes >= f->cand_write.end; }

static int filter_survived(const char *out) {
    Flow *f = flow_running();
    FilterObs o;
    Cand *e;

    CHECK(f != NULL && f->cand_src != NULL && f->cand_payload != NULL && f->fire.kind == FIRE_SINK,
          "solve: a string reached a code-execution sink inside a candidate run while the running flow holds "
          "no substitution — this rung measures the sink's output against the bytes THIS flow injected, so a "
          "flow with none is not a candidate at all, and all three are dereferenced immediately below");
    e = flow_search(f);
    CHECK(e != NULL,
          "solve: a candidate flow's bytes reached a sink for a search this session has no entry for — the "
          "candidate exists only because detection opened one and a cold-resumed one re-registers before it "
          "runs an opcode, so an absent entry is a search dropped under a live flow");
    /* The measurement's own precondition, asserted where it is made and not only where it is routed: without it
       a new route into a sink could measure the page's own strings, and a nonzero fraction of a real payload in
       a page string is indistinguishable from an observation. This asks the component (are the bytes in this
       replay's program now); flow_observe_survival asserts the flow's monotone ladder rung. A restarted
       candidate makes them differ, so neither duplicates the other. */
    DCHECK(concolic_candidate_delivered(),
           "an @S survival fraction is about to be measured for a flow whose payload has not entered the "
           "program — the run this is about to find is the PAGE'S own bytes coinciding with the candidate's, "
           "so the flow's fitness, the search's ratchet and the report's surviving-byte count would all be "
           "readings of text the attacker never supplied. The sink entry that reached here did not ask "
           "concolic_candidate_delivered");

    /* Counted before the observation is made, which separates its absence from its zero: everything below is a
       best-so-far and a zero run writes nothing, so without this a search that watched four hundred sink writes
       carrying none of its bytes reads like one that never saw a sink. A report counter, not a credit or a
       rung. Every substitution is performed in concolic_deliver and reported to solve_observe_substitution, so
       a sink observation over `substituted:0` is an unreported door into the substitution. */
    e->sink_strings++;
    DCHECK(e->substituted > 0,
           "an @S candidate's bytes reached a code-execution sink for a search that has never recorded a "
           "substitution — every delivery runs through concolic_deliver and is reported to "
           "solve_observe_substitution, so this is a second door into the substitution that does not report "
           "one, and the parked card is about to state that these runs never reached their own source read");

    /* The delivery probe is read here, at the same point, because it observes which of the running flow's own
       bytes reach this search's sink. Its token is the partition; nothing else carries it. */
    if (bytes_are_delivery_probe(f->cand_payload))
        observe_delivery(e, out);

    solve_filter_survival(out, f->cand_payload, &o);
    DCHECK(o.len > 0, "a candidate flow carries an empty payload — see solve_filter.c's own assert");
    /* A probe's ladder ends at the last write of its route its bytes reach: the measurement it carries is taken there, and no rung
       above it (arrival, escape, the fire) is one an inert probe can stand on. Its arms run on at no fitness, so
       they never outrank a breakout of the same search at the same code site. The runway it walked is read
       first, since the retirement zeroes the fraction the record reports. */
    if (o.run > 0 && cand_at_end(f) && cand_kind_of(e, f->cand_payload) == CAND_PROBE) {
        observe_runway(e, f);
        flow_retire_fitness(f);
    }
    /* The fitness, written on this flow before the search-level ratchet, as a reading. Taken unconditionally,
       above the zero return and the improvement test: a run that ties the search's best is no news to the report
       and all the news to the comparator. */
    flow_observe_survival(f, (double)o.run / (double)o.len);
    if (o.run > 0 && f->cand_write.taken == e->taken && cand_kind_of(e, f->cand_payload) == CAND_PROBE) asks_settle(e);
    if (o.run == 0) return o.run;                  /* none of this candidate is in this string: an observation of 0 */
    if (o.at > 0 && o.at + o.run == o.len) search_learn_lead(e, o.at);   /* its head went, its tail arrived */
    /* Which candidate this is, recorded before the ratchet erases the distinction. No row (idx < 0) is a
       cold-resumed candidate whose payload rides the flow rather than `pl`; the search-level pair still records
       it. Bytes this session also holds are one row for both, keyed by payload, as push_breakout dedups. */
    {
        int idx = -1;
        for (int i = 0; i < e->npl && idx < 0; i++)
            if (bytes_same_but_marker(e->pl[i].bytes, f->cand_payload)) idx = i;
        if (idx >= 0) {
            DCHECK(o.len == (int)strlen(e->pl[idx].bytes),
                   "a candidate's payload matched its search's record by text and disagrees with it by length — "
                   "the two are the same bytes by construction, so the per-candidate survival column is about "
                   "to be scaled by a denominator that is not this candidate's");
            if (o.run > e->pl[idx].surv) e->pl[idx].surv = o.run;
        }
    }
    /* Cross-multiplied so the comparison is exact rather than a float one, and so the zero state — no
       observation yet, held as 0/0 — is the one case that falls through rather than comparing against itself. */
    if (e->surv_len != 0 && (long)o.run * e->surv_len <= (long)e->surv_run * o.len) return o.run;
    DCHECK((double)o.run / (double)o.len > (e->surv_len ? (double)e->surv_run / (double)e->surv_len : 0.0),
           "the filter-survival ratchet is about to record a run that does not improve on its best — the "
           "comparison one line up is the whole of the ratchet");
    e->surv_run = o.run; e->surv_len = o.len;
    /* The offsets of the run just recorded, in the same branch, because length and position are one observation
       (solve_filter_survival reports them together). solve_filter.c checks them against this observation's
       strings; this asserts that the four numbers the search now holds agree, which the report and the mutation
       that reads which segment died depend on. */
    e->surv_at = o.at; e->surv_out = o.out_at;
    DCHECK(e->surv_at >= 0 && e->surv_out >= 0 && e->surv_at + e->surv_run <= e->surv_len,
           "the @S survival ratchet recorded a surviving segment that does not fit inside the candidate it "
           "measured, or recorded a run with no position — the offset is into the candidate and the run is a "
           "substring of it by construction, so a segment running past its own end names bytes of some other "
           "string, and the mutation these offsets exist to aim would be aimed at them");
    return o.run;
}

/* The context-escaped rung. Between arriving (`reached`) and firing (the marker calls, which only re-execution
   decides) is whether the bytes are out of the state they were written into. Each class answers from its own
   language without re-deriving: the eval sink asks the §12 scan that built the escape whether the marker
   begins an input element; the markup sink reads the marker out of an auto-firing handler in the real parse
   (HTML §8.1.1 Introduction lists "event handler content attributes" among the mechanisms that "cause
   author-provided executable code to run"); the URL sink asks whether the delivered address is still a
   javascript: URL. The comparator is written once per flow, as in breakout_arrived. The delivery table is asked
   here too; since it only narrows, a spelling deliverable here was deliverable at its arrival, which keeps
   flow_observe_rung's ordering assert true. */
static void escape_reached(Cand *e) {
    /* The running flow, for breakout_arrived's reason; CHECK because it is dereferenced below. */
    Flow *f = flow_running();

    DCHECK(e != NULL, "a context escape was recorded against no search — the caller resolved one to record the "
                      "arrival that must precede it");
    CHECK(f != NULL && f->cand_payload != NULL,
          "solve: a context escape was observed at a sink with no candidate substitution on the running flow — "
          "nothing but a candidate run injects a marker, so an escape with no payload behind it is a fact about "
          "bytes this flow did not write and the rung below would be given to whoever happens to be running");
    DCHECK(e->reached > 0,
           "a breakout was observed in an EXECUTABLE position at a sink its own bytes have not been recorded "
           "as ARRIVING at — every escape site runs downstream of breakout_arrived on the same string, so an "
           "escape with no arrival behind it means the two are being asked about different strings");
    /* breakout_arrived's gate, one rung up; the report counter `escaped` also counts contradicted spellings. */
    if (solve_delivered_ok(&e->deliv, f->cand_payload)) flow_observe_rung(f, FLOW_RUNG_ESCAPED);
    e->escaped++;
}

/* The search the running candidate belongs to, asked by both halves of a verifying run (the probe that derives
   and the breakout that fires), so the assertions about the candidate machinery are stated once. NULL means
   this sink is another class's, a partition rather than a swallowed condition: one source can feed two
   classes (a page writes `location.hash` into an eval sink and then into a markup sink), so an eval
   candidate's bytes reach the markup write too. Deriving there would file breakouts against a search that
   never asked, and firing there would record a markup breakout under the eval class; the other class has its
   own search over that write. */
static Cand *candidate_search(int sink) {
    Flow *f = flow_running();

    DCHECK(f && f->cand_src && f->fire.kind == FIRE_SINK,
           "an @S candidate's own bytes reached a sink outside a candidate flow — nothing but a candidate run "
           "injects them, so a string carrying one was built by something that is not this search");
    return sink_class_of_name(fire_target_sink(&f->fire)) == sink ? flow_search(f) : NULL;
}

/* The search a candidate's bytes reaching this write belong to: the running candidate's when its search is at this
   call path, else NULL. Every search over one root is delivered at that root, so a candidate's bytes reach every
   write the page derives from it, and a write at another call path is another search's, which runs its own
   candidates there. A witness, an arrival or a fire taken at it would be filed under a search whose own write never
   received the bytes.
   Named residual. Not covered: two identities written at one call path (a loop over parameters into one write) are
   both owners there, so either's candidate is admitted at the other's iteration. Next diff builds: the identity a
   write's value had on the recorded path, asked of the route. Absence shows as: a loop's record whose PoC fires
   another parameter's write. */
static Cand *candidate_write(int sink, SolveWriteSite at) {
    Cand *e = candidate_search(sink);

    return e && e->at.frames == at.frames && e->at.path == at.path ? e : NULL;
}

/* A string was handed to an eval, markup or navigation sink: the running path's count of them (flow.h's
   `sink_writes`). An arm re-dispatching the operation its fork stood in was born with this write counted. */
static void sink_write_passed(void) {
    Flow *f = flow_running();

    if (f && f->pc.reask_slot == 0 && f->pc.rereach_path == 0) f->pc.sink_writes++;
}

/* The running candidate's code stands at a sink of class `sink`: noted on the flow where it is a write its own
   search's detection stood at, before anything asks whether its bytes reached the argument, because the route
   ends at the write and not at the bytes. A verification is no search's and notes nothing. */
static void cand_note_write(int sink, SolveWriteSite at) {
    Flow *f = flow_running();

    if (f->fire.kind == FIRE_SINK && candidate_write(sink, at)) f->cand_at_write = 1;
}

/* The bytes a candidate run's sink measures (JS_FreeCString's), or NULL where the injection did not reach the
   write. A String is itself. An unknown argument is its String example where it is unknown only through state no
   attacker writes (concolic_value_unattacked): the delivered bytes stand beside precondition state or an
   environment unknown (`Math.random()` in a markup string), and the example is what this world makes of them,
   from the values the visit observed. An unknown with an attacker source among its members is another source's
   value. With `strings_only`, a concrete non-String is no bytes either (the eval sink's §19.2.1.1 step 2). */
static const char *cand_sink_cstr(JSContext *ctx, JSValueConst arg, int strings_only) {
    const char *s;

    if (concolic_is(arg)) {
        JSValue ex;

        if (!concolic_value_unattacked(arg) || !concolic_example_present(arg)) return NULL;
        ex = concolic_example(ctx, arg);
        s = JS_IsString(ex) ? JS_ToCString(ctx, ex) : NULL;
        JS_FreeValue(ctx, ex);
        return s;
    }
    if (strings_only && !JS_IsString(arg)) return NULL;
    return JS_ToCString(ctx, arg);
}

/* The running candidate has emitted the measurement its search asked of it at a write its search owns: a probe's
   reading, a breakout's arrival that did not escape, or its fire. That output proves it done, so it retires at
   its next step (engine.c's NEXT_RETIRE arm) instead of exploring the rest of the document, which the search's
   base exploration explores over the symbolic source. A stored or second-order search's write is its final
   sink, so a candidate runs through every storage round-trip before it. */
static void candidate_measured(void) {
    Flow *f = flow_running();

    DCHECK(f != NULL && f->cand_src != NULL && f->fire.kind == FIRE_SINK,
           "a measurement was recorded for a flow that is no sink search's candidate");
    if (f->cand_measured) return;
    f->cand_measured = 1;
    JS_RequestFlowYield();
}

/* The running candidate's string was read at a write its search owns, `run` bytes of it its own and `escaped` when they
   stand in an executable position. A candidate reads each write of its route, so it is measured at the last, and one
   that escaped anywhere is not measured at all: the code that write queued (a navigation, a handler's event) runs in
   a later task, and its fire is the measurement.
   Named residual. Not covered: two program or request writes at one call path with no other sink write between them
   share a count, so a candidate is measured at the first. Next diff builds: the count taken where a program or a
   request is written, carried to the sink with its SolveWriteSite. Absence shows as: a loop of script addresses whose
   second one the attacker decides, parked with one witness. */
static void candidate_wrote(int run, int escaped) {
    Flow *f = flow_running();

    if (escaped) f->cand_escaped = 1;
    if (run > 0 && !f->cand_escaped && cand_at_end(f)) candidate_measured();
}

/* A string carrying the marker was handed to a sink: whether the in-place executor that may now run it is
   this flow's own (an eval write candidate_write admitted). js_x9 reads it for code no oracle queued. */
static void marker_handed(Flow *f, int eval_owned) {
    f->cand_eval_owned = eval_owned;
}


static void eval_sink_at(JSContext *ctx, JSValueConst arg, SolveWriteSite at) {
    if (is_verifying()) {                          /* candidate run: the arg is the injected, concrete code */
        Cand *e;
        const char *code;
        int run, escaped = 0;
        /* What the argument's bytes cannot say: a concrete string is also every literal the page writes, and a
           breakout is punctuation, so a run of a byte or two is found in almost any string. What answers it is
           whether this flow's substitution has been performed (concolic.h), which only the component performing
           it knows; 0 means nothing here is this flow's. This is the whole candidate arm's precondition, so the
           two sibling sinks carry the same line. It is not a bound: the same flow reaching the sink after its
           source read is measured in full. The delivery rung is written where the substitution is performed
           (concolic.c), not here, because this line stands at a sink. */
        cand_note_write(SINK_EVAL, at);
        if (!concolic_candidate_delivered()) return;
        /* A non-string is no sink: §19.2.1.1 PerformEval step 2, "If source is not a String, return source",
           compiles nothing, so there is no context to escape and no bytes to measure. The sibling sinks must not
           copy this, since a URL or markup sink runs ToString and `location = { toString(){ return
           "javascript:…" } }` is a real vector. */
        if (!(code = cand_sink_cstr(ctx, arg, 1))) return;   /* the injection did not reach this read */
        e = candidate_write(SINK_EVAL, at);
        /* Before the decline: the engine evaluates this string on return whoever owns the write. */
        if (holds_own_witness(code)) marker_handed(flow_running(), e != NULL);
        if (!e) { JS_FreeCString(ctx, code); return; }   /* another class's or another write's search */
        /* The survival rung is a distance to this search's own sink, so it is measured only at a write
           candidate_write admitted: bytes surviving into another search's write bring this one no nearer. */
        run = filter_survived(code);
        {
            /* The same partition the markup sink makes: a context probe carries the inert locator and no witness, a
               derived breakout carries the witness and no locator. It also keeps the page's own evals out of the search:
               the engine announces every eval, and one on a literal is neither this search's probe nor its
               breakout, so nothing is derived or counted, and the engine still evaluates it once, as the page
               does. Only the breakout branch is an arrival (see Cand.reached).
               The breakout branch fires nothing, because the sink itself is about to: the engine announced the
               real 19.2.1 / 20.2.1.1.1 and compiles the argument on return. A queued copy would be a second and
               weaker executor, since a direct eval runs in the caller's scope and strictness and
               CreateDynamicFunction creates a function without calling it. */
            if (strstr(code, SOLVE_JS_LOCATOR))  { learn_witness(e, code); derive_from_witness(e); }
            else if (holds_own_witness(code)) {
                CandWitness w;
                const char *m, *own = cand_witness(flow_running(), w);
                breakout_arrived(e);
                observe_escape(e, code, own);
                /* The context-escaped rung for the JS class, asked of the same §12 scan that built the escape at
                   every occurrence of the marker; the first that begins an input element answers, since the
                   rung is a boolean about the search. */
                for (m = code; (m = strstr(m, own)) != NULL; m += strlen(own))
                    if (solve_js_at_source(code, (size_t)(m - code))) { escape_reached(e); escaped = 1; break; }
            }
            candidate_wrote(run, escaped);
            JS_FreeCString(ctx, code);
        }
        return;                                 /* the marker records the PoC when the engine runs these bytes */
    }
    /* §19.2.1.1 PerformEval step 2 on the detection arm too: the engine announces every source before deciding
       anything, while `reached` counts executed code-execution sinks, and `eval(fn)`, `eval({})` and `eval(42)`
       compile nothing. Counting them would present "sinks ran on the page's own strings" for a document that
       reached no sink. A concolic is not declined: unknown external input takes step 2 and is detected here
       (solve.h), and js_eval_program_source compiles its example when it has one. The sibling sinks must not
       copy this line; detect_sink asserts the rule where all three converge. */
    if (!JS_IsString(arg) && !concolic_is(arg)) return;
    detect_sink(ctx, arg, SINK_EVAL, at);   /* record the source; the breakout is searched at verify */
}

/* Whether the program the host caller holds right now came out of solve_eval_sink_source: a claim about
   adjacency, like the engine's per-compile latch, so nothing that turns a string into a program may stand
   between the two. Read and cleared by solve_eval_sink_announced. */
static int g_host_sink_announced;

int solve_eval_sink_announced(void) {
    int a = g_host_sink_announced;

    g_host_sink_announced = 0;
    return a;
}

/* The host's own string-to-code step (HTML §8.7 Timers, substeps 9.8.2-9.8.8; solve.h says why it is not an
   ECMAScript eval). The announcement comes first and unconditionally: detection needs the value that is not a
   program (unknown input names no bytes) and a candidate run needs the one that is (the substituted breakout),
   so announcing only one arm would lose half the ladder. Answers the program text, or JS_UNINITIALIZED where
   there is none. */
JSValue solve_eval_sink_source(JSContext *ctx, JSValueConst handler) {
    JSValue text = JS_UNINITIALIZED;

    solve_eval_sink(ctx, handler);
    if (JS_IsString(handler)) {
        text = JS_DupValue(ctx, handler);
    } else if (concolic_is(handler)) {
        /* A concolic's example is its program text when it is a string, which is what makes
           `setTimeout(cfg.body)` over a loaded config a program this engine runs, as it already does for eval. No
           example (JS_UNDEFINED) or a non-string one holds no program text: step 2's arm. */
        JSValue ex = concolic_example(ctx, handler);

        if (JS_IsString(ex)) text = ex;
        else                 JS_FreeValue(ctx, ex);
    }
    DCHECK(JS_IsUninitialized(text) || JS_IsString(text),
           "the host's string-to-code step answered with something that is not program TEXT and is not the "
           "absence of it — its caller compiles whatever comes back, so a third answer here is a value handed "
           "to a compiler that has no bytes to read");
    /* Raised only where there is a program: an arm that names no bytes compiles nothing, so there is nothing
       downstream for the consumer's assert to cover. */
    g_host_sink_announced = !JS_IsUninitialized(text);
    return text;
}

/* The markup class's context-escaped rung: whether a real parse of the sink's string puts the running candidate's
   witness in an event handler content attribute (HTML §8.1.8.1 "Event handlers", asked of the engine's own table
   of which names are content attributes on which elements), which is an executable position. It runs nothing:
   the fire is the browser's own dispatch of the handler the sink's parse built. The walk is the subtree through
   node_next_in, which needs no stack, because the tree's depth is the candidate's data. The document allocation
   and the parse status are CHECKs: HTML §13.2 tree construction rejects no input, so a non-OK status is memory. */
static int html_escape_rung(Cand *e, const char *html) {
    CandWitness w;
    const char *own = cand_witness(flow_running(), w);
    size_t wl;
    lxb_html_document_t *doc = dom_document_create();
    lxb_status_t st;
    lxb_dom_node_t *root;
    int at_exec = 0;

    DCHECK(own != NULL, "the markup rung was asked of a string the caller found no witness in");
    wl = strlen(own);
    CHECK(doc != NULL, "solve: OOM creating the document an @S markup rung is read in");
    st = html_parse_document(doc, DOM_PARSE_ROOT_PRIVATE, HTML_SCRIPTING_DISABLED, (const lxb_char_t *)html,
                             strlen(html));
    CHECK(st == LXB_STATUS_OK, "the parse of an @S markup breakout did not complete, which only memory causes");
    root = lxb_dom_interface_node(doc);
    for (lxb_dom_node_t *n = root; n && !at_exec; n = node_next_in(n, root)) {
        bool body_or_frameset;

        if (n->type != LXB_DOM_NODE_TYPE_ELEMENT) continue;
        body_or_frameset = n->ns == LXB_NS_HTML &&
                           (n->local_name == LXB_TAG_BODY || n->local_name == LXB_TAG_FRAMESET);
        for (lxb_dom_attr_t *a = lxb_dom_element_first_attribute(lxb_dom_interface_element(n)); a && !at_exec;
             a = lxb_dom_element_next_attribute(a)) {
            size_t ll = 0, vl = 0;
            const lxb_char_t *l = lxb_dom_attr_local_name(a, &ll), *v = lxb_dom_attr_value(a, &vl);
            int index = l ? event_target_handler_attribute_index((const char *)l, ll) : -1;

            if (index < 0 || !event_target_handler_attribute_on_element(index, body_or_frameset) || !v) continue;
            for (size_t k = 0; k + wl <= vl; k++)
                if (!memcmp(v + k, own, wl)) { at_exec = 1; break; }
        }
    }
    dom_document_destroy(doc);
    if (at_exec) {
        escape_reached(e);
        flow_running()->cand_markup_exec = 1;
    }
    return at_exec;
}

/* A request search's probe failed the parse of its own address (a letter in a port), so no request carries it to the
   sink: the input is the witness, whose state is read ahead of the probe all the same. */
static void request_address_failed(const char *input, size_t len, const UrlRecord *base) {
    ThreadWorkAnalysis a;
    const Flow *f = flow_running();
    Cand *e = f->cand_src && f->fire.kind == FIRE_SINK ? candidate_search(SINK_REQUEST) : NULL;
    char *b, *in, *w;

    if (!e || strcmp(f->cand_payload, SOLVE_URL_LOCATOR)) return;
    thread_work_analysis_begin(&a);
    b = url_serialize(base, /*exclude_fragment*/ false);
    in = reclaim_strndup(input, len);
    CHECK(b && in, "solve: OOM keeping a probe's URL input");
    w = solve_url_witness(b, in);
    learn_witness(e, w);
    derive_from_witness(e);
    free(w);
    free(in);
    free(b);
    thread_work_analysis_end(&a);
}

void solve_url_parsed(const char *input, size_t len, const UrlRecord *base, const UrlRecord *out) {
    Flow *f = flow_running();
    char *b, *in, *o;

    if (g_solver_parses || !base || !f || !f->cand_verifying) return;
    DCHECK(f->cand_payload != NULL, "a verifying flow parsed a URL with no payload installed");
    if (!memmem(input, len, f->cand_payload, strlen(f->cand_payload))) return;
    if (!out) { request_address_failed(input, len, base); return; }
    b = url_serialize(base, /*exclude_fragment*/ false);
    o = url_serialize(out, /*exclude_fragment*/ false);
    in = reclaim_malloc(len + 1);
    CHECK(b && o && in, "solve: OOM keeping a candidate's URL parse");
    memcpy(in, input, len);
    in[len] = 0;
    flow_parse_add(f, b, in, o);
}

/* The witness a URL-context sink learns from `s`, the string it parses against `base`: read back through the
   parses the running candidate's payload entered (flow.h's `cand_parse`), each one earlier than the last, to the
   earliest whose result's serialization holds the payload and begins the next input once URL §4.4 URL parsing's
   basic URL parser has removed its leading C0 control or space. A serialization begins with its scheme, so that parse's scheme start
   is the sink's and the state its input holds the payload in is the one a breakout is derived at. Owned.
   Named residual. Not covered: a parse whose serialization stands past the start of the next input, and a parse
   with no base. Next diff builds: the next input's state at that offset carried back through the serializer.
   Absence shows as: a parked location or request search whose witness input is a URL a page getter serialized,
   whose record says its state decided the scheme or host. */
static char *parse_traced_witness(const Flow *f, const char *base, const char *s) {
    const char *b = base, *in = s;
    int below = f->cand_parse_n;

    for (;;) {
        const char *at = in;
        int hit = -1;

        while (*at && (unsigned char)*at <= 0x20) at++;
        for (int i = below - 1; i >= 0 && hit < 0; i--) {
            const char *o = f->cand_parse[3 * i + 2];

            if (strcmp(f->cand_parse[3 * i + 1], in) != 0 && !strncmp(at, o, strlen(o)) && strstr(o, f->cand_payload))
                hit = i;
        }
        if (hit < 0) break;
        b = f->cand_parse[3 * hit];
        in = f->cand_parse[3 * hit + 1];
        below = hit;
    }
    return solve_url_witness(b, in);
}

/* The navigation class's context-escaped rung: whether the delivered URL, parsed against the document base as the
   navigation parses it, is a javascript: one. It runs nothing: the browser's own navigation evaluates it (HTML
   §7.4.2.3.2 "Evaluate a javascript: URL"), and the witness posts only if the breakout made it a program. */
static int url_escape_rung(Cand *e, JSContext *ctx, const char *url) {
    const char *base_s = document_base_url(ctx);
    UrlRecord base, u;
    bool parsed;
    int escaped;

    url_record_init(&base);
    url_record_init(&u);
    g_solver_parses++;
    parsed = (!base_s || url_parse(&base, base_s, strlen(base_s), NULL)) &&
             url_parse(&u, url, strlen(url), base_s ? &base : NULL);
    g_solver_parses--;
    url_record_free(&base);
    escaped = parsed && !strcmp(u.scheme, "javascript");
    if (escaped) escape_reached(e);
    url_record_free(&u);
    return escaped;
}
/* location = arg (or el.href = arg): a URL-context sink. A candidate run's navigation carrying the context probe
   is the witness, read with the document base beside it, which the navigation's parse resolves against. */
static void url_sink_at(JSContext *ctx, JSValueConst arg, SolveWriteSite at) {
    if (is_verifying()) {
        Cand *e;
        const char *url;
        int run, escaped = 0;
        cand_note_write(SINK_URL, at);
        /* What the argument's bytes cannot say (see solve_eval_sink). */
        if (!concolic_candidate_delivered()) return;
        if (!(url = cand_sink_cstr(ctx, arg, 0))) return;   /* the injection did not reach this write */
        if (holds_own_witness(url)) marker_handed(flow_running(), 0);   /* the host's own navigation may run it */
        if (!(e = candidate_write(SINK_URL, at))) { JS_FreeCString(ctx, url); return; }   /* another class's or write's */
        run = filter_survived(url);   /* at this search's own write; see solve_eval_sink */
        /* The partition the other classes make: the context probe carries the inert locator and no witness, a
           derived breakout the witness and no locator, so the page's own javascript: hrefs are not queued per
           candidate. */
        if (strstr(url, SOLVE_NAV_LOCATOR)) {
            const char *base = document_base_url(ctx);

            if (!base) {
                DFAIL("a navigation was written in a realm with no document base URL, which HTML §2.4.1 gives "
                      "every Document; its parse has nothing to resolve against");
            } else {
                char *w = parse_traced_witness(flow_running(), base, url);

                learn_witness(e, w);
                free(w);
                derive_from_witness(e);
            }
        } else if (holds_own_witness(url)) {
            breakout_arrived(e);
            escaped = url_escape_rung(e, ctx, url);
        }
        candidate_wrote(run, escaped);
        JS_FreeCString(ctx, url);
        return;
    }
    detect_sink(ctx, arg, SINK_URL, at);
}

/* innerHTML = arg: an HTML-context sink. Detection records the source; the candidate run re-parses the injected
   HTML and fires its handlers. */
static void html_sink_at(JSContext *ctx, JSValueConst arg) {
    if (is_verifying()) {
        Cand *e;
        const char *html;
        int run, escaped = 0;
        /* What the argument's bytes cannot say (see solve_eval_sink): a concrete string is also every literal
           the page writes. */
        cand_note_write(SINK_HTML, solve_write_site_here(ctx));
        if (!concolic_candidate_delivered()) return;
        if (!(html = cand_sink_cstr(ctx, arg, 0))) return;   /* the injection did not reach this write */
        if (holds_own_witness(html)) marker_handed(flow_running(), 0);
        if (!(e = candidate_write(SINK_HTML, solve_write_site_here(ctx)))) { JS_FreeCString(ctx, html); return; }   /* another class's or write's */
        run = filter_survived(html);   /* at this search's own write; see solve_eval_sink */
        {
            /* Two candidate kinds reach this write, each told apart by bytes the other cannot contain: the context
               probe carries the inert locator and no witness, a derived breakout carries the witness and no
               locator. Nothing is fired here: the sink's own fragment parse builds the markup, and the browser
               component that owns each handler's event dispatches it, so the witness posts only where a browser
               would run it. A string without the witness is not parsed for the rung. */
            if (strstr(html, SOLVE_HTML_LOCATOR)) { learn_witness(e, html); derive_from_witness(e); }
            else if (holds_own_witness(html)) { breakout_arrived(e); escaped = html_escape_rung(e, html); }
            candidate_wrote(run, escaped);
            JS_FreeCString(ctx, html);
        }
        return;
    }
    detect_sink(ctx, arg, SINK_HTML, solve_write_site_here(ctx));
}

/* A request whose scheme and host an attacker source decides: the request class. Detection records the source;
   a candidate run's request carrying the context probe is the witness, read with the document base beside it
   because a relative address's parse depends on it. */
static void request_sink_at(JSContext *ctx, JSValueConst url, const char *base, SolveWriteSite at) {
    if (is_verifying()) {
        Cand *e;
        const char *s;
        cand_note_write(SINK_REQUEST, at);
        if (concolic_is(url)) return;
        if (!concolic_candidate_delivered()) return;
        /* The class is asked first: a request is no other class's sink, so another class's candidate making one
           is not an observation of that search's filter. */
        if (!(e = candidate_write(SINK_REQUEST, at))) return;
        if (!(s = JS_ToCString(ctx, url))) return;
        /* A request breakout's measurement is its fire, the request leaving (request_parked_at); a probe's is
           its reading here. */
        {
            int run = filter_survived(s);

            if (cand_kind_of(e, flow_running()->cand_payload) == CAND_PROBE) candidate_wrote(run, 0);
        }
        if (strstr(s, SOLVE_URL_LOCATOR)) {
            char *w = parse_traced_witness(flow_running(), base, s);
            learn_witness(e, w);
            free(w);
            derive_from_witness(e);
        }
        JS_FreeCString(ctx, s);
        return;
    }
    detect_sink(ctx, url, SINK_REQUEST, at);
}

/* The request class's fire oracle: a candidate run's request leaving the engine (solver/request_observe.h) for
   the attacker's host. Arrival and escape are one observation here, since the host is the context the breakout
   leaves, and the request leaving is the fire. */
static void request_parked_at(JSContext *ctx, const FetchRequest *req) {
    Cand *e;

    if (!is_verifying() || !concolic_candidate_delivered()) return;
    /* Named residual. Not covered: the request is observed where it leaves, whose call path need not be its
       door's, so it is admitted by class alone and a request another request search's door built is filed
       under the running one. Next diff builds: the request record carrying the write its door was admitted at
       (candidate_write in solve_request_sink). Absence shows as: a fired request record whose own door's
       witness the search never learned. */
    if (!(e = candidate_search(SINK_REQUEST))) return;   /* another class's search owns this run */
    if (!request_observed(req, NULL, REQUEST_PIECE_HOST, NULL, concolic_attacker_site())) return;
    breakout_arrived(e);
    escape_reached(e);
    g_request_left = req;
    fire_observed(ctx, flow_running());
    g_request_left = NULL;
}

/* Whether `root` is delivered at the attacker's answer to a request: its base's delivery is the attacker's
   server's (concolic.h's SRC_DELIVER_ATTACKER_SERVER). */
static int root_is_attacker_server(const char *root) {
    const char *kind = NULL;
    char prefix = 0;

    return concolic_source_delivery(root, &kind, &prefix) && !strcmp(kind, "attacker-server");
}

void solve_attacker_reply_named(const char *reply, const char *address) {
    ReplyAddress *grown;

    DCHECK(reply && *reply && address && *address,
           "an attacker's answer was named after no request, or a request after no address identity");
    for (int i = 0; i < g_reply_addr_n; i++)
        if (!strcmp(g_reply_addr[i].reply, reply)) {
            DCHECKF(!strcmp(g_reply_addr[i].address, address),
                    "the attacker's answer `%s` was named after two requests, searched as `%s` and `%s` — the "
                    "answer's name is the request's display shape, which one address identity spells", reply,
                    g_reply_addr[i].address, address);
            return;
        }
    grown = realloc(g_reply_addr, (size_t)(g_reply_addr_n + 1) * sizeof *grown);
    CHECK(grown, "solve: OOM naming an attacker's answer");
    g_reply_addr = grown;
    g_reply_addr[g_reply_addr_n].reply = reclaim_strdup(reply);
    g_reply_addr[g_reply_addr_n].address = reclaim_strdup(address);
    CHECK(g_reply_addr[g_reply_addr_n].reply && g_reply_addr[g_reply_addr_n].address,
          "solve: OOM naming an attacker's answer");
    g_reply_addr_n++;
    seeds_moved();
}

/* Links search `e` to the request whose answer its base is, when that is the attacker's answer to a request:
   the request class's fire for the same request (its search's source is the identity the answer was named
   with) composed bytes at the address's root that sent the request to the attacker's host, so those bytes are
   learned as a gate every candidate delivers, and the request that fire observed leaving is the one the
   attacker's server answers. Answers whether `e` is linked or needs no link; an unlinked search waits for that
   fire, since without it the request reaches no server the attacker runs. */
static int search_link(Cand *e) {
    const char *base, *address = NULL;

    if (e->serve_url || !root_is_attacker_server(e->root)) return 1;
    base = concolic_delivery_base(e->root);
    CHECK(base != NULL, "solve: an attacker's answer's root names no declared base");
    for (int i = 0; i < g_reply_addr_n && !address; i++)
        if (!strcmp(g_reply_addr[i].reply, base)) address = g_reply_addr[i].address;
    if (!address) return 0;
    for (int i = 0; i < g_sinks_n; i++) {
        const Finding *fd = &g_sinks[i];
        char *val;

        if (fd->cls != SINK_REQUEST || strcmp(fd->source, address)) continue;
        val = concolic_gate_beside(e->root, fd->root, fd->poc);
        DCHECKF(val != NULL, "a request finding's address bytes at `%s` compose no gate beside `%s` — the "
                "request class delivers at an address component, which a gate always carries", fd->root, e->root);
        if (!val) return 0;
        gate_drop_base(e, fd->root);
        gate_learn(e, fd->root, val, 1);
        free(val);
        e->serve_method = reclaim_strdup(fd->left.method);
        e->serve_url = reclaim_strdup(fd->left.url);
        CHECK(e->serve_method && e->serve_url, "solve: OOM linking a search to its request");
        return 1;
    }
    return 0;
}

/* The serve act the running world's candidate holds for `src`, a re-fire's from its recipe's `S` entries: the
   index into its entries, or for the candidate's own (`cand_serve_url`), -1; -2 for none. */
static int serve_of(const Flow *f, const char *src) {
    Refire *rf;

    if (!f || !f->cand_src || f->fire.kind != FIRE_SINK) return -2;
    if ((rf = refire_of(f))) {
        for (int i = 0; i < rf->r->nserve; i++)
            if (!strcmp(rf->r->serve[i].src, src)) return i;
        return -2;
    }
    return f->cand_serve_url && !strcmp(f->cand_serve_src, src) ? -1 : -2;
}

const char *solve_candidate_payload(void) {
    const Flow *f = flow_running();

    return f && f->cand_verifying && f->cand_src && f->fire.kind == FIRE_SINK ? f->cand_payload : NULL;
}

bool solve_click_proves(void) {
    const Flow *f = flow_running();

    return solve_candidate_payload() != NULL || (f && f->cand_src && f->fire.kind == FIRE_REQUEST);
}

void solve_click_unreachable(void) {
    Flow *f = flow_running();
    Cand *e;

    DCHECK(solve_click_proves(), "a click was refused outside a world that proves its record");
    if (f->fire.kind == FIRE_REQUEST) return;   /* the verification goes on with the click not performed */
    f->cand_measured = 1;
    if ((e = flow_search(f)) != NULL) e->click_none = 1;
}

const char *solve_attacker_serve(const char *method, const char *url) {
    const Flow *f = flow_running();
    Refire *rf;

    DCHECK(method && *method && url && *url, "the attacker's server was asked to answer a request with no method "
                                            "or no URL");
    if (!f || !f->cand_src || f->fire.kind != FIRE_SINK) return NULL;
    if ((rf = refire_of(f))) {
        for (int i = 0; i < rf->r->nserve; i++)
            if (!strcmp(rf->r->serve[i].method, method) && !strcmp(rf->r->serve[i].url, url))
                return rf->r->serve[i].src;
        return NULL;
    }
    if (!f->cand_serve_url || strcmp(f->cand_serve_method, method) || strcmp(f->cand_serve_url, url)) return NULL;
    return f->cand_serve_src;
}

const char *solve_attacker_serve_url(const char *src, const char **method) {
    const Flow *f = flow_running();
    int i = serve_of(f, src);

    if (i == -2) return NULL;
    if (i >= 0) {
        Refire *rf = refire_of(f);

        *method = rf->r->serve[i].method;
        return rf->r->serve[i].url;
    }
    *method = f->cand_serve_method;
    return f->cand_serve_url;
}

/* The six sink entries, each run inside an analysis span (core/timing/thread_work.h): what a detection or a
   candidate's arrival does here reads the search table other flows wrote, so none of it is the flow's work. */
void solve_eval_sink_of(JSContext *ctx, JSValueConst arg, SolveWriteSite at) {
    ThreadWorkAnalysis a;

    thread_work_analysis_begin(&a);
    eval_sink_at(ctx, arg, at);
    sink_write_passed();
    thread_work_analysis_end(&a);
}
void solve_eval_sink(JSContext *ctx, JSValueConst arg) { solve_eval_sink_of(ctx, arg, solve_write_site_here(ctx)); }
void solve_program_sink(JSContext *ctx, JSValueConst text, SolveWriteSite at) {
    ThreadWorkAnalysis a;

    DCHECK(at.frames > 0, "a program's text was announced at no page write — the program's request was parked from "
                          "the page code that inserted its element, whose call path names it");
    thread_work_analysis_begin(&a);
    eval_sink_at(ctx, text, at);
    thread_work_analysis_end(&a);
}
void solve_program_parked(SolveWriteSite at) {
    if (is_verifying()) cand_note_write(SINK_EVAL, at);
}
void solve_attacker_program_unknown(JSContext *ctx, JSValueConst address, const char *base, SolveWriteSite at) {
    const char *shape = concolic_shape_c(address), *as = concolic_src_c(address);
    char *rs;
    JSValue body;

    DCHECK(concolic_is(address) && shape != NULL && base != NULL,
           "a script's unknown address was announced with no display shape or no base URL");
    if (!url_unknown_host_open(ctx, address, base)) return;
    rs = reply_source_attacker(shape);
    /* The identity the request class searches the same address under (detect_sink), so the search
       at this answer finds the fire that points the script at the attacker's host. */
    solve_attacker_reply_named(rs, as ? as : shape);
    body = fetch_reply_attacker_body(ctx, rs);
    solve_program_sink(ctx, body, at);
    JS_FreeValue(ctx, body);
    free(rs);
}
bool solve_url_sink_of(JSContext *ctx, JSValueConst arg, SolveWriteSite at) {
    ThreadWorkAnalysis a;
    const Flow *f = flow_running();
    bool before = f && f->cand_measured;

    DCHECK(!before, "a candidate that emitted its measurement wrote another URL sink before it retired");
    thread_work_analysis_begin(&a);
    url_sink_at(ctx, arg, at);
    sink_write_passed();
    thread_work_analysis_end(&a);
    return f && f->cand_measured;
}
void solve_html_sink(JSContext *ctx, JSValueConst arg) {
    ThreadWorkAnalysis a;

    thread_work_analysis_begin(&a);
    html_sink_at(ctx, arg);
    sink_write_passed();
    thread_work_analysis_end(&a);
}
void solve_request_sink(JSContext *ctx, JSValueConst url, const char *base, SolveWriteSite at) {
    ThreadWorkAnalysis a;
    JSValue by_base;

    thread_work_analysis_begin(&a);
    /* A relative address is requested from where the base element says, whose own address is read against the document's. */
    by_base = html_base_element_decides(ctx, url);
    if (JS_IsUndefined(by_base)) request_sink_at(ctx, url, base, at);
    else request_sink_at(ctx, by_base, document_fallback_base_url_of(document_associated(ctx)), at);
    JS_FreeValue(ctx, by_base);
    thread_work_analysis_end(&a);
}
void solve_request_parked(JSContext *ctx, const FetchRequest *req) {
    ThreadWorkAnalysis a;

    thread_work_analysis_begin(&a);
    request_parked_at(ctx, req);
    thread_work_analysis_end(&a);
}

/* The delivery root of the search a live candidate belongs to, asked by cold.c when it parks the candidate's
   recipe. It is a fact about the search, not the flow: a search has one root (cand_learn_root refuses a
   second), so a copy on each Flow would be N owned strings to keep equal and to dup at every clone, park and
   free. The park document still writes one per record, because a record is rebuilt alone by a session that
   has nothing else. The search is always there: a candidate exists only because its search was opened, and a
   cold-resumed one re-registers before it runs an opcode. */
const char *solve_candidate_root(const Flow *f) {
    Cand *e = flow_search(f);

    DCHECK(e != NULL,
           "a candidate flow is being parked for a sink search this session has no entry for — the candidate "
           "exists only because detection opened one, so an absent entry means the search was dropped while "
           "one of its flows was still live, and the recipe about to be written names a search nothing reopens");
    DCHECK(e->root != NULL,
           "the search a candidate is being parked out of never learned how its bytes arrive — this is the "
           "last moment the fact exists in this process, and a record written without it resumes into a "
           "session that reports a fire-verified PoC as one no navigation reproduces");
    return e->root;
}

char *solve_candidate_inputs(const Flow *f) {
    const Cand *e = flow_search(f);
    size_t cap = 2, n = 1;
    char *out;

    DCHECK(e != NULL, "the input classes of a candidate whose search this session does not hold were asked for");
    if (!e || !e->route_in_asked) return NULL;
    for (int i = 0; i < e->route_nin; i++) cap += strlen(e->route_in[i].src) + 28;
    out = reclaim_malloc(cap);
    CHECK(out, "solve: OOM spelling a route's input classes");
    out[0] = 'i';   /* a route that constrained no source is a text too */
    out[1] = 0;
    for (int i = 0; i < e->route_nin; i++)
        n += (size_t)snprintf(out + n, cap - n, "%d%zu:%s", (int)e->route_in[i].cls, strlen(e->route_in[i].src),
                              e->route_in[i].src);
    return out;
}

/* solve_candidate_inputs' text read onto a search no exploring flow has reached in this session. */
static void route_inputs_read(Cand *e, const char *text) {
    const char *p = text;

    CHECK(*p++ == 'i', "solve: a parked route's input classes are not a text this engine wrote");
    while (*p) {
        const int cls = *p++ - '0';
        char *end, *src;
        size_t n = strtoul(p, &end, 10);

        CHECK(cls >= CONCOLIC_INPUT_ANY && cls <= CONCOLIC_INPUT_EXACT && end > p && *end == ':' && n > 0 &&
                  strlen(end + 1) >= n, "solve: a parked route's input class does not read back");
        src = reclaim_strndup(end + 1, n);
        CHECK(src, "solve: OOM reading a parked route's input classes");
        route_input_add(e, src, (ConcolicInputClass)cls);
        free(src);
        p = end + 1 + n;
    }
    e->route_in_asked = 1;
}

/* A parked candidate coming back: rebind its sink class by name, raise the search's bookkeeping, and refuse a
   payload this build's carrier contradicts, as one call (solve.h says why). Answers this table's own name
   pointer for the class, or NULL for a withdrawn record. */
const char *solve_resume_candidate(const char *src, const char *root, const char *sink_name,
                                   const char *payload, FlowCandWrite *w, const char *inputs) {
    int i, cls = -1;

    /* The root is part of the identity that crosses: a resumed candidate opens its search here rather than at a
       detection, so a record without one would emit an envelope saying no component carries these bytes. */
    DCHECK(src && *src && root && *root && sink_name && *sink_name && payload && *payload,
           "a parked @S candidate was rebuilt without a source, without a delivery root, without a sink class "
           "or without its payload — its identity IS the substitution it carries and the route those bytes "
           "take to the victim, so any one missing makes it an exploration flow wearing a payload, or a "
           "payload nothing delivers. This asserts the record's SHAPE and not its content: the bytes are ones "
           "an earlier session of this engine wrote (cold.c's park_rec_cand asserts the same non-emptiness on "
           "the write side), so an empty field here is a residue this grammar did not produce, while WHAT the "
           "payload says is a stranger's business and is refused below rather than asserted");
    for (i = 0; i < SINK_CLASS_N; i++)
        if (!strcmp(SINKS[i].name, sink_name)) { cls = i; break; }
    if (cls < 0) {
        DFAIL("a parked @S candidate named a sink class this build's table does not have — the class crosses "
              "the tier by NAME exactly so it survives a pointer that cannot, so a name nothing matches is a "
              "residue from a build whose sink classes this one has dropped. Add the class back or drop the "
              "record; resuming it as an ordinary flow would report a search that never ran");
        return NULL;
    }
    /* Find-or-create, not add_pending: an earlier session opened this search and the flow being rebuilt is one of
       its candidates, so opening it again would seed the whole search a second time. `tried` rises once per
       record accepted, one candidate run each; a refused record raises `resumed_withdrawn` instead. */
    {
        int created = 0;
        Cand *e = sink_search(src, cls, (SolveWriteSite){ w->frames, w->path }, w->route, &created);
        /* The root goes on before the entry is visible to any reader. On a later record for the same sink this
           is cand_learn_root's equality assert, the one check that a park document's records agree. */
        cand_learn_root(e, root);
        if (inputs && !e->route_in_asked) route_inputs_read(e, inputs);
        /* And the payload is refused here, at the first instant it can be asked. The bytes were derived under an
           earlier session's measurement, so what falsifies them is a run of this search measuring one of them as
           not arriving (solve_delivered_refuted); a byte still awaiting this session's probe does not. It is
           pruning, not a cap: cold.c drops the candidate fields and the flow comes back as an exploration flow
           that replays to this sink, detects, and re-derives against the table. Only the withdrawal is counted,
           because no run is spent. */
        if (solve_delivered_refuted(&e->deliv, payload)) {
            e->resumed_withdrawn++;
            return NULL;
        }
        w->search = (int)(e - g_pending) + 1;
        e->tried++;
        seeds_moved();
        /* And which of those runs this is: the term of solve.h's `tried` arithmetic that has no row in `pl`. */
        e->resumed++;
        if (bytes_are_delivery_probe(payload)) e->resumed_bytes_probe = 1;
    }
    /* A resumed candidate re-runs the whole page as a fresh one does, so it counts as one. */
    g_cands_seeded++;
    return SINKS[cls].name;
}

/* Seed a candidate flow for every candidate past each search's cursor, and answer how many were added. Each is
   an ordinary member of the one frontier: the candidate is injected at the source, the real program re-runs
   as a flow the scheduler preempts and parks like any other, and the marker firing is the replay-verified
   PoC. Idempotent, so the scheduler asks again whenever the frontier drains: a derived breakout is appended
   after its probe has run and a sink in late-loaded code is found after the first drain, and the cursor
   picks both up without seeding anything twice. */
int solve_refires_owed(void) {
    for (int i = 0; i < g_refires_n; i++)
        if (!g_refires[i].seeded) return 1;
    return 0;
}

/* The retired work at which search `e`, a later route of its call path, may seed: 0 when it waits for none, INT64_MAX
   while the route before it has seeded nothing. Each route's probes repeat its path, and a page that keeps writing new
   strings at one call path keeps extending the last one, so a route is seeded once the engine has done as much work
   since the route before it was seeded as that one's candidates repeat: the probes then cost no more than the work that
   found their writes. A frontier with nothing else to run waits for nothing (solve_seeds_release). A route whose fire can be
   no finding waits until none of the others is left to try. */
static int64_t search_seeds_from(const Cand *e) {
    const Cand *p = e->prev ? &g_pending[e->prev - 1] : NULL;

    if (!p || e->tried > 0) return 0;
    if (e->worth.rests > 0 && p->worth.rests == 0 && !g_seeds_released && (search_pending(p) || cand_live(p) > 0)) return INT64_MAX;
    if (p->tried == 0) return search_seeds(p) ? INT64_MAX : 0;
    return g_seeds_released ? 0 : p->seeded_at + p->route_work * p->tried;
}

/* Whether search `e` holds a payload past its cursors. A verification waits for the route's own compositions, which its
   first payload composes. */
static int search_pending(const Cand *e) {
    return search_seeds(e) && !e->origin_none && (e->seeded < e->npl || e->vf_seeded < e->nvf);
}

/* Whether the next candidate of `e` is an attack whose route's asks no probe has settled yet: a probe of a route the search has
   left may have derived it first, and without their texts it would run on what the path assumed. */
static int asks_awaited(const Cand *e) {
    return e->asks && !e->asks_settled && e->seeded < e->npl && e->pl[e->seeded].kind == CAND_ESCAPE;
}

/* Whether pending search `e` can seed now: it waits for no earlier route, no composer of it is out, since every candidate
   delivers what that composes, and its request is known where its bytes are the answer to one. */
static int search_ready(Cand *e) {
    return engine_work_retired() >= search_seeds_from(e) && !e->compose_tag && !asks_awaited(e) &&
           (e->seeded < e->npl || !e->compose) && search_link(e);
}

/* Search `e` was given a payload, a path or a cursor moved back. */
static void seeds_file(Cand *e) {
    const int at = (int)(e - g_pending);
    int k;

    seeds_moved();
    if (e->seed_listed || !search_pending(e)) return;
    if (g_seed_n == g_seed_cap) {
        g_seed_cap = g_seed_cap ? g_seed_cap * 2 : 16;
        g_seed_q = realloc(g_seed_q, (size_t)g_seed_cap * sizeof *g_seed_q);
        CHECK(g_seed_q, "solve: OOM listing a search to seed");
    }
    for (k = g_seed_n++; k > 0 && g_seed_q[k - 1] > at; k--) g_seed_q[k] = g_seed_q[k - 1];
    g_seed_q[k] = at;
    e->seed_listed = 1;
}

#if APICLIENT_DEV
/* A sample of the seedings that visited nothing: every search it could have seeded is listed and reported its move. */
static void seeds_check(void) {
    static unsigned skipped;

    if (++skipped % 256) return;
    for (int i = 0; i < g_pending_n; i++) {
        DCHECK(!search_pending(&g_pending[i]) || g_pending[i].seed_listed,
               "a search holds a payload to seed and is not listed: the writer of its payload, path or cursor did not "
               "call seeds_file");
        DCHECK(!search_pending(&g_pending[i]) || !search_ready(&g_pending[i]),
               "a listed search can seed and nothing said so: what it waited for changed with no seeds_moved");
    }
}
#endif

/* How many listed searches can seed now. Those with nothing left to seed leave the list, and a walk that finds none
   ready states when the next can (g_seed_due), so an event visits searches only once something moved. */
static int seeds_ready(void) {
    int n = 0, kept = 0;

    if (g_seed_n == 0 || engine_work_retired() < g_seed_due) {
#if APICLIENT_DEV
        seeds_check();
#endif
        return 0;
    }
    g_seed_due = INT64_MAX;
    for (int k = 0; k < g_seed_n; k++) {
        Cand *e = &g_pending[g_seed_q[k]];
        int64_t from;

        g_seed_visits++;
        if (!search_pending(e)) { e->seed_listed = 0; continue; }
        g_seed_q[kept++] = g_seed_q[k];
        if (search_ready(e)) { n++; continue; }
        from = search_seeds_from(e);
        if (from > engine_work_retired() && from < g_seed_due) g_seed_due = from;
    }
    g_seed_n = kept;
    g_seed_ready += n;
    if (n) seeds_moved();
    return n;
}

int solve_seeds_owed(void) { return seeds_ready() > 0 || solve_refires_owed(); }

int solve_seeds_release(void) {
    if (g_seeds_released) return 0;
    g_seeds_released = 1;
    seeds_moved();
    if (seeds_ready() > 0) return 1;
    g_seeds_released = 0;
    seeds_moved();
    return 0;
}

int solve_recipe_member(const char *text, size_t len, const char *marker, const char **why)
{
    Recipe *r;
    Refire *rf;
    char digest[65];
    int cls = -1, slot = 0;
    const Cand *e;

    CHECK(witness_marker_is(marker), "a re-fire's marker is outside the witness marker's class: fifteen decimal "
                                     "digits, the first not zero");
    if (!strcmp(marker, g_witness_marker)) { *why = "the marker is this instance's own analysis marker"; return 0; }
    if (!(r = recipe_read(text, len, why))) return 0;
    for (int i = 0; i < SINK_CLASS_N; i++)
        if (!strcmp(SINKS[i].name, r->sink)) cls = i;
    for (int i = 0; i < r->payload.n; i++) slot |= r->payload.p[i].lit == NULL;
    e = cls < 0 ? NULL : search_exact(r->src, cls);
    recipe_digest_hex(text, len, digest);
    *why = cls < 0 ? "the recipe names a sink class this build does not have"
         : !slot && cls != SINK_REQUEST ? "the recipe's payload carries no witness slot"
         : !r->write.frames ? "the recipe names no sink write"
         : e && e->root && strcmp(e->root, r->root) ? "this instance's search for the recipe's finding has another root"
         : NULL;
    for (int i = 0; !*why && i < r->ndl; i++)
        if (!window_message_delivery_source_named(r->dl[i].src))
            *why = "the recipe delivers at a source that is not a cross-document message's";
    for (int i = 0; !*why && i < r->nserve; i++)
        if (!reply_source_attacker_declare(r->serve[i].src))
            *why = "the recipe serves a request at a source that is not the attacker's answer to one";
    for (int i = 0; !*why && i < g_refires_n; i++)
        if (!strcmp(g_refires[i].digest, digest) && !strcmp(g_refires[i].marker, marker))
            *why = "the recipe was already asked under this marker";
    for (int i = 0; !*why && i < g_sinks_n; i++)
        if (g_sinks[i].recipe && !strcmp(g_sinks[i].digest, digest) && !strcmp(g_sinks[i].marker, marker))
            *why = "the marker is the one the recipe's finding fired under";
    /* The environment the finding fired under is the one this instance runs under, or the recipe is refused: a
       re-execution answers every environment value from its record and draws none. */
    for (int i = 0; !*why && i < r->nenv; i++) *why = env_record_refusal(r->env[i].api, r->env[i].call, r->env[i].value);
    if (*why) { recipe_free(r); return 0; }
    for (int i = 0; i < r->nenv; i++) env_record_adopt(r->env[i].api, r->env[i].call, r->env[i].value);
    g_refires = realloc(g_refires, (size_t)(g_refires_n + 1) * sizeof *g_refires);
    CHECK(g_refires != NULL, "solve: OOM queueing a re-fire");
    rf = &g_refires[g_refires_n++];
    *rf = (Refire){ .r = r, .cls = cls };
    memcpy(rf->digest, digest, sizeof digest);
    memcpy(rf->marker, marker, SOLVE_WITNESS_MARKER_DIGITS + 1);
    rf->payload = recipe_pieced_fill(&r->payload, marker);
    return 1;
}

int solve_refire(const char *src, const char *sink_name, const char *marker)
{
    const char *why;

    for (int i = 0; i < g_sinks_n; i++)
        if (!strcmp(SINKS[g_sinks[i].cls].name, sink_name) && !strcmp(g_sinks[i].source, src))
            return g_sinks[i].recipe && solve_recipe_member(g_sinks[i].recipe, g_sinks[i].recipe_len, marker, &why);
    CHECK(witness_marker_is(marker), "a re-fire's marker is outside the witness marker's class: fifteen decimal "
                                     "digits, the first not zero");
    return 0;
}

/* The search re-fire `rf`'s members fire in: this instance's for the recipe's finding, or one the recipe opens,
   at the recipe's write, taught the recipe's root and its root's derived rows. */
static Cand *refire_search(const Refire *rf)
{
    const Recipe *r = rf->r;
    int created = 0;
    Cand *e = sink_search(r->src, rf->cls, (SolveWriteSite){ r->write.frames, r->write.path }, 0, &created);

    if (created) e->by_recipe = 1;
    cand_learn_root(e, r->root);
    if (r->chain) concolic_declare_source_chain(r->chain);
    return e;
}

/* The recipe's forced arms answered on `blob`, a member's decision state at cursor 0 (decide_blob_answer); nothing
   for a recipe with none. */
static void refire_answer(const Recipe *r, void *blob)
{
    const char **keys;
    int *arms;

    if (!r->nans) return;
    keys = reclaim_malloc((size_t)r->nans * sizeof *keys);
    arms = reclaim_malloc((size_t)r->nans * sizeof *arms);
    CHECK(keys && arms, "solve: OOM answering a re-fire's forced arms");
    for (int i = 0; i < r->nans; i++) { keys[i] = r->ans[i].key; arms[i] = r->ans[i].arm; }
    decide_blob_answer(blob, keys, arms, r->nans);
    free(keys); free(arms);
}

char *solve_refire_text(int refire, size_t *len)
{
    const Refire *rf;
    char *text, digest[65];

    DCHECKF(refire >= 1 && refire <= g_refires_n, "re-fire %d of the %d queued was written", refire, g_refires_n);
    rf = &g_refires[refire - 1];
    text = recipe_write(rf->r, len);
    recipe_digest_hex(text, *len, digest);
    DCHECK(!strcmp(digest, rf->digest), "a queued re-fire's recipe wrote other bytes than the text it was read from — "
                                        "recipe_read and recipe_write are one canonical encoding");
    return text;
}

bool solve_refire_leaner(int refire)
{
    DCHECKF(refire >= 1 && refire <= g_refires_n, "re-fire %d of the %d queued was asked about", refire, g_refires_n);
    return g_refires[refire - 1].leaner;
}

int solve_refire_resumed(const char *text, size_t len, const char *marker, bool leaner, const char **why)
{
    char digest[65];
    int k;

    recipe_digest_hex(text, len, digest);
    *why = NULL;
    if ((k = solve_refire_named(digest, marker)) != 0) return k;
    if (!solve_recipe_member(text, len, marker, why)) return 0;
    g_refires[g_refires_n - 1].seeded = 1;
    g_refires[g_refires_n - 1].leaner = leaner;
    refire_search(&g_refires[g_refires_n - 1]);
    return g_refires_n;
}

void solve_refire_rebuilt(Flow *f)
{
    const Refire *rf = refire_of(f);

    DCHECK(rf != NULL && f->started && f->dec_blob != NULL && decide_blob_cursor(f->dec_blob) == 0,
           "a member rebuilt as a re-fire's is no re-fire's, or stands on no decision state at its chain's start");
    refire_answer(rf->r, f->dec_blob);
}

/* Re-fire `rf`'s one frontier member: a from-baseline flow carrying the recipe's payload under its marker, its
   deliveries, its forced arms as answers and its drives, in a family of its own. Its search is this instance's
   for the recipe's finding, or one the recipe opens. */
static void refire_seed(JSContext *ctx, Refire *rf)
{
    const Recipe *r = rf->r;
    Cand *e = refire_search(rf);
    Flow *f;

    e->tried++;
    seeds_moved();
    e->resumed++;
    g_cands_seeded++;
    f = flow_add_unseeded(ctx, JS_UNDEFINED, WORLD_NONE);
    f->cand_src = reclaim_strdup(r->src);
    f->cand_payload = reclaim_strdup(rf->payload);
    CHECK(f->cand_src && f->cand_payload, "solve: OOM seeding a re-fire");
    fire_target_sink_set(&f->fire, sink_name(rf->cls));
    f->cand_write = (FlowCandWrite){ r->write.frames, r->write.path, e->route, r->write.end, (int)(e - g_pending) + 1 };
    /* Its delivery is the recipe's, fixed on it as any candidate's is (cand_delivery_fix), whatever its search has
       learned since. */
    for (int i = 0; i < r->ngate; i++) flow_gate_add(f, r->gate[i].src, r->gate[i].val);
    for (int i = 0; i < r->ncosrc; i++) flow_cosource_add(f, r->cosrc[i]);
    f->cand_lead = r->lead;
    if (r->head) {
        f->cand_head = reclaim_strdup(r->head);
        CHECK(f->cand_head, "solve: OOM fixing a re-fire's head");
    }
    /* The payload rides the flow, not a row of the search's list, as a cold-resumed candidate's does. */
    f->cand_resumed = 1;
    f->cand_refire = (int)(rf - g_refires) + 1;
    for (int i = 0; i < r->ndl; i++) {
        char *v = recipe_pieced_fill(&r->dl[i].val, rf->marker);

        flow_delivery_add(f, r->dl[i].src, v);
        free(v);
    }
    flow_observed_class_moved(f);
    flow_seed(f);
    DCHECK(f->dec_blob == NULL && f->pin_blob == NULL && !f->started,
           "a freshly added flow already carries decision state");
    /* A fresh member at the frontier's clock, standing on no recorded path: decide_enter takes its answers. */
    if (r->nans) {
        f->dec_blob = decide_blob_new(NULL);
        refire_answer(r, f->dec_blob);
    }
    if (r->ndrive) {
        uint64_t *loc = reclaim_malloc((size_t)r->ndrive * sizeof *loc);
        uint32_t *doc = reclaim_malloc((size_t)r->ndrive * sizeof *doc);

        unsigned char *again = reclaim_malloc((size_t)r->ndrive * sizeof *again);

        CHECK(loc && doc && again, "solve: OOM seating a re-fire's drives");
        for (int i = 0; i < r->ndrive; i++) {
            loc[i] = r->drive[i].locator;
            doc[i] = world_doc_of_seed_path(r->drive[i].doc);
            again[i] = r->drive[i].again;
        }
        engine_orphan_wait_seat(f, loc, doc, again, r->ndrive);
        free(loc); free(doc); free(again);
    }
    rf->seeded = 1;
}

/* One `<n>:<bytes>` field of a deliveries text at `*p`, as a borrowed span; advances past it. The text is this
   file's own template, so a field that does not parse is a broken writer. */
static void dl_field(const char **p, const char **at, size_t *n) {
    char *end;
    unsigned long len = strtoul(*p, &end, 10);

    CHECK(end != *p && *end == ':' && strlen(end + 1) >= len, "solve: a message template field is malformed");
    *at = end + 1;
    *n = len;
    *p = end + 1 + len;
}

/* The candidate number of a template key `<source>#<k>` of `n` bytes whose `#` is at `hash`. The key is a slice
   of the template, so the next field's length follows its last digit and the number ends at the key's end. */
static int dl_key_variant(const char *key, size_t n, const char *hash) {
    int k = 0;

    DCHECK(hash > key && hash < key + n - 1, "a message template key has no candidate number after its `#`");
    for (const char *d = hash + 1; d < key + n; d++) {
        DCHECK(*d >= '0' && *d <= '9', "a message template key's candidate number is not decimal");
        k = k * 10 + (*d - '0');
    }
    return k;
}

/* Variant `v` of a search's message template (Cand.dl_tmpl), in flow_deliveries_text's format, malloc'd: each
   data delivery as written, and of each origin's candidates (`<source>#<k>`) the one numbered `v`, or its last
   where it has fewer, under the bare source. `*nvar` takes how many variants the template holds. */
static char *dl_variant(const char *tmpl, int v, int *nvar) {
    JsonBuf b = { 0 };
    const char *p, *s, *x;
    size_t sn, xn;
    char *out;

    *nvar = 1;
    for (p = tmpl; *p;) {
        const char *hash;

        dl_field(&p, &s, &sn);
        dl_field(&p, &x, &xn);
        hash = memchr(s, '#', sn);
        if (hash && dl_key_variant(s, sn, hash) + 1 > *nvar) *nvar = dl_key_variant(s, sn, hash) + 1;
    }
    for (p = tmpl; *p;) {
        const char *hash;
        char head[48];
        size_t base;
        int k, last = 0;

        dl_field(&p, &s, &sn);
        dl_field(&p, &x, &xn);
        hash = memchr(s, '#', sn);
        base = hash ? (size_t)(hash - s) : sn;
        if (hash) {
            const char *q, *qs, *qx;
            size_t qsn, qxn;
            int keys = 0;

            k = dl_key_variant(s, sn, hash);
            for (q = tmpl; *q;) {
                dl_field(&q, &qs, &qsn);
                dl_field(&q, &qx, &qxn);
                if (qsn > base && !memcmp(qs, s, base) && qs[base] == '#') {
                    keys++;
                    if (dl_key_variant(qs, qsn, qs + base) > last) last = dl_key_variant(qs, qsn, qs + base);
                }
            }
            DCHECK(keys == last + 1, "a message template's origin keys are not the candidates 0 to n-1 the "
                                     "composer writes for one source");
            if (k != (v < last ? v : last)) continue;
        }
        {
            char *src = reclaim_strndup(s, base), *val = reclaim_strndup(x, xn);

            CHECK(src && val, "solve: OOM choosing a message template's variant");
            snprintf(head, sizeof head, "%zu:", base);
            json_buf_raw(&b, head);
            json_buf_raw(&b, src);
            snprintf(head, sizeof head, "%zu:", xn);
            json_buf_raw(&b, head);
            json_buf_raw(&b, val);
            free(src);
            free(val);
        }
    }
    out = json_buf_take(&b);
    CHECK(out, "solve: OOM choosing a message template's variant");
    return out;
}

/* The body of the JSON String literal `lit` (quotes included): `lit` escaped once more as the inside of a
   String, which is how it is spelled within a JSON text that itself rides a String. Consumes `lit`; malloc'd. */
static char *slot_nest(char *lit)
{
    JsonBuf b = { 0 };
    char *q;
    size_t n;

    json_buf_str(&b, lit);
    free(lit);
    q = json_buf_take(&b);
    n = strlen(q);
    DCHECK(n >= 2 && q[0] == '"' && q[n - 1] == '"', "json_buf_str wrote no String literal");
    memmove(q, q + 1, n - 2);
    q[n - 2] = 0;
    return q;
}

/* `text`, a composed message's data, with its MSG_PAYLOAD_SLOT replaced by `payload`, or NULL where the text
   holds no slot. message_compose writes the slot as a String at the injection node, inside one JSON text per
   JSON.parse the page applied above it, so the slot and the payload are spelled at the same nesting: quoted,
   then escaped as a String body once per enclosing text. Each nesting lengthens the spelling, so the walk ends
   once it outgrows the text. Malloc'd. */
static char *slot_place(const char *text, const char *payload)
{
    JsonBuf sb = { 0 }, pb = { 0 };
    char *sl, *pl, *at, *out = NULL;

    json_buf_str(&sb, MSG_PAYLOAD_SLOT);
    json_buf_str(&pb, payload);
    sl = json_buf_take(&sb);
    pl = json_buf_take(&pb);
    while (!(at = strstr(text, sl)) && strstr(text, MSG_PAYLOAD_SLOT) && strlen(sl) <= strlen(text)) {
        sl = slot_nest(sl);
        pl = slot_nest(pl);
    }
    DCHECK(at || !strstr(text, MSG_PAYLOAD_SLOT),
           "a composed message holds the payload slot at no nesting of JSON texts the composer writes");
    if (at) {
        size_t head = (size_t)(at - text);

        out = reclaim_malloc(strlen(text) - strlen(sl) + strlen(pl) + 1);
        CHECK(out, "solve: OOM placing a candidate's payload in its message");
        memcpy(out, text, head);
        strcpy(out + head, pl);
        strcat(out, at + strlen(sl));
    }
    free(sl);
    free(pl);
    return out;
}

/* Why a candidate of `e` under deliveries `dl` cannot start at the search's cut, or NULL when it can. A cut serves
   a world whose every delivered source is first read after it: the payload's own base is by construction
   (source_cut.h), and each gate's base must not have been read before the snapshot. The path's own shape is
   asked first, because it refuses a cut whether or not one was taken: `no-cut` and `shed` name a missing
   snapshot only for a path a snapshot could serve. */
static const char *cut_refusal(const Cand *e, const char *dl, const DeliveryCompose *compose) {
    const Flow *s;

    /* Named residual. Not covered: a path through drives or message acts, whose candidate is seated on the chain
       of drives and posts the composed messages from the baseline (engine_orphan_wait_seat); next diff builds the
       seat of the drives called after the cut onto an arm; absence shows as `cutRefused` naming these on a search
       whose `runwayArms` is long. */
    if (e->route_on_drive || e->chain_n) return "drive-chain";
    if (e->dl_tmpl || dl) return "message-deliveries";
    if (!e->cut) return "no-cut";
    s = source_cut_standby(e->cut);
    if (!s) return "shed";
    DCHECK(!s->orphan, "a snapshot stands on a drive — source_cut_ask answers a drive 0, so a drive takes none");
    for (int k = 0; k < e->ngate; k++) {
        const char *base = concolic_delivery_base(e->gate_src[k]);

        if (source_read_has(s, base ? base : e->gate_src[k])) return "gate-read-before-cut";
    }
    for (int k = 0; e->asks && !e->asks_settled && k < e->asks->n; k++)   /* a component a probe's run reads as the probe */
        if (source_read_has(s, e->asks->ask[k].base)) return "gate-read-before-cut";
    /* …and every gate a composition the candidate composes first may set, whatever it composes. */
    for (int k = 0; compose && k < delivery_compose_slots(compose); k++) {
        const char *src = delivery_compose_label(compose, k), *base;

        if (!src || src[0] == ASK_LABEL) continue;
        base = concolic_delivery_base(src);
        if (source_read_has(s, base ? base : src)) return "gate-read-before-cut";
    }
    return NULL;
}

/* A candidate flow of search `e` carrying `payload`, rebuilt from the baseline and standing on the frozen `path`
   (a decide_freeze_path blob, borrowed) in the account `acct` held for it, seated on the drives `chain` that
   path called. */
/* A candidate is that detecting flow's arm at its source's read, so at each door into the queue its account and
   priced decisions are what a fork of the detecting flow would carry (flow.c's fork rank-neutrality, the terms
   that live on the account or the path rather than on the code site the member stands at). Expanded at each door.
   witness_verify's seed is asked nothing here: it is no search's, and joins its sighting's account itself. A resumed
   candidate's search holds no route, so that door is not asked.
   Named residual. Not covered: a finding's re-fire (solve_seed_candidates' last loop), which stands on the fired
   flow's account and whose finding keeps no priced count. Next diff builds: Finding.fired carrying the fired
   flow's flow_assumed and flow_against_env, asked here. Absence shows as: a re-fire ranking above its search's
   other candidates on a page whose fired path rested on an assumption. */
#define DCHECK_BORN_AS_FORK(e, f)                                                                                \
    DCHECKF((f)->family == (e)->route_acct && flow_assumed(f) == flow_priced_route_assumed((e)->route_priced) && \
                flow_against_env(f) == flow_priced_route_env((e)->route_priced),                                 \
            "a candidate was born with account %s, %d assumptions and %d arms against an environment example, "  \
            "where a fork of the flow that froze its path carries that flow's account, %d and %d — a candidate "   \
            "ranked unlike that fork outranks or trails the world it replays",                                   \
            (f)->family == (e)->route_acct ? "the route's" : "another", flow_assumed(f), flow_against_env(f),     \
            flow_priced_route_assumed((e)->route_priced), flow_priced_route_env((e)->route_priced))

/* A sink candidate `f` of `e`, just seeded, takes the write its search's route ends at and the delivery its search
   holds now as its own for its life: the gates, the lead, the co-sources and the head (flow.h's `cand_write`,
   `cand_gsrc`, `cand_lead`, `cand_co`, `cand_head`), with the request its server answers (`cand_serve_url`). */
static void cand_delivery_fix(Flow *f, const Cand *e)
{
    DCHECK(f->cand_gn == 0 && f->cand_con == 0 && f->cand_lead == 0 && !f->cand_head,
           "a candidate's delivery was fixed over one it already holds");
    f->cand_write = (FlowCandWrite){ e->at.frames, e->at.path, e->route, e->end, (int)(e - g_pending) + 1, e->taken, false };
    for (int i = 0; i < e->ngate; i++) flow_gate_add(f, e->gate_src[i], e->gate_val[i]);
    /* A probe reads the tested components as input_map.h's probe: gates of its record, told by their bytes (cand_install). */
    for (int i = 0; e->asks && !e->asks_settled && cand_kind_of(e, f->cand_payload) == CAND_PROBE && i < e->asks->n; i++) {
        char *read;

        if (ask_is_gated(e, &e->asks->ask[i])) continue;
        read = input_probe_read(e->asks->ask[i].lead);
        flow_gate_add(f, e->asks->ask[i].src, read);
        free(read);
    }
    for (int i = 0; i < e->nco; i++) flow_cosource_add(f, e->co_src[i]);
    f->cand_lead = e->lead;
    if (e->url_head) {
        f->cand_head = reclaim_strdup(e->url_head);
        CHECK(f->cand_head, "solve: OOM fixing a candidate's head");
    }
    if (e->serve_url) flow_serve_set(f, e->serve_method, e->serve_url, concolic_delivery_base(e->root));
}

/* The tag of the last composition a candidate was handed (cand_compose_first): session-unique, never 0. */
static uint32_t g_compose_tag;

/* `f`, just seeded, composes a copy of `tmpl` as its own first work, before any page code (Flow `compose`); the
   copy's tag is answered, so the search can tell its composer's completion from another's. */
static uint32_t cand_compose_first(Flow *f, const DeliveryCompose *tmpl)
{
    DCHECK(f->cand_payload && !f->compose && f->fire.kind == FIRE_SINK,
           "a composition was handed to a flow that is no fresh sink candidate");
    CHECK(g_compose_tag < UINT32_MAX, "solve: the composition tags wrapped — two composers would read as one");
    f->compose = delivery_compose_copy(tmpl);
    delivery_compose_set_owner(f->compose, ++g_compose_tag);
    return g_compose_tag;
}

static Flow *seed_from_baseline(JSContext *ctx, Cand *e, void *path, FlowAcct *acct, const uint64_t *chain,
                                const uint32_t *chain_doc, const unsigned char *chain_again, int chain_n,
                                const char *payload) {
    Flow *f;

    /* A from-baseline candidate is this tool's act from its first park, so it is named before its seed grades the
       document's program loads. It joins the account of the flow that froze the path, as a cut arm joins the
       snapshot's. */
    f = flow_add_on_route(ctx, acct);
    f->cand_src     = reclaim_strdup(e->src);
    f->cand_payload = reclaim_strdup(payload);
    f->cand_unserved = 1;
    fire_target_sink_set(&f->fire, sink_name(e->sink));
    CHECK(f->cand_src && f->cand_payload, "solve: OOM seeding a candidate flow");
    /* The gates, lead and co-sources its search holds now are the ones it delivers for its life (flow.h's
       `cand_gsrc`, `cand_lead`). */
    cand_delivery_fix(f, e);
    flow_observed_class_moved(f);
    flow_seed(f);
    /* And the flow stands on the recorded path. It still re-runs the document from the baseline (the payload
       enters at the source read), but it consumes the recorded arms at each branch it re-reaches instead of
       forking over them. decide_blob_new takes its own reference on the frozen segment and replays at cursor 0,
       forking normally once the cursor runs past what the recording flow knew, which is where this candidate's
       own exploration begins. */
    {
        DCHECK(f->dec_blob == NULL && f->pin_blob == NULL && !f->started,
               "a freshly added flow already carries decision state — the re-injection install below "
               "would overwrite it and drop that segment's reference, and the flow would replay a path "
               "that is not the one it was given");
        /* The triple is one install. A flow on a recorded path must be `started`, because flow_switch_in
           routes on that bit and a never-run flow takes decide_enter, which replays from nothing and never
           reads `dec_blob`; the blob alone would be ignored, then leaked with its segment reference when
           engine.c overwrites `dec_blob` at the first suspend. The empty pin blob is the third member
           because flow_switch_in's resume branch calls concolic_pins_resume beside decide_resume, and a
           replaying flow re-derives every pin from the gates it replays. cold.c's 'f' and 'c' arms install
           the same triple for a cold-resumed candidate. */
        f->started  = 1;
        f->dec_blob = decide_blob_new((void *)decide_blob_seg(path));
        f->pin_blob = concolic_pins_blob_empty();
    }
    /* …and on the drives that path called, which a candidate re-taking bodies on its own would call in whatever
       order its takes found them, so its fire would state another path's acts. */
    if (chain_n) engine_orphan_wait_seat(f, chain, chain_doc, chain_again, chain_n);
    return f;
}

/* A candidate flow of search `e` carrying `payload`, standing on the path its detection froze, under the
   deliveries `dl` (flow_deliveries_text's format) or, for NULL, variant `v` of the search's composed messages
   with the payload in its slot. Where the search's cut serves it, the candidate is an arm of the snapshot
   standing before the source's first read, joins the snapshot's family as a fork does (engine_cut_arm) and
   replays the frozen path from there; otherwise it re-runs the document from the baseline and replays the path
   from its start in the account of the flow that froze it (flow_add_on_route). Where `compose` (borrowed) is
   given, the candidate composes a copy of it as its first work, and its tag is written at `*tag`. */
static Flow *seed_on_path(JSContext *ctx, Cand *e, const char *payload, const char *dl, int v,
                          const DeliveryCompose *compose, uint32_t *tag) {
    Flow *f;
    const char *why;

    DCHECK(e->reinject != NULL,
           "a candidate is being seeded for a search that holds no re-injection point — both "
           "doors onto a search freeze the path of the flow standing at its sink before anything "
           "can be queued against it, so a payload list with no path behind it belongs to an "
           "entry that acquired breakouts without either a detection or a witness");
    why = cut_refusal(e, dl, compose);
    if (!why) {
        f = engine_cut_arm(ctx, source_cut_standby(e->cut), e->reinject, e->deliv_log);
        engine_perform_route_owed(f, e->op_log, e->op_at, e->op_sent, e->op_n);
        engine_join_route_owed(f, &e->journal);
        act_replay_route_owed(f, &e->person);
        f->cand_src     = reclaim_strdup(e->src);
        f->cand_payload = reclaim_strdup(payload);
        f->cand_unserved = 1;
        fire_target_sink_set(&f->fire, sink_name(e->sink));
        CHECK(f->cand_src && f->cand_payload, "solve: OOM seeding a candidate flow");
        cand_delivery_fix(f, e);
        flow_observed_class_moved(f);
        /* It stands at the read its runway leads to, so none is left: ranked by the slots it holds, it would wait
           behind an older route's candidate that is still to run the page up to there. */
        if (e->reinject_len > 0) flow_observe_replay(f, e->reinject_len, e->reinject_len);
        e->cut_seeded++;
        flow_priced_take_route(f, e->route_priced);
        DCHECK_BORN_AS_FORK(e, f);
        if (compose) *tag = cand_compose_first(f, compose);
        return f;
    }
    e->cut_why = why;
    f = seed_from_baseline(ctx, e, e->reinject, e->route_acct, e->chain, e->chain_doc, e->chain_again, e->chain_n,
                           payload);
    engine_perform_route_owed(f, e->op_log, e->op_at, e->op_sent, e->op_n);
    engine_join_route_owed(f, &e->journal);
    act_replay_route_owed(f, &e->person);
    flow_priced_take_route(f, e->route_priced);
    DCHECK_BORN_AS_FORK(e, f);
    if (dl) flow_deliveries_parse(f, dl);
    else if (e->dl_tmpl) {
        char *chosen;
        int nvar;

        chosen = dl_variant(e->dl_tmpl, v, &nvar);
        flow_deliveries_parse(f, chosen);
        free(chosen);
        for (int i = 0; i < f->cand_dn; i++) {
            char *placed = slot_place(f->cand_dval[i], payload);

            if (!placed) continue;
            free(f->cand_dval[i]);
            f->cand_dval[i] = placed;
        }
    }
    if (compose) *tag = cand_compose_first(f, compose);
    return f;
}

int solve_seed_candidates(JSContext *ctx) {
    int added = 0;
    const int ready = seeds_ready();

    for (int k = 0; ready && k < g_seed_n; k++) {
        Cand *e = &g_pending[g_seed_q[k]];
        /* Asked again here: between a breakout's append and its seeding another candidate of the same search can fire,
           close it, and release the path the install below reads. */
        if (!search_pending(e) || !search_ready(e)) continue;
        if (e->tried == 0) e->seeded_at = engine_work_retired();
        for (; e->seeded < e->npl && !asks_awaited(e); e->seeded++, e->seeded_var = 0) {
            Flow *f;
            int nvar = 1, v;
            /* Withdrawn: this search's own measurement has since contradicted this spelling, so it does not
               become a flow. queue_derived asks deliverability at push time and the table narrows afterwards
               (observe_delivery), so an escape built while everything delivered can stay in `pl` after its
               permission is gone; seeded, it would cost a whole document re-run that can only arrive
               transformed. This prunes a contradicted arm and is not a bound: the one question is whether
               a delivery run contradicts these bytes arriving. An entry holds no byte awaiting its measurement
               (queue_derived pushes only deliverable bytes) and a measured byte only narrows, so a withdrawal is
               permanent and the cursor stays a cursor.
               The entry stays in `pl`, so the report can say an escape was built and withdrawn (`withdrawn`).
               Probes are never withdrawn: the delivery probe is built from the very bytes in question and the
               context probe is ASCII alphanumeric, so both are measurements rather than attacks. */
            if (e->pl[e->seeded].kind == CAND_ESCAPE &&
                !solve_delivered_ok(&e->deliv, e->pl[e->seeded].bytes)) continue;
            if (e->dl_tmpl) free(dl_variant(e->dl_tmpl, 0, &nvar));
            /* One run per origin variant: the fire decides which origin a check admits. The first candidate of a
               route with compositions composes them. */
            for (v = e->seeded_var; v < nvar && !e->compose_tag; v++) {
                ConcolicCompose *c = e->around && !e->url_head
                    ? concolic_compose_payload(e->around, e->root, e->pl[e->seeded].bytes, e->lead) : NULL;
                DeliveryCompose *own = c ? delivery_compose_beside(e->compose, c) : NULL;
                uint32_t mine = 0;   /* the route is composed: nothing waits on what this one composes */

                f = seed_on_path(ctx, e, e->pl[e->seeded].bytes, NULL, v, own ? own : e->compose,
                                 e->compose ? &e->compose_tag : &mine);
                if (own) delivery_compose_free(own);
                /* The other side of the withdrawal, asserted where the cost is taken: this is where a payload
                   becomes a document re-run, so a route into flow creation that skips the check above crashes
                   here instead of quietly spending the run. */
                DCHECK(e->pl[e->seeded].kind == CAND_PROBE || solve_delivered_ok(&e->deliv, f->cand_payload),
                       "a candidate flow was created for a payload this search has OBSERVED cannot reach its sink — "
                       "the delivery table narrows after a breakout is queued, so deliverability asked once at the "
                       "derivation is a constraint that has expired by the time the flow is made, and this run can "
                       "only end with the candidate arriving transformed at its own sink");
                added++;
                g_cands_seeded++;
                e->tried++;
            }
            if (e->compose_tag) {
                if (v < nvar) { e->seeded_var = v; break; }
                e->seeded++;
                e->seeded_var = 0;
                break;
            }
        }
        /* A fire's verification: the same path and payload with the fire's message compositions delivered, so
           its own fire, if it comes, is under messages a sender reproduces; the other bases' heads its path
           filed facets on composed first. Seeded once the route's own compositions are, which its first payload,
           a probe that is never withdrawn, composes. */
        for (; !e->compose && e->vf_seeded < e->nvf; e->vf_seeded++) {
            Flow *f = seed_on_path(ctx, e, e->vf[e->vf_seeded].payload, e->vf[e->vf_seeded].dl, 0,
                                   e->vf[e->vf_seeded].compose, &e->vf[e->vf_seeded].tag);

            if (e->vf[e->vf_seeded].head) {
                DCHECK(!f->cand_head, "a verification of a payload's own head was seeded with its route's");
                f->cand_head = reclaim_strdup(e->vf[e->vf_seeded].head);
                CHECK(f->cand_head, "solve: OOM seeding a verification's head");
            }
            added++;
            g_cands_seeded++;
            e->tried++;
        }
        DCHECK(e->npl > 0 || e->tried > 0,
               "a detected sink has neither a candidate to run nor a run behind it — its class opened no "
               "search for it, so it would be reported as parked forever with nothing ever tried");
    }
    /* A re-fire: the one member each queued recipe is. */
    for (int i = 0; i < g_refires_n; i++)
        if (!g_refires[i].seeded) { refire_seed(ctx, &g_refires[i]); added++; }
    if (g_seeds_released) seeds_moved();
    g_seeds_released = 0;
    return added;
}

/* This search's bytes just entered the page's own program: the report's bottom rung, written from the one site
   that can state it, the source read, which is strictly before every sink. It is the report's copy of the
   event flow_observe_rung records as FLOW_RUNG_DELIVERED, and the two are separate quantities: the flow's rung
   is the comparator (monotone, per flow, re-earned across a park), while this is a count on the search that
   orders nothing and outlives its flows. No credit: a rung is paid nothing (Cand). CHECKs, because the flow's
   source and sink are dereferenced immediately. */
void solve_observe_substitution(Flow *f) {
    Cand *e;

    CHECK(f != NULL && f->cand_src != NULL && f->fire.kind == FIRE_SINK,
          "solve: an @S substitution was performed for a flow carrying no source or no sink class — a search "
          "is the pair, and both are dereferenced immediately below, so a flow holding half of one is a "
          "candidate assembled outside solve_seed_candidates and solve_resume_candidate");
    e = flow_search(f);
    CHECK(e != NULL,
          "solve: an @S substitution was performed for a search this session has no entry for — a candidate "
          "exists only because detection opened one and a cold-resumed one re-registers before it runs an "
          "opcode, so an absent entry is a search dropped under a live flow");
    /* The link below `substituted`: a substitution happens at a candidate's own source read, which a flow reaches
       only while it holds the thread, the switch-in solve_flow_begin counts. So `substituted:D` over `turns:0` is
       `turns` counting something other than this search's flows. Written out rather than shared with
       learn_witness's identical assert, because a DCHECK stamps the line it is written at. */
    DCHECK(e->turns > 0,
           "an @S candidate performed its substitution for a search the scheduler reports it has never given "
           "a turn to — solve_flow_begin raises `turns` at every switch-in of a candidate flow, and a flow "
           "reaches its own source read only while it holds the thread, so `turns` is not counting the flows "
           "that do this search's work and `turns:0` would be read as WFQ starvation for a search that ran");
    e->substituted++;
}

/* Take the runway reading at the two seams this file has: the switch-in (solve_flow_begin, where `turns` is
   counted) and the finish (solve_flow_end). Flow.cand_replay moves inside dec_replay arm by arm, which this
   file neither calls nor is called back from; the ratchet makes sparse samples add up to the search's furthest,
   since the per-flow value only rises. It reads the field and not flow_distance, which is the whole comparator,
   so this file does not re-derive another component's arithmetic.
   Named residual: not covered — the runway a candidate walks after its last switch-in when it is then parked or
   still live at emission, since engine.c routes no solve-side switch-out seam; next diff — take the reading
   where flow.c already has it, flow_observe_replay(Flow *, long consumed, long total); absence shows as a
   `runwayPerMille` that under-reads a search whose flows are long-lived and rarely switched, never one that
   over-reads. */
static void observe_runway(Cand *e, const Flow *f) {
    int pm;

    DCHECK(f->cand_replay >= 0.0 && f->cand_replay <= 1.0,
           "an @S candidate's runway position is not a fraction of its own recorded path — flow.c's "
           "flow_observe_replay asserts [0,1] at every write and flow_observe_rung pins it to exactly 1.0 at "
           "the delivery, so a value outside that range is the ladder's bottom rung carrying something other "
           "than the fraction this record is about to publish as one");
    pm = (int)(f->cand_replay * 1000.0 + 0.5);
    if (pm > e->replay_pm) e->replay_pm = pm;
    /* And the pair, ratcheted on itself: `pm` is rounded, so riding its condition would drop a best of 3/8000.
       Cross-multiplied, so the comparison is exact and no float is stored: with both denominators positive,
       a/b > c/d is a*d > c*b. `of == 0` means no reading yet on either side, and is tested rather than left to
       make a product of zero decide. */
    DCHECK(f->cand_replay_of >= 0 && f->cand_replay_arms >= 0 &&
           f->cand_replay_arms <= f->cand_replay_of,
           "an @S candidate's runway pair is not a position on its own path — flow_observe_replay writes the "
           "two together from one sample and asserts `consumed <= total` at the write, so a numerator past its "
           "denominator here is a pair assembled out of two different moments and the fraction it makes would "
           "be published as a replay that walked further than the path it was walking");
    DCHECK(f->cand_replay_of <= 0x3fffffff && e->replay_of <= 0x3fffffff &&
           f->cand_replay_arms <= 0x3fffffff && e->replay_arms <= 0x3fffffff,
           "a runway pair is large enough that the cross-multiplication below could overflow — the products "
           "are formed in long long and are safe to a billion each, so a value past that is not a decision "
           "vector's length but a field that has been written by something other than the one sample that "
           "owns it");
    if (f->cand_replay_of != 0 &&
        (e->replay_of == 0 ||
         (long long)f->cand_replay_arms * (long long)e->replay_of >
         (long long)e->replay_arms * (long long)f->cand_replay_of)) {
        e->replay_arms = f->cand_replay_arms;
        e->replay_of   = f->cand_replay_of;
    }
}

/* Install the incoming flow's candidate state on every switch-in, unconditionally: a flow with no candidate
   installs "no candidate". The substitution mirrors the running flow rather than being a bracket someone opens
   and closes, so a candidate's payload and endpoint suppression cannot leak into an ordinary flow scheduled
   after it, which would read the attacker's concrete string where its concolic source belongs. */
static void cand_install(Flow *f) {
    const char *root = NULL, *head = NULL;
    const Cand *rc = NULL;
    char *const *gsrc = NULL, *const *gval = NULL, *const *ghead = NULL;
    int ngate = 0, lead = 0;

    /* A sink candidate is delivered through its search's root, its search's gates beside it; a witness
       verification is no search's, and its identity is a declared delivery root (endpoint.c's witness_payload,
       witness_marked_delivery), delivered through that root's transforms as a candidate is, with every further
       source its delivery sets as a gate. A flow still composing its delivery delivers nothing yet: it runs no
       page code until solve_flow_composed has installed it. */
    const int composing = f && f->compose;

    if (composing) {
        DCHECK(f->cand_src, "a flow composes a delivery it is no candidate to deliver");
    } else if (f && f->cand_src && f->fire.kind == FIRE_SINK) {
        rc = flow_search(f);

        DCHECK(rc != NULL && rc->root != NULL, "a candidate flow was switched in whose search holds no root");
        root = rc ? rc->root : NULL;
        head = f->cand_head;
        /* Its own gates, lead and co-sources, fixed at its seed: the search's grow as its candidates run (a fire
           under a pin it did not deliver, a lead learned from a run), and a candidate in flight reading them anew
           at its next switch-in would read one source as two values in one world. */
        lead = f->cand_lead;
        gsrc = f->cand_gsrc;
        gval = f->cand_gval;
        ngate = f->cand_gn;
    } else if (f && f->cand_src && f->fire.kind == FIRE_REQUEST) {
        root = f->cand_src;
        head = witness_verify_head(fire_target_key(&f->fire));
        ngate = witness_verify_gates(fire_target_key(&f->fire), &gsrc, &gval, &ghead);
    }
    concolic_set_candidate(f && f->cand_payload && !composing ? f->cand_src : NULL, root,
                           f && !composing ? f->cand_payload : NULL, head, lead);
    concolic_set_deliveries(f && !composing ? f->cand_dsrc : NULL, f && !composing ? f->cand_dval : NULL,
                            f && !composing ? f->cand_dn : 0);
    /* The gates that are the probe are put last, and the page reads those components as unknowns the probe is the example of. */
    {
        int probes = 0;

        for (int i = 0; rc && i < ngate - probes;) {
            const int last = ngate - 1 - probes;
            char *s = f->cand_gsrc[i], *v = f->cand_gval[i];

            if (!input_is_probe(v)) { i++; continue; }
            f->cand_gsrc[i] = f->cand_gsrc[last]; f->cand_gsrc[last] = s;
            f->cand_gval[i] = f->cand_gval[last]; f->cand_gval[last] = v;
            probes++;
        }
        ngate -= probes;
        if (rc) f->cand_write.probes = probes > 0;
        if (probes && !rc->asks && !rc->reinject) g_pending[rc - g_pending].asks = input_probe_new();
        concolic_set_probed(gsrc ? gsrc + ngate : NULL, probes, probes && f->cand_write.taken == rc->taken ? rc->asks : NULL);
    }
    concolic_set_gates(gsrc, gval, ghead, ngate);
    concolic_set_cosources(rc ? f->cand_co : NULL, rc ? f->cand_con : 0);
    endpoint_suppress(f && f->cand_src ? 1 : 0);
}

/* The template `tmpl` with the one candidate `val` (JSON) at the origin source `src`, malloc'd; consumes `tmpl`. */
static char *template_with_origin(char *tmpl, const char *src, const char *val) {
    JsonBuf b = { 0 };
    const char *s, *x;
    size_t sn, xn, n = strlen(src);
    char head[48], *out;
    int placed = 0;

    for (const char *p = tmpl; *p;) {
        const char *at = p;

        dl_field(&p, &s, &sn);
        dl_field(&p, &x, &xn);
        if (sn <= n || memcmp(s, src, n) || s[n] != '#') { json_buf_raw_n(&b, at, (size_t)(p - at)); continue; }
        if (placed++) continue;
        snprintf(head, sizeof head, "%zu:", n + 2);
        json_buf_raw(&b, head);
        json_buf_raw(&b, src);
        snprintf(head, sizeof head, "#0%zu:", strlen(val));
        json_buf_raw(&b, head);
        json_buf_raw(&b, val);
    }
    DCHECKF(placed > 0, "an origin was composed for `%s`, a message its search's template does not post", src);
    free(tmpl);
    out = json_buf_take(&b);
    CHECK(out, "solve: OOM placing a composed origin");
    return out;
}

/* The origin `v` its candidate composed for the message source `src`: what the message is posted from. */
static void cand_origin_composed(Flow *f, Cand *e, int route, const char *src, const char *v) {
    const char *host = strstr(v, "://");
    JsonBuf b = { 0 };
    char *val;

    DCHECKF(host && concolic_host_domain(host + 3), "the origin `%s` composed for a message names no domain", v);
    if (!host || !concolic_host_domain(host + 3)) return;
    json_buf_str(&b, v);
    val = json_buf_take(&b);
    CHECK(val, "solve: OOM spelling a composed origin");
    flow_delivery_replace(f, src, val);
    if (route && e->dl_tmpl) e->dl_tmpl = template_with_origin(e->dl_tmpl, src, val);
    free(val);
}

/* What a sink candidate's composition sets (cand_compose_first): its head and each other base's head as its
   own, and, where it is the composer its search awaits on this route, the search's too, so every candidate
   seeded after delivers them; a stale composer (its route released, or a record from another session) composes
   for its own world only. A verification's candidate with a base whose facets admit no value has nothing to
   verify, so its composition is its measurement and it retires. */
static void cand_composed(Flow *f) {
    Cand *e = flow_search(f);
    DeliveryCompose *dc = f->compose;
    uint32_t tag = delivery_compose_owner(dc);
    int route, vfk = -1, refused = 0, origins = 0, origin = 0;

    CHECK(e != NULL, "solve: a candidate composed for a search this session has no entry for");
    route = tag && e->compose && tag == e->compose_tag;

    for (int k = 0; tag && !route && k < e->nvf && vfk < 0; k++)
        if (e->vf[k].tag == tag) vfk = k;
    for (int i = 0; i < delivery_compose_slots(dc); i++) {
        const char *src = delivery_compose_label(dc, i);
        char *v = delivery_compose_take(dc, i, src == NULL);

        if (!src) {
            if (!v) continue;   /* the slot delivers nothing, or the one before it did */
            DCHECK(!f->cand_head && vfk < 0, "a candidate composed a head over the one it was seeded with");
            f->cand_head = v;
            if (route && !concolic_head_is_payloads(v)) {
                e->url_head = reclaim_strdup(v);
                CHECK(e->url_head, "solve: OOM learning a route's head");
            }
            continue;
        }
        if (src[0] == ASK_LABEL) {   /* a tested value's text: the search's own, on the route that asked for it */
            InputPiece *p = route ? ask_piece(e, src) : NULL;

            if (p && !p->composed) p->composed = v;
            else free(v);
            continue;
        }
        if (flow_delivery_of(f, src)) {   /* a message's origin: no gate, but what that message is posted from */
            origins += !delivery_compose_fallback(dc, i);
            if (v) { cand_origin_composed(f, e, route, src, v); origin++; }
            free(v);
            continue;
        }
        /* A base the candidate's own gates already decide takes the gate's bytes; whether its facets admit a
           value says nothing about the world it delivers. */
        if (gates_decide_base(f->cand_gsrc, f->cand_gn, src)) { free(v); continue; }
        if (!v) { refused = 1; continue; }
        flow_gate_add(f, src, v);
        if ((route || vfk >= 0) && !gates_decide_base(e->gate_src, e->ngate, src)) gate_learn(e, src, v, 1);
        free(v);
    }
    if (route) {
        delivery_compose_free(e->compose);
        e->compose = NULL;
        e->compose_tag = 0;
        seeds_moved();
    }
    if (vfk >= 0 && refused) f->cand_measured = 1;
    /* Named residual. Not covered: another path to the same write, whose check admits an origin this one's does not,
       is not taken as the search's route once this one is. Next diff builds: the capture of a route whose origins'
       compositions differ (concolic_compose_ident). Absence shows as: a search that states `origin-not-ownable` on a
       page where another listener state admits one. */
    if (origin < origins) {
        f->cand_measured = 1;
        if (route) e->origin_none = 1;
    }
}

void solve_flow_composed(Flow *f) {
    DCHECK(f != NULL && f == flow_running() && f->compose && f->cand_src && f->fire.kind != FIRE_NONE,
           "a composed delivery was installed for no switched-in flow composing one");
    if (f->fire.kind == FIRE_REQUEST) witness_verify_composed(f);
    else cand_composed(f);
    delivery_compose_free(f->compose);
    f->compose = NULL;
    cand_install(f);
}

void solve_flow_begin(Flow *f) {
    cand_install(f);
    /* A witness verification substitutes and suppresses like a sink candidate and is no search's: its sinks
       take the exploration arm, which detect_sink then declines. */
    if (f && f->fire.kind == FIRE_REQUEST) {
        DCHECK(f->cand_src, "a witness verification flow carries no substitution");
        f->cand_verifying = 0;
        return;
    }
    if (f && f->cand_src) {
        f->cand_verifying = 1;
        /* The search is given a turn, counted at the one point a candidate of it is about to execute. Beside
           `tried` (seeded) and `reached` (arrived) it separates a search the WFQ has never served from one whose
           flows ran and fell short of the sink. It counts switch-ins, not distinct flows: a candidate preempted
           and resumed twenty times has had twenty turns. */
        Cand *e = flow_search(f);
        DCHECK(e != NULL,
               "a candidate flow was switched in for a sink search this session has no entry for — a candidate "
               "exists only because detection opened one, and a cold-resumed one re-registers before it runs "
               "(solve_resume_candidate), so an absent entry means the search was dropped under a live flow");
        /* The link below this rung: both doors raise `tried` before a flow can be picked (solve_seed_candidates at
           creation, solve_resume_candidate during the cold rebuild), so a switch-in over `tried:0` is a third door.
           A withdrawn record is no exception: the same refusal makes cold.c drop `cand_src`, so it never reaches
           here as a candidate. */
        DCHECK(!e || e->tried > 0,
               "an @S candidate flow was switched in for a search that reports no candidate seeded — both "
               "doors into a candidate raise `tried` before the flow is reachable by the pick, so a turn "
               "standing over `tried:0` is a candidate assembled outside them and the parked card is about "
               "to report turns with nothing behind them");
        if (e) e->turns++;
        if (e && f->cand_unserved) { e->served++; f->cand_unserved = 0; }
        /* A candidate of a fired search stands at no fitness (flow_retire_fitness), whatever door made it. */
        if (e && search_solved(e)) flow_retire_fitness(f);
        /* And one whose search nothing can add to ends at its next step, with every timeline it left: a row it forked
           before its fire would open the page again, fire again and leave another. A re-fire is the person's ask. */
        if (e && search_exhausted(e) && !f->cand_refire && !f->compose) flow_settled(f);
        /* And the runway this candidate had walked when it last held the thread, taken with `turns` because the two
           are one reading: `turns` says the WFQ gave this search the thread, this says how far it got. Samples are
           taken here and at the finish only, so a flow switched in once contributes the zero it had before it ran.
           Read the zero against `turns` and `tried` (both emitted), on a log's last @S line rather than on every
           census line: `turns > tried` means some flow was sampled after a whole turn, so a zero beside it is a
           refusal at the first arm; `turns == tried` means every flow was sampled before it ran; `turns < tried`
           means some seeded candidate never ran, and that mix is neither. The frontier census's `distMax` cannot
           answer this: it is a max over every member, so one search at a full replay pins it. Sampled before the
           quantum, so it states runs that have happened. */
        if (e) observe_runway(e, f);
    }
}

/* A candidate of `e` is gone. The routes that rest on what no attacker does wait for the last one of those that do not
   (search_seeds_from). */
/* Every candidate of `e` has ended with nothing fired, under a probe that took none of them to the write or under the texts
   it proposed: they were wrong, or the write runs no payload, which only a run of the path as it was taken tells, and what
   that run lacks is then stated. So the search runs once more without them. */
static void asks_withdraw(Cand *e) {
    int first = 0;

    if (!e->asks || (e->asks_settled && !e->asks_gated) || search_solved(e) || e->nmissing || !e->reinject ||
        (search_pending(e) && !asks_awaited(e)) || e->compose_tag || cand_live(e) > 0)
        return;
    if (e->path_probed) { cand_route_release(e); return; }
    if (e->asks_settled) {
        for (int i = 0; i < e->asks->n; i++) gate_drop_base(e, e->asks->ask[i].src);
        while (first < e->npl && e->pl[first].kind != CAND_ESCAPE) first++;
        if (first == e->npl) first = 0;
    } else if (asks_awaited(e)) first = e->seeded;
    e->asks_settled = 1;
    e->asks_gated = 0;
    input_probe_settle(e->asks);
    e->seeded = first;
    e->seeded_var = 0;
    seeds_file(e);
}

static void cand_gone(Cand *e) {
    if (e->worth.rests == 0 && cand_live(e) == 0) seeds_moved();
    asks_withdraw(e);
}

/* A candidate flow finished. The fire is recorded at the marker (js_x9), where the proof happens, and not here,
   because a flow owes nobody completion. The globals are not cleared: the next switch-in installs the next
   flow's state, and clearing in two places is how an asymmetry gets in. */
void solve_flow_end(Flow *f) {
    if (!f || !f->cand_src || f->fire.kind == FIRE_REQUEST) return;   /* a verification is no search's; see solve_flow_begin */
    if (f->cand_refire && !f->cand_refire_left) refire_path_left(f, "the member's run ended without the fire");
    /* The last runway reading this candidate will offer, which switch-in sampling cannot take for a flow that
       holds the thread from its final switch-in to its end. Taken before `cand_verifying` is cleared. */
    Cand *e = flow_search(f);
    DCHECK(e != NULL,
           "a candidate flow ended for a sink search this session has no entry for — a candidate exists only "
           "because detection opened one and a cold-resumed one re-registers before it runs an opcode, so an "
           "absent entry here is the search having been dropped under a flow that was still running it, and "
           "the runway this candidate walked is about to be lost with it");
    if (e) {
        observe_runway(e, f);
        /* And the finish itself, counted here because this is the only site: `tried` is the ask and `substituted`
           the outcome at the source read, and only this tells a candidate the path turned away from one still on
           its way. `ends` counts flow finishes and `tried` counts seeds, and a candidate session is a tree of
           flows whose arms each finish here, so no comparison of the two is assertable; what is asserted is the
           one-unit half, that a seed exists. A withdrawn record never reaches this line, because the same refusal
           drops `cand_src`. It is a DCHECKF so a failure names its arm: `cand_verifying` 0 is a flow that already
           passed this seam, a double finish. The numbers come first and the page-chosen source identity last,
           because the composer truncates a bounded body and only the page's bytes may be lost. */
        DCHECKF(e->tried > 0,
                "an @S candidate flow ended for a search that has seeded none — `tried` is raised by both "
                "doors BEFORE a flow can be picked (solve_seed_candidates at the creation, "
                "solve_resume_candidate during the cold rebuild) and a withdrawn record never reaches this "
                "line because the same refusal drops `cand_src`, so this flow carries a candidate identity "
                "that came from neither door. tried=%d ends=%d resumed=%d withdrawn=%d seeded=%d "
                "payloads=%d turns=%d verifying=%d sink=%s src=\"%s\"",
                e->tried, e->ends, e->resumed, e->resumed_withdrawn, e->seeded, e->npl, e->turns,
                f->cand_verifying,
                f->fire.kind == FIRE_SINK ? f->fire.sink : "(null)", e->src ? e->src : "(null)");
        DCHECK(!f->cand_unserved, "a candidate finished that no switch-in served");
        e->ends++;
        cand_gone(e);
    }
    f->cand_verifying = 0;
}

/* The search a sink candidate flow belongs to, or NULL for a flow that is none's (no substitution, or a witness
   verification). A flow carrying a sink substitution belongs to a search this session holds: detection or a
   resume opened it before the flow could exist. */
static Cand *flow_search(const Flow *f) {
    Cand *e;

    if (!f->cand_src || f->fire.kind != FIRE_SINK) return NULL;
    CHECK(f->cand_write.search > 0 && f->cand_write.search <= g_pending_n,
          "a sink candidate flow names no search of this session — the flow carries a substitution neither door made");
    e = &g_pending[f->cand_write.search - 1];
    DCHECK(!strcmp(e->src, f->cand_src) && e->sink == sink_class_of_name(fire_target_sink(&f->fire)) &&
               e->at.frames == f->cand_write.frames && e->at.path == f->cand_write.path &&
               e->route == f->cand_write.route,
           "a candidate's search is another source's, sink class's or write's than the candidate's own");
    return e;
}

int solve_candidate_short_of_write(const Flow *f) {
    Cand *e = flow_search(f);

    return e && e->at.frames > 0 && !f->cand_at_write;
}

void solve_candidate_left(const Flow *f) {
    Cand *e = flow_search(f);

    if (e && e->reinject && e->taken == f->cand_write.taken && solve_candidate_short_of_write(f))
        e->worth.kind = ROUTE_LEFT;
}

void solve_flow_forked(const Flow *sib) {
    Cand *e = flow_search(sib);

    if (e) e->forked++;
}

void solve_flow_retired(const Flow *f) {
    Cand *e = flow_search(f);

    /* A search waiting on its composer would wait on a member that is gone. */
    DCHECK(!f->compose, "a flow retired while composing its delivery — it runs no page code until composed, so "
                        "nothing it did retired it");
    if (f->cand_refire && !f->cand_refire_left)
        refire_path_left(f, f->delivery_contradicted ? "the delivery contradicted an arm of the recipe's path"
                            : f->cand_measured       ? "the member's bytes reached its write and did not escape"
                                                     : "the member's timeline was retired");
    if (!e) return;
    DCHECK(!f->cand_unserved, "a candidate retired that no switch-in served — a retirement is a step's outcome, "
                              "so this birth left by an exit the drain record does not count");
    if (f->delivery_contradicted) e->contradicted++;
    else if (f->cand_measured)    e->measured++;
    else                          e->retired++;
    cand_gone(e);
}

/* ── @S JSON emit, written with core/json_buf.h ── Does (class, source) have a fire-verified finding? The
   parked emit skips those. */
static int solved(int cls, const char *src) {
    for (int i = 0; i < g_sinks_n; i++)
        if (g_sinks[i].cls == cls && same_source(g_sinks[i].source, src)) return 1;
    return 0;
}

/* Which declared bytes a run actually saw arrive: the measured half of the constraint, beside the declared one.
   Equal sets mean the page decodes its own fragment and every escape is open; an empty set beside a full
   declaration means the source's transform is the whole failure. Answers NULL where there is nothing to say: a
   source with no percent-encode set has no byte in question, and a search whose delivery probe has found no
   token has taken no measurement, so the permissive initial table is never emitted as one. */
static const char *cand_delivers(const Cand *e, char *buf, size_t n) {
    const char *enc = e->root ? concolic_source_encodes(e->root) : NULL;
    size_t o = 0, i;

    if (!e->deliv_seen || !enc || !*enc) return NULL;
    CHECK(strlen(enc) < n,
          "solve: a source's percent-encode set does not fit the buffer the measured half is written into — "
          "the measured set is a SUBSET of the declaration, so a declaration that does not fit means the "
          "report is about to state a truncated constraint as the whole of one");
    for (i = 0; enc[i]; i++) if (e->deliv.ok[(unsigned char)enc[i]]) buf[o++] = enc[i];
    buf[o] = 0;
    return buf;
}

/* `deliveryProbed`, written the same way into both entry shapes: how many times the search's delivery probe
   reached a sink. `sourceDelivers` is gated on `deliv_seen`, so its absence is read with this count — "the
   probe has not run" against "it ran and the page destroyed every token" — and a fired finding's measured set
   is the constraint its PoC was built under, so it carries the count too. Absent for a search with no delivery
   probe (cand_has_delivery_probe). A measured set implies a probe that arrived, because observe_delivery counts
   the arrival before it looks for a token. */
/* `originCandidates`: each origin source of a search's message template (Cand.dl_tmpl) with the origins its
   candidate runs deliver, in variant order, as `[{"source":..,"origins":[..]}]`. The template writes one source's
   keys `#0`..`#n-1` in a row (act_list_message_deliveries), asserted here. Nothing for a template whose messages
   carry no composed origin. */
static void emit_origin_candidates(JsonBuf *b, const char *tmpl) {
    const char *p, *s, *x, *open = NULL;
    size_t sn, xn, open_n = 0;
    int next = 0;

    for (p = tmpl; *p;) {
        const char *hash;
        size_t base;
        int k;

        dl_field(&p, &s, &sn);
        dl_field(&p, &x, &xn);
        hash = memchr(s, '#', sn);
        if (!hash) continue;
        base = (size_t)(hash - s);
        k = dl_key_variant(s, sn, hash);
        if (k == 0) {
            json_buf_raw(b, open ? "]}," : ",");
            if (!open) { json_buf_key(b, "originCandidates"); json_buf_raw(b, "["); }
            json_buf_raw(b, "{"); json_buf_key(b, "source"); json_buf_str_n(b, s, base);
            json_buf_raw(b, ","); json_buf_key(b, "origins"); json_buf_raw(b, "[");
            open = s; open_n = base;
        } else {
            DCHECK(open && open_n == base && !memcmp(open, s, base) && k == next,
                   "a message template's origin keys for one source are not written as #0..#n-1 in a row");
            json_buf_raw(b, ",");
        }
        json_buf_raw_n(b, x, xn);
        next = k + 1;
    }
    if (open) json_buf_raw(b, "]}]");
}

static void emit_delivery_probed(JsonBuf *b, const Cand *e) {
    char t[32];
    int has = cand_has_delivery_probe(e);

    DCHECK(!e->deliv_seen || (has && e->deliv_runs > 0),
           "an @S search reports a delivered byte observed while it holds no delivery probe or its probe has "
           "never reached a sink — observe_delivery counts the arrival before it looks for a single token, so "
           "a byte learned without one is a second door into the delivery table, and `sourceDelivers` would be "
           "a constraint no run of this search measured");
    if (!has) return;
    json_buf_raw(b, ","); json_buf_key(b, "deliveryProbed");
    snprintf(t, sizeof t, "%d", e->deliv_runs); json_buf_raw(b, t);
}

/* A list of sender pins as `[{"principal":..,"equals":..,"kind":..,"loose":B[,"subject":..]}]`, in capture
   order, after the caller has written its key. `subject` is absent exactly where the compared value owned no
   identity (concolic.h). */
static void emit_sender_pins(JsonBuf *b, const SenderPins *sp) {
    DCHECK(sp->n > 0 && sp->row != NULL, "a sender list was emitted with no rows — its key is written only "
                                         "where some path pinned a principal");
    json_buf_raw(b, "[");
    for (int i = 0; i < sp->n; i++) {
        const SenderPin *r = &sp->row[i];
        if (i) json_buf_raw(b, ",");
        json_buf_raw(b, "{"); json_buf_key(b, "principal"); json_buf_str(b, r->principal);
        json_buf_raw(b, ","); json_buf_key(b, "equals"); json_buf_str(b, r->pin.tok);
        json_buf_raw(b, ","); json_buf_key(b, "kind");
        json_buf_str(b, concolic_lit_report_name((ConcolicLit)r->pin.kind));
        json_buf_raw(b, ","); json_buf_key(b, "loose"); json_buf_raw(b, r->pin.loose ? "true" : "false");
        if (r->pin.subject) { json_buf_raw(b, ","); json_buf_key(b, "subject"); json_buf_str(b, r->pin.subject); }
        json_buf_raw(b, "}");
    }
    json_buf_raw(b, "]");
}

/* The senders a parked search waits on, `[[pin,..],..]`: each inner list the pins one path needs together. */
static void emit_sender_demand(JsonBuf *b, const SenderDemand *d) {
    json_buf_raw(b, "[");
    for (int i = 0; i < d->n; i++) {
        if (i) json_buf_raw(b, ",");
        emit_sender_pins(b, &d->set[i]);
    }
    json_buf_raw(b, "]");
}

/* The source's declared browser delivery, written the same way into both entry shapes: `sourceEncodes` is what a
   breakout had to survive and `sourceDelivers` what a run measured, while `delivery` and `deliveryPrefix` are
   what a reproduction must perform. Asked with the root, not the injection identity, because the registry
   matches only declared sources. A root with neither a delivery nor a precondition writes neither; a fired PoC
   always has one (record_sink asserts it), so that silence is a parked search over a source no component
   declares. A missing root is not that fact, which is why it is asserted. The search comes too, for what its path demanded of an attacker's principal. */
/* The message routes (attacker_window_routes) beside a cross-document-message delivery; an empty list is the
   target's response refusing both, and the PoC is not attacker-deliverable. */
static void emit_message_routes(JsonBuf *b, JSContext *ctx) {
    bool frame, opener;

    attacker_window_routes(ctx, &frame, &opener);
    json_buf_raw(b, ","); json_buf_key(b, "messageRoutes"); json_buf_raw(b, "[");
    if (frame) json_buf_str(b, "frame");
    if (opener) { if (frame) json_buf_raw(b, ","); json_buf_str(b, "opener"); }
    json_buf_raw(b, "]");
}

static void emit_delivery(JsonBuf *b, JSContext *ctx, const Cand *e, const char *root, const char *delivers,
                          const char *poc, const char *pre) {
    const char *enc, *kind = NULL;
    char prefix = 0;

    DCHECK(root != NULL,
           "an @S record is being emitted with no delivery ROOT. Exactly two paths open a search and both "
           "state one: detection reads it off the value (detect_sink asserts it for all three classes) and a "
           "cold resume takes it out of the 'c' record's own root field (cold.c's park_rec_cand writes it, the "
           "'c' arm of cold_resume reads it back, solve_resume_candidate learns it). So an absent root here is "
           "a THIRD way into g_pending, and what it costs is the difference between 'no component carries "
           "these bytes to the victim' and 'this session cannot say' — which the report renders identically");
    enc = concolic_source_encodes(root);

    if (enc) { json_buf_raw(b, ","); json_buf_key(b, "sourceEncodes"); json_buf_str(b, enc); }
    /* Immediately after the declaration it is a subset of, so the pair reads as one statement. */
    if (delivers) {
        DCHECK(enc != NULL,
               "a measured delivery set is being emitted for a source that declares no percent-encode set — "
               "the measured set is the subset of the DECLARED one a run saw arrive, so a measurement with no "
               "declaration behind it is a subset of nothing");
        json_buf_raw(b, ","); json_buf_key(b, "sourceDelivers"); json_buf_str(b, delivers);
    }
    if (concolic_source_delivery(root, &kind, &prefix) && kind) {
        json_buf_raw(b, ","); json_buf_key(b, "delivery"); json_buf_str(b, kind);
        if (!strcmp(kind, "cross-document-message")) emit_message_routes(b, ctx);
        if (prefix) {
            char p[2] = { prefix, 0 };
            const char *key = concolic_source_delivery_key(root);

            json_buf_raw(b, ","); json_buf_key(b, "deliveryPrefix"); json_buf_str(b, p);
            /* The payload is that tuple's value: the reproduction writes `key=` and the payload serialized. */
            if (key) { json_buf_raw(b, ","); json_buf_key(b, "deliveryKey"); json_buf_str(b, key); }
        }
    }
    /* A referrer PoC states the policy its attacker page is served under; a fired one's attack states that page's
       address (solver/attack.c's `referrer`). */
    if (concolic_source_attacker_page(root)) {
        json_buf_raw(b, ","); json_buf_key(b, "attackerPolicy"); json_buf_str(b, REFERRER_ATTACKER_POLICY);
    }
    /* The state no attacker writes that a parked search's bytes are. */
    if (pre) { json_buf_raw(b, ","); json_buf_key(b, "precondition"); json_buf_str(b, pre); }
    /* Whether the replayed path pinned an attacker's principal. `delivery` says how an attacker puts bytes in
       this source; this says whether a sender other than the pinned one can do it (see PrincipalDemand). An
       origin the attacker can hold is not stated here: the fire composed it, and the PoC's acts carry it. */
    if (e && e->pg_demand != PG_UNEXAMINED) {
        /* The verdict on every examined entry, unconditionally, because its absence must mean "not stated". */
        json_buf_raw(b, ","); json_buf_key(b, "principalDemand");
        json_buf_str(b, e->pg_demand == PG_NONE ? "none" : "unforgeable");
        DCHECK(e->pg_demand == PG_UNFORGEABLE ? e->pp.n > 0 : e->pp.n == 0,
               "a search's principal verdict and its recorded pins disagree — `unforgeable` is decided by the "
               "pins the capture took, so one without the other names a sender for no path or no sender for one");
        if (e->pp.n) { json_buf_raw(b, ","); json_buf_key(b, "principalPins"); emit_sender_pins(b, &e->pp); }
    }
    if (e && e->dl_tmpl) emit_origin_candidates(b, e->dl_tmpl);
}

/* Every detected sink is reported: the fire-verified PoCs, and every search that has not solved, as a parked
   search (reached, searched this far, not broken out of yet). Omitting the unsolved ones would read as "no
   attacker input gets here", the safe verdict solve.h forbids, arrived at by omission. A parked entry carries
   how far its search got and the constraint every candidate had to survive; for `innerHTML` fed from
   `location.hash` the fragment set contains `<`, which is a constraint and not a claim that the sink is safe,
   since a page that decodes its fragment breaks out with the same candidate. */
int solve_refires_json(JsonBuf *b) {
    int m = 0;

    json_buf_raw(b, "[");
    for (int i = 0; i < g_refires_n; i++) {
        const Refire *rf = &g_refires[i];

        if (rf->leaner || (!rf->poc && !rf->left)) continue;
        DCHECK(!(rf->poc && rf->left), "a re-fire states both a fire and that its path was left without one");
        json_buf_raw(b, m++ ? ",{" : "{");
        json_buf_key(b, "marker"); json_buf_str(b, rf->marker);
        json_buf_raw(b, ","); json_buf_key(b, "recipeDigest"); json_buf_str(b, rf->digest);
        json_buf_raw(b, ","); json_buf_key(b, "sink"); json_buf_str(b, rf->r->sink);
        json_buf_raw(b, ","); json_buf_key(b, "source"); json_buf_str(b, rf->r->src);
        if (rf->left) {
            json_buf_raw(b, ","); json_buf_key(b, "left"); json_buf_str(b, rf->left);
            json_buf_raw(b, "}");
            continue;
        }
        if (rf->diverged) { json_buf_raw(b, ","); json_buf_key(b, "diverged"); json_buf_str(b, rf->diverged); }
        json_buf_raw(b, ","); json_buf_key(b, "poc"); json_buf_str(b, rf->poc);
        if (rf->acts) { json_buf_raw(b, ","); json_buf_key(b, "acts"); json_buf_raw(b, rf->acts); }
        json_buf_raw(b, ","); json_buf_key(b, "attack"); json_buf_raw(b, rf->attack);
        json_buf_raw(b, "}");
    }
    json_buf_raw(b, "]");
    return 1;
}

/* One fire-verified finding's row (solve.h's solve_json_array keys), `identity` first: solver/novelty.h's
   spelling of its NOVELTY_FINDING identity, which keys the row in the trusted zone's store. */
static void finding_row_json(JsonBuf *b, JSContext *ctx, const Finding *f) {
    const SinkClass *sc = sink_class(f->cls);
    char id[NOVELTY_ID_TEXT];

    novelty_id_spell(id, sizeof id, NOVELTY_FINDING, finding_identity(f));
    json_buf_raw(b, "{"); json_buf_key(b, "identity"); json_buf_str(b, id);
    json_buf_raw(b, ","); json_buf_key(b, "sink"); json_buf_str(b, sc->name);
    json_buf_raw(b, ","); json_buf_key(b, "source"); json_buf_str(b, f->source);
    json_buf_raw(b, ","); json_buf_key(b, "poc"); json_buf_str(b, f->poc);
    /* Every PoC carries its reproduction envelope, starting with what makes it run, from the sink's own fire
       oracle (see SINKS). */
    json_buf_raw(b, ","); json_buf_key(b, "firesOn"); json_buf_str(b, sc->fires_on);
    /* The request a request finding's fire observed leaving, with the facts its egress signals are computed from. */
    DCHECK((f->cls == SINK_REQUEST) == (f->left.method != NULL),
           "a request finding holds no leaving request, or another class's finding holds one");
    if (f->left.method) {
        json_buf_raw(b, ","); json_buf_key(b, "requestLeft");
        json_buf_raw(b, "{"); json_buf_key(b, "method"); json_buf_str(b, f->left.method);
        json_buf_raw(b, ","); json_buf_key(b, "url"); json_buf_str(b, f->left.url);
        json_buf_raw(b, ","); json_buf_key(b, "addressClass"); json_buf_str(b, fetch_address_token(f->left.address));
        json_buf_raw(b, ","); json_buf_key(b, "destination"); json_buf_str(b, f->left.destination);
        json_buf_raw(b, ","); json_buf_key(b, "credentials");
        json_buf_str(b, fetch_credentials_token(f->left.credentials));
        json_buf_raw(b, "}");
    }
    /* The delivery, including whether this is a two-stage plant-then-load PoC: a `plant` delivery is two-stage
       and every other is a single load, so no separate `stored` field states the same fact twice.
       And what the solve cost, because a fired search stops emitting the parked shape and its counts vanish
       the moment they describe a real exploit. `searched` is `tried`, the whole search's cost in document
       re-runs, which tells a PoC from the first derived breakout from one that took forty
       runs. A twin always exists, because record_sink CHECKs it at the store. */
    {
        const Cand *tw = &g_pending[f->search];
        char t[32], dv[64];
        CHECK(tw != NULL,
              "solve: a fire-verified @S finding is being emitted with no search behind it — record_sink "
              "asserts the twin at the moment the PoC is stored, so an absent one here means the pending "
              "list was rewritten under a finding and the report is about to state a cost it cannot read");
        json_buf_raw(b, ","); json_buf_key(b, "searched");
        snprintf(t, sizeof t, "%d", tw->tried); json_buf_raw(b, t);
        emit_delivery_probed(b, tw);
        /* And the measured constraint the PoC was built under, which tells anyone reproducing it by hand which
           bytes the browser would have eaten. */
        emit_delivery(b, ctx, tw, f->root, cand_delivers(tw, dv, sizeof dv), f->poc,
                      NULL);
    }
    /* The acts after the delivery they follow: a fire verified under an engine drive of a listener
       reproduces only when a person performs the act that runs it, so the envelope states each in order. */
    DCHECK((f->acts != NULL) == (f->under_act != 0),
           "a fire-verified PoC's acts and whether it was verified under a drive disagree — the envelope would "
           "claim a bare delivery fires, or state acts it was not verified under");
    /* The attacker sources beside the root the fired run delivered, each a value the reproduction composes
       into the same delivery. */
    if (f->gates) {
        json_buf_raw(b, ","); json_buf_key(b, "pinnedSources"); json_buf_raw(b, f->gates);
    }
    /* Its minimal input class per attacker source, in endpoint.h's `inputClass` grammar. */
    json_buf_raw(b, ","); json_buf_key(b, "inputClass"); json_buf_raw(b, "[");
    for (int k = 0; k < f->nin; k++) {
        if (k) json_buf_raw(b, ",");
        json_buf_raw(b, "{"); json_buf_key(b, "source"); json_buf_str(b, f->in[k].src);
        json_buf_raw(b, ","); json_buf_key(b, "class"); json_buf_str(b, concolic_input_token(f->in[k].cls));
        json_buf_raw(b, "}");
    }
    json_buf_raw(b, "]");
    if (f->acts) {
        json_buf_raw(b, ","); json_buf_key(b, "acts"); json_buf_raw(b, f->acts);
    }
    json_buf_raw(b, ","); json_buf_key(b, "attack"); json_buf_raw(b, f->attack);
    /* The recipe it fired from (solver/recipe.h), as hex since its fields hold any octet, and its digest. */
    json_buf_raw(b, ","); json_buf_key(b, "recipeDigest"); json_buf_str(b, f->digest);
    json_buf_raw(b, ","); json_buf_key(b, "recipe"); json_buf_raw(b, "\"");
    for (size_t k = 0; k < f->recipe_len; k++) {
        char hx[3];

        snprintf(hx, sizeof hx, "%02x", (unsigned char)f->recipe[k]);
        json_buf_raw(b, hx);
    }
    json_buf_raw(b, "\"");
    json_buf_raw(b, "}");
}

/* A take page's target size: rows are added until the page holds this many bytes, and a page holds at least one
   row, whatever its size. */
enum { SOLVE_TAKE_PAGE = 64 * 1024 };

const char *solve_take(JSContext *ctx) {
    JsonBuf page = { 0 };
    int rows = 0;

    free(g_take_page);
    g_take_page = NULL;
    while (g_sinks_taken < g_sinks_n && (g_sinks[g_sinks_taken].taken || !g_sinks[g_sinks_taken].first)) g_sinks_taken++;
    if (g_sinks_taken == g_sinks_n) return "";
    json_buf_raw(&page, SOLVE_TAKE_SPELLING "\n");
    while (g_sinks_taken < g_sinks_n && (page.n < SOLVE_TAKE_PAGE || rows == 0)) {
        Finding *f = &g_sinks[g_sinks_taken++];

        if (f->taken || !f->first) continue;
        f->taken = 1;
        finding_row_json(&page, ctx, f);
        json_buf_raw(&page, "\n");
        rows++;
    }
    g_take_page = json_buf_take(&page);
    CHECK(g_take_page, "solve: OOM composing the zone's take page");
    return g_take_page;
}

/* The rows of the parked report. One identity (Cand's `id`, class) is one row, folded from its searches (one per write):
   the zone and the panel name a parked search by that pair. */
static int row_holds(int i, int k) {
    return !g_pending[k].by_recipe && g_pending[k].sink == g_pending[i].sink &&
           !strcmp(g_pending[k].id, g_pending[i].id);
}

/* The first search of `i`'s row. */
static int row_first(int i) {
    for (int k = 0; k < i; k++)
        if (row_holds(i, k)) return k;
    return i;
}

/* Whether search `a` got further than `b`: out of its context, else to its write, else with a breakout built, else by
   the bytes that survived. */
static int search_further(const Cand *a, const Cand *b) {
    if (!a->escaped != !b->escaped) return a->escaped > 0;
    if (!a->reached != !b->reached) return a->reached > 0;
    if (cand_has_escape(a) != cand_has_escape(b)) return cand_has_escape(a);
    return (long)a->surv_run * b->surv_len > (long)b->surv_run * a->surv_len;
}

/* The search of the row beginning at `i` whose candidates got furthest, whose run the row describes. */
static int row_furthest(int i) {
    int best = i;

    for (int k = i + 1; k < g_pending_n; k++)
        if (row_holds(i, k) && search_further(&g_pending[k], &g_pending[best])) best = k;
    return best;
}

/* The counts a row sums over its searches. */
#define ROW_COUNTS(X) X(tried) X(resumed) X(resumed_withdrawn) X(reached) X(turns) X(ends) X(forked) X(contradicted) \
    X(measured) X(retired) X(served) X(substituted) X(sink_strings) X(cut_seeded) X(escaped) X(nwit) X(fired_no_act) \
    X(fired_ungated) X(fired_unsolved_act) X(fired_forced)
static void row_counts_clear(Cand *r) {
#define ROW_CLEAR(name) r->name = 0;
    ROW_COUNTS(ROW_CLEAR)
#undef ROW_CLEAR
    r->snd = (SenderDemand){ 0 };
    r->refused_acts = NULL;
    r->composition_refused = NULL;
    r->missing = NULL;
    r->nmissing = 0;
    r->forced_poc = NULL;
}
static void row_counts_add(Cand *r, const Cand *e) {
#define ROW_ADD(name) r->name += e->name;
    ROW_COUNTS(ROW_ADD)
#undef ROW_ADD
    DCHECK(!e->snd.n || !r->snd.n, "two searches of one identity hold senders — park_on_sender keeps one list");
    if (e->snd.n) r->snd = e->snd;
    if (e->nmissing && (!r->nmissing || e->nmissing < r->nmissing)) {
        r->missing = e->missing;
        r->nmissing = e->nmissing;
        r->forced_poc = e->forced_poc;
    }
    if (!r->refused_acts) { r->refused_acts = e->refused_acts; r->composition_refused = e->composition_refused; }
}

/* The refusals of the searches of the row beginning at `i`, one per directive and policy text; nothing for none. */
static void emit_policy_blocks(JsonBuf *b, int i) {
    int n = 0;

    for (int k = i; k < g_pending_n; k++)
        for (int c = 0; row_holds(i, k) && c < g_pending[k].nblock; c++) {
            const PolicyBlock *pb = &g_pending[k].block[c];
            int dup = 0;

            for (int m = i; m < k && !dup; m++)
                for (int d = 0; row_holds(i, m) && d < g_pending[m].nblock && !dup; d++)
                    dup = !strcmp(g_pending[m].block[d].directive, pb->directive) &&
                          !strcmp(g_pending[m].block[d].policy, pb->policy);
            if (dup) continue;
            if (!n) { json_buf_raw(b, ","); json_buf_key(b, "policyBlocks"); json_buf_raw(b, "["); }
            json_buf_raw(b, n++ ? ",{" : "{");
            json_buf_key(b, "directive"); json_buf_str(b, pb->directive);
            json_buf_raw(b, ","); json_buf_key(b, "policy"); json_buf_str(b, pb->policy);
            json_buf_raw(b, ","); json_buf_key(b, "poc"); json_buf_str(b, pb->poc);
            json_buf_raw(b, "}");
        }
    if (n) json_buf_raw(b, "]");
}

/* What solve_json_array counts of each search's flows, in pages, since searches stand in their thousands. */
typedef struct { long unserved, cold, live; } SearchTally;
PAGED_DEFINE(SearchTallies, SearchTally)

/* Why no payload of the row `r` has run (solve.h's `why`), one word of the engine's: what a derivation measured, and
   where the search is `over`, how far its candidates got; `policies` counts the refusals the row lists. NULL for a search
   that may still go on and measured nothing. A search is over once every payload it built has been tried and none of its
   flows is left: nothing further of it runs, which never says the sink is safe. */
static const char *search_why(const Cand *r, int over, int policies) {
    DCHECK(!r->nav_why || !r->enc_why,
           "a navigation search states a delivery refusal — its derivation reports its own reason");
    if (r->nmissing) return "forced";
    if (r->origin_none) return "origin-not-ownable";
    if (r->click_none && r->reached == 0) return "not-clickable";
    if (r->nav_why || r->enc_why) return r->nav_why ? r->nav_why : r->enc_why;
    if (!over) return NULL;
    if (policies > 0) return "policy";
    if (!cand_has_escape(r)) return r->nwit > 0 ? "no-escape" : r->contradicted > 0 ? "page-check" : "not-reached";
    return r->reached > 0 ? "did-not-run" : r->contradicted > 0 ? "page-check" : "changed-on-the-way";
}

int solve_json_array(JsonBuf *b, JSContext *ctx) {
    int n = 0;
    json_buf_raw(b, "[");
    for (int i = 0; i < g_sinks_n; i++) {
        if (n++) json_buf_raw(b, ",");
        finding_row_json(b, ctx, &g_sinks[i]);
    }
    /* The drain record's reasons: each search's unserved births, all standing (Cand's `served`), split by
       whether the member is a stub the pager sold, which no pick serves until its restore. */
    SearchTallies tally = { PAGED_INIT(SearchTally, reclaim_calloc) };

    if (!SearchTallies_grow(&tally, (size_t)g_pending_n)) {   /* absent: the allocator refused the rows */
        SearchTallies_free(&tally);
        json_buf_lose(b);
        return n;
    }
    for (int k = 0; k < flow_count(); k++) {
        const Flow *uf = flow_at(k);
        Cand *e = uf->cand_unserved ? flow_search(uf) : NULL;

        if (!e) continue;
        SearchTallies_at(&tally, (size_t)(e - g_pending))->unserved++;
        if (flow_cold(uf)) SearchTallies_at(&tally, (size_t)(e - g_pending))->cold++;
    }
    for (int i = 0; i < g_pending_n; i++) g_pending[i].id = concolic_source_identity(g_pending[i].src);
    /* The live flows of each search, walked once. */
    for (int k = 0; k < flow_count(); k++) {
        Cand *e = flow_search(flow_at(k));

        if (e) SearchTallies_at(&tally, (size_t)(e - g_pending))->live++;
    }
    for (int i = 0; i < g_pending_n; i++) {
        char t[32];
        Cand r;
        long unserved = 0, unserved_cold = 0, live_flows = 0;
        int writes = 0, over = 1, policies = 0, reach_open = 0, reach_tried = 0;
        const char *why;

        if (g_pending[i].by_recipe || solved(g_pending[i].sink, g_pending[i].src) || row_first(i) != i) continue;
        r = g_pending[row_furthest(i)];
        r.src = g_pending[i].src;   /* the row's name stands while another route gets further */
        row_counts_clear(&r);
        for (int k = i; k < g_pending_n; k++) {
            if (!row_holds(i, k)) continue;
            row_counts_add(&r, &g_pending[k]);
            unserved += SearchTallies_at(&tally, (size_t)k)->unserved;
            unserved_cold += SearchTallies_at(&tally, (size_t)k)->cold;
            live_flows += SearchTallies_at(&tally, (size_t)k)->live;
            policies += g_pending[k].nblock;
            over = over && !search_pending(&g_pending[k]) && !g_pending[k].compose_tag && g_pending[k].snd.n == 0;
            writes++;
            /* A route that rests on nothing: tried once its candidates have ended, and open while one has not, or where a
               payload ran and what kept it from being a finding is an attacker's input no candidate composed. */
            if (g_pending[k].reinject && g_pending[k].worth.rests == 0) {
                if (search_pending(&g_pending[k]) || cand_live(&g_pending[k]) > 0 || g_pending[k].tried == 0 ||
                    g_pending[k].fired_undelivered)
                    reach_open = 1;
                else reach_tried = 1;
            }
        }
        /* `attackerRoute`: what became of the paths to the sink that rest on nothing an attacker does not do. `tried`: there
           were some and each was tried; `none`: the exploration ended, or the source itself is no attacker's, and there was
           none; `open`: one is still to try or may still come, so nothing says that no attacker reaches the sink. */
        const char *reach = r.settled ? "none" : reach_open ? "open" : reach_tried ? "tried" : flow_count() == 0 ? "none" : "open";

        over = over && r.tried > 0 && live_flows == 0 && strcmp(reach, "open");
        if (n++) json_buf_raw(b, ",");
        json_buf_raw(b, "{"); json_buf_key(b, "sink"); json_buf_str(b, sink_name(r.sink));
        json_buf_raw(b, ","); json_buf_key(b, "source"); json_buf_str(b, r.src);
        json_buf_raw(b, ","); json_buf_key(b, "search"); json_buf_str(b, over ? "over" : "parked");
        json_buf_raw(b, ","); json_buf_key(b, "tried");
        snprintf(t, sizeof t, "%d", r.tried); json_buf_raw(b, t);
        json_buf_raw(b, ","); json_buf_key(b, "attackerRoute"); json_buf_str(b, reach);
        /* `writes`: how many searches this row folds, one per write (Cand). The counts are their sums; what
           describes one candidate's run is the search's that got furthest. */
        json_buf_raw(b, ","); json_buf_key(b, "writes");
        snprintf(t, sizeof t, "%d", writes); json_buf_raw(b, t);
        /* `resumed`: how many of those runs came back from a previous session, the term of solve.h's `tried`
           arithmetic that has no row in `payloads`. It is what makes `reached` readable beside a probes-only
           list, so the consumer states it from this number instead of re-deriving it. Unconditional; 0 says every
           run this search has had is a row below. */
        json_buf_raw(b, ","); json_buf_key(b, "resumed");
        snprintf(t, sizeof t, "%d", r.resumed); json_buf_raw(b, t);
        /* `resumedWithdrawn`: how many came back and were refused before they could run, because this build's
           carrier declaration contradicts their payload (solve_resume_candidate). Neither `tried` nor `resumed`
           moves for them, so without this a search whose every parked candidate was refused reads like one that
           nothing was parked for. Unconditional; 0 says the residue and this build agree about the source. */
        json_buf_raw(b, ","); json_buf_key(b, "resumedWithdrawn");
        snprintf(t, sizeof t, "%d", r.resumed_withdrawn); json_buf_raw(b, t);
        /* `reached`: how many runs got here, which `tried` cannot state; `reached:0` is a document not explored
           far enough, anything else a breakout that arrived and did not work. */
        json_buf_raw(b, ","); json_buf_key(b, "reached");
        snprintf(t, sizeof t, "%d", r.reached); json_buf_raw(b, t);
        /* `turns`: at `turns:0` this search's candidates have never held the thread, and at `turns:N` they ran and
           did not reach the sink, a WFQ question against a distance question. */
        json_buf_raw(b, ","); json_buf_key(b, "turns");
        snprintf(t, sizeof t, "%d", r.turns); json_buf_raw(b, t);
        /* `candEnds`: how many of this search's flows have ended, which makes every zero below readable as a
           question about a path or about the schedule. `candEnds:0` beside a zero below means no flow has ended,
           so nothing was shown to be turned away and the work is thread. `candEnds:N` means at least one flow
           ended short of that point, and no more: it counts flow finishes while `tried` counts seeds, so N ends
           against N seeds can be one candidate that forked N times. Only `candEnds > 0` beside `tried:0` is
           impossible. Unconditional; 0 is the load-bearing value. Not a rung and not a credit. */
        json_buf_raw(b, ","); json_buf_key(b, "candEnds");
        snprintf(t, sizeof t, "%d", r.ends); json_buf_raw(b, t);
        /* And the rest of the population (Cand's `forked`): arms forked, flows retired as contradicted by their
           delivery, retired at their measurement or otherwise, and the live remainder, so `tried + candForked ==
           candEnds + candContradicted + candMeasured + candRetired + candLive` closes on one document. `candLive:0` is a search none of whose flows is
           running or waiting; `candContradicted` beside `reached:0` names the page's own check, not the
           schedule, as what turned the candidates away. */
        {
            long live = cand_live(&r);

            DCHECKF(live == live_flows,
                    "a search's flow population does not close: %d seeded or resumed and %ld forked, against %d "
                    "ended, %d contradicted, %d measured and %d retired, leaves %ld, while %ld of its flows stand "
                    "on the frontier — a birth or an exit of a candidate flow is not counted at its edge",
                    r.tried, r.forked, r.ends, r.contradicted,
                    r.measured, r.retired, live, live_flows);
            json_buf_raw(b, ","); json_buf_key(b, "candForked");
            snprintf(t, sizeof t, "%ld", r.forked); json_buf_raw(b, t);
            json_buf_raw(b, ","); json_buf_key(b, "candContradicted");
            snprintf(t, sizeof t, "%d", r.contradicted); json_buf_raw(b, t);
            json_buf_raw(b, ","); json_buf_key(b, "candMeasured");
            snprintf(t, sizeof t, "%d", r.measured); json_buf_raw(b, t);
            json_buf_raw(b, ","); json_buf_key(b, "candRetired");
            snprintf(t, sizeof t, "%d", r.retired); json_buf_raw(b, t);
            json_buf_raw(b, ","); json_buf_key(b, "candLive");
            snprintf(t, sizeof t, "%ld", live); json_buf_raw(b, t);
        }
        /* The drain record: every birth is served, or stands unserved on the frontier for the reason given (a
           sold stub, or not yet picked). A drained frontier holds no member, so there `unserved` is 0. */
        DCHECKF(r.tried - r.served == unserved,
                "a search counts %d births and %d served, while %ld unserved births stand on the frontier — a "
                "birth that left unserved, or a member marked unserved whose birth raised no `tried`",
                r.tried, r.served, unserved);
        json_buf_raw(b, ","); json_buf_key(b, "served");
        snprintf(t, sizeof t, "%d", r.served); json_buf_raw(b, t);
        json_buf_raw(b, ","); json_buf_key(b, "unserved");
        snprintf(t, sizeof t, "%ld", unserved); json_buf_raw(b, t);
        json_buf_raw(b, ","); json_buf_key(b, "unservedCold");
        snprintf(t, sizeof t, "%ld", unserved_cold); json_buf_raw(b, t);
        /* `substituted` and `sinkStrings` split `turns:N,reached:0,survived:0` into the states it was saying at
           once:
             `substituted:0`                — no run reached its own source read; `candEnds` says whether they
                                              ended short of it (a path question) or are still live (a schedule
                                              question);
             `substituted:D, sinkStrings:0` — the bytes entered the program and no code-execution sink ran while
                                              they were live: the distance question;
             `sinkStrings:S, survived:0`    — S sinks ran and none of the payload was in their strings: the
                                              payload's own transform or routing.
           Both are unconditional, 0 being a real value. `sinkStrings` counts strings handed to any sink, not
           arrivals: `sinkStrings:400` is not four hundred arrivals. */
        json_buf_raw(b, ","); json_buf_key(b, "substituted");
        snprintf(t, sizeof t, "%d", r.substituted); json_buf_raw(b, t);
        json_buf_raw(b, ","); json_buf_key(b, "sinkStrings");
        snprintf(t, sizeof t, "%d", r.sink_strings); json_buf_raw(b, t);
        /* `runwayPerMille` splits `substituted:0` by the approach to the source read: 0 means the candidates
           consumed none of their recorded path (what turns a replay back at its first arm), ~1000 that they
           consumed all of it and the source read is still ahead (the distance question, with the fitness rung
           below FLOW_RUNG_DELIVERED saturated). Thousandths, unit in the key. Unconditional: a 0 beside `turns:0`
           is candidates never switched in, beside `turns:N` candidates that replayed nothing, and beside
           `runwayArms:0` a detection that decided no branch, a tautology. */
        json_buf_raw(b, ","); json_buf_key(b, "runwayPerMille");
        snprintf(t, sizeof t, "%d", r.replay_pm); json_buf_raw(b, t);
        /* `runwayArms`, emitted beside the fraction because its value is the joint reading (see the field); it is
           not the fraction's denominator. */
        json_buf_raw(b, ","); json_buf_key(b, "runwayArms");
        snprintf(t, sizeof t, "%d", r.reinject_len); json_buf_raw(b, t);
        /* `runwayWalked`/`runwayOf`: the position as its two halves, which the thousandths round away.
           `runwayOf` is dec_total() when the reading was taken, not `runwayArms`. Below the delivery
           runwayPerMille == round(runwayWalked/runwayOf*1000); past it the thousandths carry flow_observe_rung's
           pin and the pair never does. */
        json_buf_raw(b, ","); json_buf_key(b, "runwayWalked");
        snprintf(t, sizeof t, "%ld", r.replay_arms); json_buf_raw(b, t);
        json_buf_raw(b, ","); json_buf_key(b, "runwayOf");
        snprintf(t, sizeof t, "%ld", r.replay_of); json_buf_raw(b, t);
        /* `seededAtCut`: candidates that started at the snapshot before the source's first read instead of the
           baseline; `cutRefused`: why the last one seeded from the baseline did (cut_refusal), omitted when none
           did. */
        json_buf_raw(b, ","); json_buf_key(b, "seededAtCut");
        snprintf(t, sizeof t, "%d", r.cut_seeded); json_buf_raw(b, t);
        if (r.cut_why) {
            json_buf_raw(b, ","); json_buf_key(b, "cutRefused");
            json_buf_str(b, r.cut_why);
        }
        /* `survived`/`survivedOf`: the furthest any candidate of this search has got its own bytes through the
           page's transforms to any sink, so `turns:900,reached:0,survived:11,survivedOf:14` is a filter eating the
           candidate eleven-fourteenths of the way in. A best-so-far is silent about how often it looked, so a 0 is
           read with `substituted` and `sinkStrings`. `escaped` is how many arrivals reached an executable
           position, which `fires` only approximates, since `fires` also counts the page's own handlers. Both are
           unconditional; `survivedOf:0` beside `survived:0` says once that nothing was observed. */
        json_buf_raw(b, ","); json_buf_key(b, "survived");
        snprintf(t, sizeof t, "%d", r.surv_run); json_buf_raw(b, t);
        json_buf_raw(b, ","); json_buf_key(b, "survivedOf");
        snprintf(t, sizeof t, "%d", r.surv_len); json_buf_raw(b, t);
        /* `survivedAt`/`survivedTo`: which segment lived and where it landed, the input to a near-miss mutation.
           `survivedAt` is the run's offset into the candidate and `survivedTo` its offset in the sink's string;
           a run at offset 0 is a payload whose tail the page cut, a later offset one whose head it ate. Absent
           when no run is recorded, decided on the run, because 0 is a real and common offset. */
        if (r.surv_run > 0) {
            json_buf_raw(b, ","); json_buf_key(b, "survivedAt");
            snprintf(t, sizeof t, "%d", r.surv_at); json_buf_raw(b, t);
            json_buf_raw(b, ","); json_buf_key(b, "survivedTo");
            snprintf(t, sizeof t, "%d", r.surv_out); json_buf_raw(b, t);
        }
        json_buf_raw(b, ","); json_buf_key(b, "escaped");
        snprintf(t, sizeof t, "%d", r.escaped); json_buf_raw(b, t);
        /* `witnessed`: how many distinct sink writes the context probe reached. A derived class builds nothing
           until its probe arrives, so `probes == payloads` is either a probe that has not reached the sink (a
           distance question) or one that did, in a state no escape could be constructed from, which for a
           percent-encoded source is the correct final answer. It counts distinct writes (learn_witness dedups
           by text), so `witnessed:2` is two contexts read. Absent where the search holds no probe, decided by
           reading its entries: a search no detection has opened (one waiting on a sender, or rebuilt by the cold
           tier) has pushed none yet. */
        if (cand_probes(&r) > 0) {
            json_buf_raw(b, ","); json_buf_key(b, "witnessed");
            snprintf(t, sizeof t, "%d", r.nwit); json_buf_raw(b, t);
        }
        why = search_why(&r, over, policies);
        if (why) {
            json_buf_raw(b, ","); json_buf_key(b, "why"); json_buf_str(b, why);
        }
        emit_delivery_probed(b, &r);
        /* `probes`: how many of `payloads`' entries are probes, from their labels. `payloads.length > probes` is
           "this search has constructed an escape" (cand_has_escape); the consumer must not re-derive it, since the
           marker vocabulary is this engine's. Without it an `innerHTML` sink fed the raw fragment, which seeds two
           probes and no escape because no escape byte arrives, would be described as a breakout that has not
           traversed the document or was filtered. Unconditional: `probes:0` beside a non-empty list says every
           entry is an attack.
           `payloads` is what was tried, as the search built it and never as the browser delivers it (the source's
           transform is stated once, as `sourceEncodes` and `deliveryPrefix`). A derived class's probes are listed
           like the rest, because they are runs `tried` counts; they carry no marker and cannot fire. */
        json_buf_raw(b, ","); json_buf_key(b, "probes");
        snprintf(t, sizeof t, "%d", cand_probes(&r)); json_buf_raw(b, t);
        json_buf_raw(b, ","); json_buf_key(b, "payloads"); json_buf_raw(b, "[");
        for (int c = 0; c < r.npl; c++) {
            if (c) json_buf_raw(b, ",");
            json_buf_str(b, r.pl[c].bytes);
        }
        json_buf_raw(b, "]");
        /* `survivedBy`: how far each payload got, index-aligned with `payloads`. `survived` saturates once any
           candidate lands intact, so only this says which: `[14,0]` is a probe whose bytes reached a sink and a
           breakout that never did, `[14,9]` one where the breakout travelled too and something after arrival is
           the problem. */
        json_buf_raw(b, ","); json_buf_key(b, "survivedBy"); json_buf_raw(b, "[");
        for (int c = 0; c < r.npl; c++) {
            if (c) json_buf_raw(b, ",");
            snprintf(t, sizeof t, "%d", r.pl[c].surv); json_buf_raw(b, t);
        }
        json_buf_raw(b, "]");
        /* `withdrawn`: which payloads the search's own measurement has since withdrawn, index-aligned. A withdrawn
           entry is never seeded, so it never raises `tried` and its `survivedBy` stays 0, which would otherwise
           read exactly like a breakout that ran and got nowhere, the opposite verdict. It also reconciles `tried`
           with `payloads` in solve.h's arithmetic. The producer states it because the table is held on the
           search, out of the consumer's reach. */
        json_buf_raw(b, ","); json_buf_key(b, "withdrawn"); json_buf_raw(b, "[");
        for (int c = 0; c < r.npl; c++) {
            if (c) json_buf_raw(b, ",");
            json_buf_raw(b, (r.pl[c].kind == CAND_ESCAPE &&
                               !solve_delivered_ok(&r.deliv, r.pl[c].bytes)) ? "1" : "0");
        }
        json_buf_raw(b, "]");
        /* A parked entry carries the declaration, not the envelope: an unsolved search has no PoC for `firesOn` to
           describe. It carries the bytes a candidate must survive and how an attacker would reach the victim if one
           fires. */
        {
            char dv[64];
            emit_delivery(b, ctx, &r, r.root, cand_delivers(&r, dv, sizeof dv),
                          NULL, concolic_source_precondition(r.root));
        }
        /* `policyBlocks`: the policies whose checks refused a breakout of these searches on their own paths, so the
           sink is real and a page of the same code without that directive runs the payload. */
        emit_policy_blocks(b, i);
        /* `senderDemand`: the senders this parked search waits on, one list per pinned path that reached the sink.
           Parked entries only: a fired search has a PoC, and its own path's identity is `principalDemand`. */
        if (r.snd.n) {
            json_buf_raw(b, ","); json_buf_key(b, "senderDemand");
            emit_sender_demand(b, &r.snd);
        }
        if (r.fired_no_act) {
            json_buf_raw(b, ","); json_buf_key(b, "firedUnderNoAct");
            snprintf(t, sizeof t, "%d", r.fired_no_act); json_buf_raw(b, t);
        }
        if (r.fired_ungated) {
            json_buf_raw(b, ","); json_buf_key(b, "firedUnderUndeliveredSource");
            snprintf(t, sizeof t, "%d", r.fired_ungated); json_buf_raw(b, t);
        }
        if (r.fired_forced) {
            DCHECK(r.nmissing > 0, "a search counts a fire no attacker performs and names nothing it rests on");
            json_buf_raw(b, ","); json_buf_key(b, "firedForced");
            snprintf(t, sizeof t, "%d", r.fired_forced); json_buf_raw(b, t);
            json_buf_raw(b, ","); json_buf_key(b, "forcedPoc"); json_buf_str(b, r.forced_poc);
            json_buf_raw(b, ","); json_buf_key(b, "missing"); attack_missing_json(b, r.missing, r.nmissing);
        }
        if (r.fired_unsolved_act) {
            json_buf_raw(b, ","); json_buf_key(b, "firedUnderUnsolvedAct");
            snprintf(t, sizeof t, "%d", r.fired_unsolved_act); json_buf_raw(b, t);
            DCHECK(r.refused_acts != NULL, "a search counts a fire under an unsolved act and holds "
                                                      "none of its acts — js_x9 keeps the first");
            json_buf_raw(b, ","); json_buf_key(b, "refusedFireActs"); json_buf_raw(b, r.refused_acts);
            if (r.composition_refused) {
                json_buf_raw(b, ","); json_buf_key(b, "compositionRefused");
                json_buf_str(b, r.composition_refused);
            }
        }
        json_buf_raw(b, "}");
    }
    json_buf_raw(b, "]");
    SearchTallies_free(&tally);
    return !b->lost;
}

int solve_count(void) { return g_sinks_n; }

void solve_free(void) {
    g_worth_read = (WorthRead){ 0 };
    g_proof_marker = 0;
    attack_free();
    state_chain_free();
    /* The eval seam is given back first: the engine announces every evaluation while a hook is installed, and
       everything below frees the store add_pending writes into, so a later eval would detect into freed memory.
       NULL is the registration's word for "no host is listening". */
    JS_SetEvalSinkHook(NULL);
    for (int i = 0; i < g_pending_n; i++) {
        for (int c = 0; c < g_pending[i].npl; c++) free(g_pending[i].pl[c].bytes);
        free(g_pending[i].pl);
        route_inputs_free(&g_pending[i]);
        /* The context witnesses: one owned copy per distinct sink write, living as long as the search. */
        for (int c = 0; c < g_pending[i].nwit; c++) free(g_pending[i].wit[c]);
        free(g_pending[i].wit);
        /* The segment reference an unsolved search still holds; the frozen chain goes with its last reference. */
        if (g_pending[i].reinject) {
            decide_blob_free(g_pending[i].reinject);
            flow_route_drop(g_pending[i].route_acct);
            flow_priced_route_free(g_pending[i].route_priced);
        }
        if (g_pending[i].cut) source_cut_drop(g_pending[i].cut);
        source_cut_log_free(g_pending[i].deliv_log);
        cand_route_logs_free(&g_pending[i]);
        free(g_pending[i].chain);
        free(g_pending[i].chain_doc);
        free(g_pending[i].chain_again);
        free(g_pending[i].refused_acts);
        free(g_pending[i].composition_refused);
        attack_missing_free(g_pending[i].missing, g_pending[i].nmissing);
        free(g_pending[i].forced_poc);
        for (int k = 0; k < g_pending[i].nvf; k++) {
            free(g_pending[i].vf[k].payload);
            free(g_pending[i].vf[k].dl);
            free(g_pending[i].vf[k].head);
            delivery_compose_free(g_pending[i].vf[k].compose);
        }
        free(g_pending[i].vf);
        free(g_pending[i].dl_tmpl);
        free(g_pending[i].url_head);
        concolic_compose_free(g_pending[i].around);
        delivery_compose_free(g_pending[i].compose);
        for (int k = 0; k < g_pending[i].ngate; k++) { free(g_pending[i].gate_src[k]); free(g_pending[i].gate_val[k]); }
        free(g_pending[i].gate_src);
        input_probe_free(g_pending[i].asks);
        free(g_pending[i].gate_val);
        for (int k = 0; k < g_pending[i].nco; k++) free(g_pending[i].co_src[k]);
        free(g_pending[i].co_src);
        sender_pins_free(&g_pending[i].pp);
        sender_demand_free(&g_pending[i].snd);
        for (int k = 0; k < g_pending[i].nblock; k++) {
            free(g_pending[i].block[k].policy);
            free(g_pending[i].block[k].poc);
        }
        free(g_pending[i].block);
        free(g_pending[i].serve_method);
        free(g_pending[i].serve_url);
        free(g_pending[i].src);
        free(g_pending[i].root);
    }
    free(g_pending); g_pending = NULL; g_pending_n = g_pending_cap = 0;
    free(g_seed_q); g_seed_q = NULL; g_seed_n = g_seed_cap = 0;
    free(g_shapes); g_shapes = NULL; g_shapes_n = g_shapes_cap = 0;
    for (int i = 0; i < g_sinks_n; i++) finding_free(&g_sinks[i]);
    free(g_sinks); g_sinks = NULL; g_sinks_n = g_sinks_cap = 0;
    g_sinks_taken = g_leaner_n = 0;
    free(g_take_page); g_take_page = NULL;
    for (int i = 0; i < g_reply_addr_n; i++) { free(g_reply_addr[i].reply); free(g_reply_addr[i].address); }
    free(g_reply_addr); g_reply_addr = NULL; g_reply_addr_n = 0;
    for (int i = 0; i < g_refires_n; i++) {
        Refire *rf = &g_refires[i];

        recipe_free(rf->r);
        free(rf->payload);
        free(rf->poc); free(rf->attack); free(rf->acts);
    }
    free(g_refires); g_refires = NULL; g_refires_n = 0;
}
