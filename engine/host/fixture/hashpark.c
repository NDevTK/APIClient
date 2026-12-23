#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/frame/location_source.h"

/* The rows of the `hashpark` document (fixture/hashpark.h). */
static void probes_hashpark(const char *js, Probe *tab, int *n) {
    const char *ss = js;
    /* THE NEGATIVE HALF, and it is an assertion about the REPORT, not about a missing line. The same source
       into an HTML sink must produce NO PoC — the fragment set encodes `<`, so every HTML candidate arrives as
       `%3C` and parses as text — and must still be REPORTED, as a parked search carrying the encode set that
       defeated it. Asserting only "no PoC" would also pass if the sink were never detected, which is the false
       negative this half exists to catch; asserting the parked entry says the sink WAS reached and searched. */
    /* THE PARKED CLAUSE WAS A WHOLE-DOCUMENT `strstr` STANDING BESIDE A RECORD-SCOPED ONE, which is the shape
       that reads as joined and is not. It happened to be anchored on `"sink":"…","source":"…"`, so nothing
       else could answer it — but the anchoring is a property of the bytes the needle spells rather than of
       the question being asked, and the next field added between `source` and `search` breaks it silently.
       `s_field` asks the same thing INSIDE the record's own bounds, which is the reader that exists for it.
       THE NEGATIVE STAYS WHOLE-DOCUMENT and is the one clause here that should be: a PoC from this source
       into a markup sink anywhere is the finding, and a superstring or a neighbouring record can only make an
       absence fail EARLY. */
    const char *s_park_why = NULL;
 int s_park = 1;
    fold_row(&s_park, &s_park_why, s_field(ss, "innerHTML", LOCATION_HASH_SRC, "\"search\":\"over\"") &&
             s_field(ss, "innerHTML", LOCATION_HASH_SRC, "\"why\":\"source-encodes\""),
             "the innerHTML <- location.hash search is not recorded as over, stopped by the source's encoding — either "
             "it still has a run, the sink was never detected (which is the false negative the whole row exists to catch, and `s-loc-park-stage` is "
             "the rung that says which) or the entry carries a `poc` and the row below it is the finding");
    fold_row(&s_park, &s_park_why,
             s_field(ss, "innerHTML", LOCATION_HASH_SRC, "\"sourceEncodes\":\" \\\"<>`\""),
             "the parked entry does not carry the fragment set that defeated it: without the DECLARATION the "
             "park says a search stopped and not WHY, so nothing distinguishes an encode-blocked source from "
             "a derivation that simply had not run");
    fold_row(&s_park, &s_park_why, !strstr(ss, "\"source\":\"" LOCATION_HASH_SRC "\",\"poc\":\"<"),
             "a MARKUP breakout was reported through the raw fragment: the fragment set encodes `<`, so every "
             "HTML candidate arrives as `%3C` and parses as text — a PoC here is one a real browser would not "
             "reproduce. Deliberately asked of the WHOLE document, because such a PoC on any entry of this "
             "source is the finding");
    /* AND THE MEASURED HALF OF THAT CONSTRAINT, which is what makes the negative a MEASUREMENT rather than an
       absence. `sourceEncodes` is the DECLARATION — what location.c states the browser percent-encodes — and a
       page that ran `decodeURIComponent` over its own fragment would receive every one of those bytes anyway,
       so the declaration alone cannot say why nothing fired. `sourceDelivers` is the subset a delivery probe
       of THIS search observed arriving at the sink, and empty is the strongest thing a parked markup search
       can say: not one of the five reaches the write, so §13.2.5.1's only exit is unreachable through this
       source and no re-derivation gets past it. Read inside the record, because the pair is a fact about THIS
       search and both fields are emitted for every entry that has a declaration. */
    int s_nodeliver = s_field(ss, "innerHTML", LOCATION_HASH_SRC, "\"sourceDelivers\":\"\"");
    int st_lpark = s_stage(ss, "innerHTML", LOCATION_HASH_SRC);
    int st_attr  = s_stage(ss, "innerHTML", ATTR_SRC);
    int s_park_wit    = s_witnessed(ss, "innerHTML", LOCATION_HASH_SRC,   st_lpark);
    int s_park_built  = s_derived  (ss, "innerHTML", LOCATION_HASH_SRC,   st_lpark);
    /* Which writes the two fragment searches learned: `location.hash`'s detection stood at `lhHost` and
       `{location.hash}.slice(1)`'s at `lhQuoted`, and each candidate's bytes reach both. A parked record carries
       `witnessed`; any other stage reads -1, which the row below does not accept. */
    int s_park_nwit   = st_lpark >= S_SEEN && st_lpark < S_FIRED
                            ? s_nwit(ss, "innerHTML", LOCATION_HASH_SRC) : -1;
    int s_quot_nwit   = st_attr >= S_SEEN && st_attr < S_FIRED
                            ? s_nwit(ss, "innerHTML", ATTR_SRC) : -1;
    int s_park_kept   = st_lpark >= S_SEEN && st_lpark < S_FIRED
                            ? s_kept_undeliverable(ss, "innerHTML", LOCATION_HASH_SRC) : -1;
    int s_park_sub    = s_substituted(ss, "innerHTML", LOCATION_HASH_SRC, st_lpark);
    int s_park_str    = s_sinkstrings(ss, "innerHTML", LOCATION_HASH_SRC, st_lpark);
    int s_park_way    = s_runway(ss, "innerHTML", LOCATION_HASH_SRC, st_lpark);
    /* AND THE DELIVERY PROBE'S OWN ARRIVAL COUNT FOR THE TWO SEARCHES WHOSE ROWS TURNED ON IT. `-nodeliver`
       asks whether the MEASURED set is present and empty, and 0 there was three states: the search holds no
       delivery probe, it holds one that has never reached a sink, and it holds one that arrived and found some
       byte still delivering — the last of which is a real positive result and the first two of which are the
       absence §@S forbids reading as a zero. solve.c emitted `deliveryProbed` to split exactly that and NO C
       OR JS CONSUMER ASKED IT ANYTHING: grep for the key finds its writer in solve.c, its declaration in
       solve.h, and no third site — the popup's parked card still branches on `sourceDelivers` alone, and
       solvergate compares the number for equality across schedules without reading what it says.
       -1 is "holds none", 0 is "has not arrived yet".
       `-nodelivmeas` IS THE PRESENCE OF THE SET AND `-nodeliver` IS ITS EMPTINESS, which are two facts and were
       one row: the field is emitted only when a token was observed, so its absence is the probe having taught
       this search nothing yet and its presence-and-emptiness is the measurement that every declared byte dies.
       Only presence can carry the monotone link to `deliveryProbed`, because a NON-empty measured set stands on
       exactly the same arrival. */
    int s_park_dprobe = s_delivery_probed(ss, "innerHTML", LOCATION_HASH_SRC);
    int s_park_dmeas  = s_field(ss, "innerHTML", LOCATION_HASH_SRC, ",\"sourceDelivers\":");
    S_LADDER_MONOTONE(ss, "innerHTML", LOCATION_HASH_SRC, st_lpark, s_park_str,  s_park_wit,  s_park_built);
    S_RUNWAY_MONOTONE("innerHTML", LOCATION_HASH_SRC, st_lpark, s_park_sub,  s_park_str);
    S_DELIVERY_MONOTONE("innerHTML", LOCATION_HASH_SRC, s_park_dprobe, s_park_dmeas);
    /* AND THE TWO HALVES OF THE ONE SOURCE CANNOT BOTH BE THE SAME VERDICT, which is what makes this pair a
       measurement of the DERIVATION rather than of the transform. Both writes are fed from `location.hash`
       and both are markup sinks; the only thing that differs is the §13.2.5 state the bytes land in and
       therefore which spellings of an exit the source can carry. A build that fires BOTH has stopped applying
       the source's transform (the data state's only exit is `<`); a build that fires NEITHER has a derivation
       that stops at the first spelling, which is the defect this fixture was added for. */
    /* A fact about hashpark's own writes: in another document the same search meets every write that reads the
       fragment, and one that decodes it (srcreach's `decodeURIComponent(location.hash.slice(1))`) fires it as
       Chrome would. */
    DCHECK(!tf_doc_is("hashpark") || !(st_lpark == S_FIRED),
           "the markup search over the raw fragment produced a fire-verified PoC — both of its writes "
           "(fixture/hashpark.h) are left only through `<` or `\"`, which the fragment percent-encode set holds, "
           "so a PoC there means a candidate was delivered without the source's own transform being applied");
    const Probe rows[] = {
        { "s-park", s_park, "lhHost.innerHTML = location.hash", SESS_EXPLORE, s_park_why },
        /* THE MEASURED CONSTRAINT BEHIND THE NEGATIVE, and the POSITIVE it is the counterpart of. */
        /* THE DELIVERY PROBE'S OWN LADDER, LOWEST RUNG FIRST, BENEATH THE ROW THAT WAS STANDING ON ITS ABSENCE.
           `-nodeliver` asks whether the MEASURED set is present AND EMPTY, which is the strongest thing a parked
           markup search can report — and its 0 was FOUR states, three of which are not that finding at all: the
           search holds no delivery probe, it holds one that has never reached a sink, it holds one that arrived
           and found a byte still delivering. solve.c emitted `deliveryProbed` to split precisely the first two,
           and a grep for the key answers with its writer, its declaration and nothing else — these are its
           first readers.
             -delivprobe  the search HOLDS a delivery probe          (`deliveryProbed` present at all)
             -delivran    that probe REACHED a sink                  (`deliveryProbed` > 0)
             -delivmeas   a byte was OBSERVED, so a set was emitted  (`sourceDelivers` present)
             -nodeliver   and that set is EMPTY — every declared byte measured dead
           Presence and emptiness are two facts and were one row: the field is emitted only when a token was
           seen, so its absence is the probe having taught this search nothing yet, and only presence carries
           the monotone link back to the arrival — a NON-empty measured set stands on exactly the same run. */
        { "s-park-delivprobe", s_park_dprobe >= 0, "lhHost.innerHTML = location.hash", SESS_EXPLORE },
        { "s-park-delivran", s_park_dprobe > 0, "lhHost.innerHTML = location.hash", SESS_EXPLORE },
        { "s-park-delivmeas", s_park_dmeas, "lhHost.innerHTML = location.hash", SESS_EXPLORE },
        { "s-park-nodeliver", s_nodeliver, "lhHost.innerHTML = location.hash", SESS_EXPLORE },
        /* AND THE NEGATIVE HALF'S MISSING PREMISE. `s-park` asserts the markup sink fed from `location.hash`
           produces NO PoC and is still REPORTED — but "the sink was reached and the search genuinely failed"
           was never actually asserted, because the only evidence the entry carried was `tried`, which is
           raised at SEED time. This is that premise: candidates of that search actually EXECUTED.
           IT IS `S_RAN` AND NOT `S_ARRIVED`, AND THE CHANGE IS THE MEASUREMENT ARRIVING RATHER THAN A ROW
           BEING WEAKENED. `reached` counts a BREAKOUT'S bytes arriving, and once the derivation is solved
           JOINTLY there is no breakout for this state to deliver: §13.2.5.1 is left only through `<`, the
           delivery probe OBSERVES that `<` does not reach the write, and the derivation therefore constructs
           nothing rather than spending a document re-run to arrive as `%3C`. Asserting an arrival would be
           asserting that the engine still builds the candidate it has just proved cannot work — and it would
           be schedule-dependent besides, since whether one is built at all now depends on which of the two
           probes the WFQ runs first. What replaces it as the statement of a genuine failure is
           `s-park-nodeliver`, which is the observation itself. */
        { "s-park-ran", st_lpark >= S_RAN, "lhHost.innerHTML = location.hash", SESS_EXPLORE },
        { "s-park-runway", s_park_way, "lhHost.innerHTML = location.hash", SESS_EXPLORE },
        { "s-park-substituted", s_park_sub, "lhHost.innerHTML = location.hash", SESS_EXPLORE },
        { "s-park-sinkstrings", s_park_str, "lhHost.innerHTML = location.hash", SESS_EXPLORE },
        /* …AND THE REST OF THAT PREMISE, WHICH `-ran` ALONE DOES NOT MAKE. `s-park` says this search emits no
           PoC and is still reported; `s-park-ran` says its candidates executed. Neither says the sink was ever
           SEEN by one of them, and until it has been, "the fragment percent-encode set defeated the derivation"
           is a claim about a search that may simply not have got there — the false negative this half exists to
           catch, arriving one rung higher than the detection question it already guards. `-witnessed` is the
           observation that closes it: the context probe reached the write and §13.2.5.1's state was read off
           the string a real run handed it. */
        { "s-park-witnessed", s_park_wit, "lhHost.innerHTML = location.hash", SESS_EXPLORE },
        /* WHICH WRITES EACH SEARCH LEARNS FROM: its own. Either fragment search's probe reaches both `lhHost`
           and `lhQuoted`, and each write is the search whose detection stood there, so each learns exactly one
           witness; a credit leaking across the two searches over one root reads two, one across sources reads
           `lhOther`'s. `s-other-fired` arms the second: `lhOther` is a live markup sink in this run,
           whose own search ran its payload on the injected state no attacker writes. */
        { "s-park-ownwrites", s_park_nwit == 1 && s_quot_nwit == 1, "lhHost.innerHTML = location.hash", SESS_EXPLORE,
          .gate = "s-park-ran" },
        { "s-other-fired",
          s_forced(ss, "innerHTML", "{state}.other", NULL, "[{\"kind\":\"state\",\"name\":\"{state}.other\"}]"), "lhOther.innerHTML", SESS_EXPLORE },
        /* What it builds from them is deliverable or withdrawn. §13.2.5.1 "Data state" is left only through
           `<` and the `lhQuoted` value only through `"`, both of which the fragment set holds. A declared byte
           awaits the delivery probe's measurement (solve_delivered_await), so every escape the search keeps
           carries no byte the source's declaration encodes — a kept one that does is a regressed delivery
           table. A search that builds nothing states why (`why: source-encodes`). */
        { "s-park-keptdeliverable",
          s_park_kept == 0 &&
              (s_park_built || s_field(ss, "innerHTML", LOCATION_HASH_SRC, "\"why\":\"source-encodes\"")),
          "lhHost.innerHTML = location.hash",
          SESS_EXPLORE, .gate = "s-park-ran" },
        /* AND THE NEGATIVE HALF OF THE SAME RUNG, on the sibling that must never solve. The raw-fragment markup
           search writes into §13.2.5.1 "Data state", whose only exit is `<`, and the fragment percent-encode
           set holds it — so nothing of that search may ever reach an executable position. `s-park` already
           asserts it emits no PoC; this asserts the rung BELOW the PoC, which is where a derivation that began
           producing something executable out of the data state would show up first and which a `poc`-shaped
           row cannot see until it has already fired. */
        { "s-park-noescape", st_lpark < S_ESCAPED, "lhHost.innerHTML = location.hash", SESS_EXPLORE, .reach = "s-park-ran" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_hashpark);
