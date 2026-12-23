#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `hashsinks` document (fixture/hashsinks.h). */
static void probes_hashsinks(const char *js, Probe *tab, int *n) {
    /* THE OUTCOME FORK, both halves. Positive: ONE run reached BOTH completions of `JSON.parse` over unknown
       text, which can only happen by a snapshot fork taken inside the builtin — the throw arm carries the real
       SyntaxError, so `catch` ran with a real Error object rather than a shape. Negative: the same builtin over
       a source whose delivery contradicts the parse forked NOTHING and threw, so a completion no value of that
       source can produce was never fabricated. */
    /* FOUR RECORDS AND A VALUE, AND THE VALUE CLAUSE NAMED NONE OF THEM. Three of these are existences of
       three DIFFERENT endpoints, which is legitimate and is why the row is a chain rather than one scope; the
       fourth clause is a claim about `/api/jsonthrew`'s own param and was spelled as a whole-document
       `strstr` for a `validValues` array, so ANY endpoint anywhere whose param carried exactly one
       `SyntaxError` satisfied it — including the raw-source arm two lines below, which emits the same name. */
    const char *jsonfork_why = NULL;
 int jsonfork_tt = 1;
    fold_row(&jsonfork_tt, &jsonfork_why, !!strstr(js, "\"/api/jsonok\""),
             "the SUCCESS completion of JSON.parse over unknown text was never reached: there is no "
             "/api/jsonok record. Both completions from ONE run is the claim, so this half alone is the "
             "snapshot fork inside the builtin not having been taken");
    fold_row(&jsonfork_tt, &jsonfork_why, !!strstr(js, "\"/api/jsonthrew\""),
             "the THROW completion of JSON.parse over unknown text was never reached: there is no "
             "/api/jsonthrew record, so `catch` never ran on that arm");
    fold_value_only(&jsonfork_tt, &jsonfork_why, js, "/api/jsonthrew", "n", "SyntaxError",
                    "the throw arm ran with something that is not a real SyntaxError: /api/jsonthrew's `n` is not "
                    "exactly `SyntaxError`, so `catch` received a shape rather than an Error object");
    fold_row(&jsonfork_tt, &jsonfork_why, !!strstr(js, "\"/api/jsonrawthrew\""),
             "JSON.parse over the RAW source (whose leading `#` contradicts the parse) did not throw: there "
             "is no /api/jsonrawthrew record");
    fold_row(&jsonfork_tt, &jsonfork_why, !strstr(js, "/api/jsonrawok"),
             "JSON.parse over the RAW source FABRICATED a success completion no value of that source can "
             "produce: /api/jsonrawok is in the document. Deliberately asked of the WHOLE document — that "
             "endpoint existing at all is the finding, and only an absence can prove this half");
    const char *ss = js;
    /* THE SOURCE'S BROWSER TRANSFORM, asserted end to end: a breakout through the REAL Location, whose value
       the browser percent-encodes per the fragment set and prefixes with `#`. The apostrophe is not in that set,
       so `'-W-'` arrives intact and fires — and it fires through `'#'-W-''`, the leading `#` included.
       Before the transform existed the payload was handed over raw, so this fired for the wrong reason and an
       HTML-context breakout through the same source would have fired too, which a browser would not. */
    int s_loc = s_poc(ss, "eval", LOCATION_HASH_SRC, "'-" TF_WITNESS "-'");
    /* THE POSITIVE HALF OF THE SAME MECHANISM. The attribute-value write of the same root is a REAL raw-hash
       XSS, and the escape is built entirely out of bytes the fragment set does not hold: the apostrophe leaves
       §13.2.5.37, the solidus is §13.2.5.39's second exit into §13.2.5.40 "Self-closing start tag state" whose
       "Anything else" reconsumes in §13.2.5.32 "Before attribute name state", the injected bare `src` is the
       resource an `onerror` needs to FAIL (§4.8.4.3.5's null-source arm; the img carries none, so §13.2.5.33's
       duplicate-attribute rule does not discard ours), and the filler attribute absorbs the template's own
       closing quote. Every value is
       quoted because the solidus is not an exit from §13.2.5.38 "Attribute value (unquoted) state" — it is
       appended there — so an unquoted value would swallow the rest of the escape. A payload table could not
       have held this: it is a function of the source's measured byte set AND the element the hole is in. */
    /* The document's first statement evals `'` + location.hash + `'`, so the one delivered value must leave that
       eval parsing: each separator is §12.4's `//`, which the markup tokenizer also reads as one. */
    int s_attr  = s_poc(ss, "innerHTML", ATTR_SRC, "'//src//onerror='" TF_WITNESS "'//x9pad='");
    int s_attrd = s_field(ss, "innerHTML", ATTR_SRC, "\"sourceDelivers\":\"\"");
    int st_loc   = s_stage(ss, "eval",      LOCATION_HASH_SRC);
    int st_attr  = s_stage(ss, "innerHTML", ATTR_SRC);
    /* THE ANCHOR DOOR ONTO THE @S URL CLASS — the SAME derived source as `st_attr` above into a DIFFERENT sink
       context, which is what `s_stage`'s two keys partition. `aclick_ran` is the REACHABILITY WITNESS and is
       read FIRST: its fetch carries constants only and stands AFTER the click, so it is non-zero iff
       §4.6.5's activation returned at all — which before the announcement it did not, because the abort at
       that door ended the process. READ THE PAIR AND NOT EITHER ALONE: `ran=1, seen=0` is not the
       announcement failing to happen, it is a statement about WHICH SOURCE IDENTITY SURVIVES THE ATTRIBUTE
       ROUND TRIP — the value goes into the href content attribute and comes back out of it before the
       announcement sees it — and the finding is then that spelling and not this door. `ran=0` makes `seen`
       unreadable in either direction, because nothing downstream of the click ran. */
    int aclick_ran = strstr(ss, "\"url\":\"/api/aclick\"") != NULL;
    int st_aclick  = s_stage(ss, "location", ATTR_SRC);
    int s_loc_wit     = s_witnessed(ss, "eval",      LOCATION_HASH_SRC,   st_loc);
    int s_loc_built   = s_derived  (ss, "eval",      LOCATION_HASH_SRC,   st_loc);
    int s_quot_nwit   = st_attr >= S_SEEN && st_attr < S_FIRED
                            ? s_nwit(ss, "innerHTML", ATTR_SRC) : -1;
    int s_attr_wit    = s_witnessed(ss, "innerHTML", ATTR_SRC,            st_attr);
    int s_attr_built  = s_derived  (ss, "innerHTML", ATTR_SRC,            st_attr);
    int s_loc_sub     = s_substituted(ss, "eval",      LOCATION_HASH_SRC, st_loc);
    int s_loc_str     = s_sinkstrings(ss, "eval",      LOCATION_HASH_SRC, st_loc);
    int s_attr_sub    = s_substituted(ss, "innerHTML", ATTR_SRC,          st_attr);
    int s_attr_str    = s_sinkstrings(ss, "innerHTML", ATTR_SRC,          st_attr);
    int s_loc_way     = s_runway(ss, "eval",      LOCATION_HASH_SRC, st_loc);
    int s_attr_way    = s_runway(ss, "innerHTML", ATTR_SRC,          st_attr);
    int s_attr_dprobe = s_delivery_probed(ss, "innerHTML", ATTR_SRC);
    int s_attr_dmeas  = s_field(ss, "innerHTML", ATTR_SRC,          ",\"sourceDelivers\":");
    DCHECK(!s_loc   || st_loc   == S_FIRED, "the @S fragment-source verdict is green for a record whose own "
                                            "stage says it carries no PoC");
    DCHECK(!s_attr  || st_attr  == S_FIRED, "the @S attribute-value verdict is green for a record whose own "
                                            "stage says it carries no PoC");
    S_LADDER_MONOTONE(ss, "eval",      LOCATION_HASH_SRC, st_loc,   s_loc_str,   s_loc_wit,   s_loc_built);
    S_LADDER_MONOTONE(ss, "innerHTML", ATTR_SRC,          st_attr,  s_attr_str,  s_attr_wit,  s_attr_built);
    S_RUNWAY_MONOTONE("eval",      LOCATION_HASH_SRC, st_loc,   s_loc_sub,   s_loc_str);
    S_RUNWAY_MONOTONE("innerHTML", ATTR_SRC,          st_attr,  s_attr_sub,  s_attr_str);
    S_DELIVERY_MONOTONE("innerHTML", ATTR_SRC,          s_attr_dprobe, s_attr_dmeas);
    const Probe rows[] = {

        { "json-fork", jsonfork_tt, "/api/jsonok", SESS_EXPLORE, jsonfork_why },
        { "s-loc", s_loc, "eval(\"'\" + location.hash + \"'\")", SESS_EXPLORE },
        { "s-attr", s_attr, "lhAttr.innerHTML", SESS_EXPLORE },
        { "s-attr-delivprobe", s_attr_dprobe >= 0, "lhAttr.innerHTML", SESS_EXPLORE },
        { "s-attr-delivran", s_attr_dprobe > 0, "lhAttr.innerHTML", SESS_EXPLORE },
        { "s-attr-delivmeas", s_attr_dmeas, "lhAttr.innerHTML", SESS_EXPLORE },
        { "s-attr-nodeliver", s_attrd, "lhAttr.innerHTML", SESS_EXPLORE },
        { "s-loc-seen", st_loc >= S_SEEN, "eval(\"'\" + location.hash + \"'\")", SESS_EXPLORE },
        { "s-loc-ran", st_loc >= S_RAN, "eval(\"'\" + location.hash + \"'\")", SESS_EXPLORE },
        { "s-loc-runway", s_loc_way, "eval(\"'\" + location.hash + \"'\")", SESS_EXPLORE },
        { "s-loc-substituted", s_loc_sub, "eval(\"'\" + location.hash + \"'\")", SESS_EXPLORE },
        { "s-loc-sinkstrings", s_loc_str, "eval(\"'\" + location.hash + \"'\")", SESS_EXPLORE },
        { "s-loc-witnessed", s_loc_wit, "eval(\"'\" + location.hash + \"'\")", SESS_EXPLORE },
        { "s-loc-derived", s_loc_built, "eval(\"'\" + location.hash + \"'\")", SESS_EXPLORE },
        { "s-loc-atsink", st_loc >= S_ARRIVED, "eval(\"'\" + location.hash + \"'\")", SESS_EXPLORE },
        /* AND THE POSITIVE SEARCH'S OWN STAGES, so a 0 on `s-attr` names one — and now names ONE. The three
           rows that stood here read `seen`, `ran` and `atsink`, and the middle one was computed from `tried`,
           which is raised where a candidate FLOW IS CREATED: it said 1 for a search whose flows the scheduler
           may never have run, so `seen=1 ran=1 atsink=0` was read as "the candidate reaches the sink with the
           wrong bytes" when it is equally the report of a candidate that has never executed an opcode. That
           reading was taken, out loud, about this very row set. The ladder below is five facts read from the
           five fields that ARE them, so each 0 names exactly one thing to do:
             -seeded    the search has candidate flows at all           (`tried`)
             -ran       the WFQ has given one of them the thread        (`turns`)
             -witnessed the CONTEXT PROBE reached the sink              (`witnessed`)
             -derived   a breakout was constructed from what it saw     (`survivedBy` length past `probes`)
             -atsink    a BREAKOUT's own bytes arrived at the sink      (`reached`)
             -escaped   the marker reached an EXECUTABLE position       (`escaped`)
             -fired     the record carries a PoC at all                 (`poc`)
           THE LAST TWO ARE THE ROWS THIS SET WAS MISSING WHEN IT FIRST ANSWERED. Climbing every rung to
           `-atsink` and stopping there left `-atsink=1, s-attr=0` naming three different things: an arrival by
           one of the two spellings the derivation builds before it has measured anything (both of which carry
           the marker into an attribute VALUE and can never fire — measured against the real parser, see the
           ladder's own comment), a marker sitting in a real handler that never called, and a fire whose PoC is
           not the text `s-attr` names. `-escaped` splits the first from the second and `-fired` splits both
           from the third, which is a state this file's own DCHECK anticipated in prose and gave no row.
           `s-attr` STAYS THE VERDICT and is not one of these: it asserts the payload TEXT, and `-fired`
           asserts only that some payload fired, so the pair reading `fired=1, s-attr=0` is a regressed
           derivation and reading `fired=0` is a search that has not solved. Two facts, two rows. */
        { "s-attr-seen", st_attr >= S_SEEN, "lhAttr.innerHTML", SESS_EXPLORE },
        { "s-attr-seeded", st_attr >= S_SEEDED, "lhAttr.innerHTML", SESS_EXPLORE },
        { "s-attr-ran", st_attr >= S_RAN, "lhAttr.innerHTML", SESS_EXPLORE },
        { "s-attr-runway", s_attr_way, "lhAttr.innerHTML", SESS_EXPLORE },
        { "s-attr-substituted", s_attr_sub, "lhAttr.innerHTML", SESS_EXPLORE },
        { "s-attr-sinkstrings", s_attr_str, "lhAttr.innerHTML", SESS_EXPLORE },
        { "s-attr-witnessed", s_attr_wit, "lhAttr.innerHTML", SESS_EXPLORE },
        { "s-attr-derived", s_attr_built, "lhAttr.innerHTML", SESS_EXPLORE },
        { "s-attr-atsink", st_attr >= S_ARRIVED, "lhAttr.innerHTML", SESS_EXPLORE },
        { "s-attr-escaped", st_attr >= S_ESCAPED, "lhAttr.innerHTML", SESS_EXPLORE },
        { "s-attr-fired", st_attr >= S_FIRED, "lhAttr.innerHTML", SESS_EXPLORE },
        /* THE ANCHOR DOOR, LOWEST RUNG FIRST — and the lowest rung here is not an @S stage at all, it is
           whether the statement's own tail ran. Keyed on `lhLink.click()`, which only that statement puts in
           the document, so these two select on it and on nothing else. */
        { "aclick-ran", aclick_ran, "lhLink.click()", SESS_EXPLORE },
        { "aclick-seen", st_aclick >= S_SEEN, "lhLink.click()", SESS_EXPLORE },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_hashsinks);
