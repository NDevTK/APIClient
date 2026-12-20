#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `statesinks` document (fixture/statesinks.h). */
static void probes_statesinks(const char *js, Probe *tab, int *n) {
    /* @S: the eval sink reached by concolic state.code, breakout constructed + fire-verified. Read from the
       ONE document above — there is no second line to keep in step with it. */
    const char *ss = js;
    /* @S JS: the eval sink's argument is scanned per ECMAScript §12 and the hole is in §12.9.4's
       SingleStringCharacters, so the DERIVED escape is that production's own exit and nothing longer — the
       quote, a `;` because §12.10 inserts none on the same line, and `//` to discard the page's orphaned
       closing quote. The deleted CANDS_JS wrote a second `;` that no §12 rule asks for, and the assertion
       carried it; a payload one byte longer than the state requires is exactly what a derivation must stop
       producing, so the expected text is the derivation's. @S HTML: fire-verified via Lexbor re-parse. */
    int s_eval = s_poc(ss, "eval", "{state}.code", "';" TF_WITNESS "//");
    /* THE SECOND §12 STATE, and it is the half that distinguishes a derivation from a renamed table: the same
       sink class, a different lexical state, and an escape no fixed list contained. The expected text is
       JSON-escaped because the escape IS a LineTerminator — §12.4 puts it outside the comment — so what the
       report carries is a backslash and an `n`, not a byte a payload table could have spelled. */
    int s_evalc = s_poc(ss, "eval", "{state}.note", "\\n" TF_WITNESS);
    /* Either firing element solve_html derives fires at a connected write: the iframe at its insertion, the
       nested svg at its pop. */
    int s_html = s_poc(ss, "innerHTML", "{state}.html", "<iframe onload=" TF_WITNESS ">") ||
                 s_poc(ss, "innerHTML", "{state}.html", "<svg><svg onload=" TF_WITNESS ">");
    int s_url = s_poc(ss, "location", "{state}.next", "javascript:" TF_WITNESS);
    /* THE STAGES BEHIND EACH OF THOSE ROWS. The rows above assert the PAYLOAD TEXT, which only a real
       derivation followed by a real fire can produce, and nothing here relaxes them — these say WHERE a run
       that has not got there yet has got to. `-derived` is a search whose candidate list has grown past the
       probes its class opens with, which for a DERIVED class means the derivation constructed a breakout;
       SINK_URL declares SINK_DERIVE_NONE and opens with its two written-down vectors, so it has no `-derived`
       row and asking for one would be a claim about a mechanism that class has not got. */
    int st_eval  = s_stage(ss, "eval",      "{state}.code");
    int st_evalc = s_stage(ss, "eval",      "{state}.note");
    int st_html  = s_stage(ss, "innerHTML", "{state}.html");
    int st_url   = s_stage(ss, "location",  "{state}.next");
    /* The two producer facts that split `-ran=1, -atsink=0`, read for every derived search (s_witnessed and
       s_derived state why the pair is the right two facts): every @S search of this fixture derives its
       breakouts, the `location` ones from the URL parser's state at the probe, so for each a 0 on `-atsink`
       names several states until the pair separates them. */
    int s_eval_wit    = s_witnessed(ss, "eval",      "{state}.code",      st_eval);
    int s_eval_built  = s_derived  (ss, "eval",      "{state}.code",      st_eval);
    int s_evalc_wit   = s_witnessed(ss, "eval",      "{state}.note",      st_evalc);
    int s_evalc_built = s_derived  (ss, "eval",      "{state}.note",      st_evalc);
    int s_html_wit    = s_witnessed(ss, "innerHTML", "{state}.html",      st_html);
    int s_html_built  = s_derived  (ss, "innerHTML", "{state}.html",      st_html);
    int s_url_wit     = s_witnessed(ss, "location",  "{state}.next",      st_url);
    int s_url_built   = s_derived  (ss, "location",  "{state}.next",      st_url);
    /* AND THE TWO RUNGS BELOW THEM, FOR ALL SEVEN SEARCHES — the URL one included, which is the whole reason
       these are read here and not inside the deriving set above. See s_substituted for what each 0 names; what
       belongs here is that this is the FIRST time anything in this file has read a fact whose observation site
       is on the runway. Every rung the ladder had sat AT or PAST the sink, which is §@S(i)'s named failure
       ("not a distance at all, it is the outcome restated"), and the producer had been emitting the missing
       one on every parked entry the whole time. */
    int s_eval_sub    = s_substituted(ss, "eval",      "{state}.code",    st_eval);
    int s_eval_str    = s_sinkstrings(ss, "eval",      "{state}.code",    st_eval);
    int s_evalc_sub   = s_substituted(ss, "eval",      "{state}.note",    st_evalc);
    int s_evalc_str   = s_sinkstrings(ss, "eval",      "{state}.note",    st_evalc);
    int s_html_sub    = s_substituted(ss, "innerHTML", "{state}.html",    st_html);
    int s_html_str    = s_sinkstrings(ss, "innerHTML", "{state}.html",    st_html);
    int s_url_sub     = s_substituted(ss, "location",  "{state}.next",    st_url);
    int s_url_str     = s_sinkstrings(ss, "location",  "{state}.next",    st_url);
    /* …AND THE RUNG BELOW ALL FOURTEEN OF THOSE, FOR EVERY ONE OF THE SEVEN SEARCHES. It is read here rather
       than for a chosen few for the reason the block above states about `-witnessed`: a rung computed for one
       search out of seven is a rung whose ABSENCE and whose ZERO read alike for the other six, which is the
       tell §@S names and which this file has already committed once. The seven are the whole of what the
       fixture drives, and `runwayPerMille` is emitted unconditionally on every parked entry. */
    int s_eval_way    = s_runway(ss, "eval",      "{state}.code",    st_eval);
    int s_evalc_way   = s_runway(ss, "eval",      "{state}.note",    st_evalc);
    int s_html_way    = s_runway(ss, "innerHTML", "{state}.html",    st_html);
    int s_url_way     = s_runway(ss, "location",  "{state}.next",    st_url);
    /* …AND THE TWO SETS ARE HELD AGAINST EACH OTHER, WHICH IS WHAT WOULD HAVE CAUGHT THE FALSE GREEN THE DAY
       IT APPEARED. A verdict row and its stage row are computed from the SAME bytes about the SAME record, so
       "this PoC is fire-verified" and "this record carries no PoC" cannot both be true — and they stood side
       by side in one smoke line (`s-url=1` beside `s-url-atsink=0`) for as long as the verdict was three loose
       greps over the whole document. Two rows that can disagree and are never compared are two rows the reader
       has to notice by eye, which is the same failure as a field nobody reads.
       ONE DIRECTION ONLY, because only one of them is an implication: a FIRED row demands S_FIRED, while a
       0 verdict beside S_FIRED would be a record whose PoC text is not the one the derivation must produce —
       which is a real state the fixture must be able to report rather than crash on, and it is exactly what a
       regressed derivation looks like. */
    DCHECK(!s_eval  || st_eval  == S_FIRED, "the @S eval verdict is green for a record whose own stage says it "
                                            "carries no PoC — one of the two is not reading the record it names");
    DCHECK(!s_evalc || st_evalc == S_FIRED, "the @S eval-comment verdict is green for a record whose own stage "
                                            "says it carries no PoC");
    DCHECK(!s_html  || st_html  == S_FIRED, "the @S markup verdict is green for a record whose own stage says "
                                            "it carries no PoC");
    DCHECK(!s_url   || st_url   == S_FIRED, "the @S URL verdict is green for a record whose own stage says it "
                                            "carries no PoC — this is the pair that stood contradictory in the "
                                            "smoke line, satisfied out of a parked search's own candidate list");
    /* AND THE LADDER IS MONOTONE, WHICH IS WHAT STOPS A DEAD STATE BEING REACHED IN SILENCE — HELD FOR EVERY
       DERIVED SEARCH AND NOT FOR THE ONE THAT HAPPENED TO HAVE THE ROWS. The four implications live in
       S_LADDER_MONOTONE, which states them once and is EXPANDED at each site so the crash names the search;
       what belongs here is that the set is the same six searches whose middle rungs are read above, so a
       search cannot gain a row without gaining the invariants that keep the row honest, and the URL search is
       absent from both for the one reason (it derives nothing, so there is no witness for any of these to be
       about). */
    S_LADDER_MONOTONE(ss, "eval",      "{state}.code",    st_eval,  s_eval_str,  s_eval_wit,  s_eval_built);
    S_LADDER_MONOTONE(ss, "eval",      "{state}.note",    st_evalc, s_evalc_str, s_evalc_wit, s_evalc_built);
    S_LADDER_MONOTONE(ss, "innerHTML", "{state}.html",    st_html,  s_html_str,  s_html_wit,  s_html_built);
    S_LADDER_MONOTONE(ss, "location",  "{state}.next",    st_url,   s_url_str,   s_url_wit,   s_url_built);
    /* AND THE RUNWAY HALF, HELD FOR ALL SEVEN — the URL search is in this set and absent from the one above
       for the one reason both lists give: it derives nothing, so it has no witness and no build for those
       invariants to be about, and it substitutes and meets sinks exactly like every other search. */
    S_RUNWAY_MONOTONE("eval",      "{state}.code",    st_eval,  s_eval_sub,  s_eval_str);
    S_RUNWAY_MONOTONE("eval",      "{state}.note",    st_evalc, s_evalc_sub, s_evalc_str);
    S_RUNWAY_MONOTONE("innerHTML", "{state}.html",    st_html,  s_html_sub,  s_html_str);
    S_RUNWAY_MONOTONE("location",  "{state}.next",    st_url,   s_url_sub,   s_url_str);
    const Probe rows[] = {
        { "s-eval", s_eval, "state.code", SESS_EXPLORE },
        { "s-evalc", s_evalc, "state.note", SESS_EXPLORE },
        { "s-html", s_html, "innerHTML = '<div>' + state.html + '</div>'", SESS_EXPLORE },
        { "s-url", s_url, "state.next", SESS_EXPLORE },
        /* THE STAGES, so a 0 above names one. Each row carries its parent's key, so selection is unchanged.
           AND THE FOUR DERIVED LADDERS ARE THE SEVEN-RUNG ONE, NOT A THREE-RUNG PREFIX OF IT. `-seen`/`-ran`/
           `-atsink` alone leaves `-atsink=0` standing for four states — never scheduled, scheduled and never
           got to the sink, got there and built no escape, built one that never arrived — of which `-ran`
           splits off only the first. The two the producer emits and nothing read are `-witnessed` (the CONTEXT
           PROBE reached the sink: `witnessed`) and `-derived` (an escape was constructed from what it saw:
           `survivedBy` length past `probes`), and they are in the order the search climbs them, between the
           scheduling rung and the arrival rung, because that is where the two missing facts sit.
           THE URL LADDER STAYS THREE RUNGS AND THAT IS A STATEMENT RATHER THAN AN OMISSION: SINK_URL declares
           SINK_DERIVE_NONE, its first seeded candidate is already a breakout, and its record carries no
           `witnessed` at all — so it climbs from `-ran` straight to `-atsink` with nothing in between, and
           that is exactly why it is the one search of the five that arrives. */
        { "s-eval-seen", st_eval >= S_SEEN, "state.code", SESS_EXPLORE },
        { "s-eval-ran", st_eval >= S_RAN, "state.code", SESS_EXPLORE },
        /* THE RUNG ON THE RUNWAY AND THE ONE ABOVE IT. `-substituted` is the only row in this table read off an
           observation site STRICTLY BEFORE the sink (the SOURCE READ, in the component that performs the
           substitution), which is what §@S(i) requires of a distance and what nothing here had. Its 0 over
           `-ran=1` says a gate IN FRONT OF THE SOURCE is turning these flows away — a statement about the path,
           not about the payload, the filter or the sink — and it is the one rung that carries information while
           `-witnessed` and everything above it sit behind a search the WFQ has barely served. `-sinkstrings`
           is the next one up and its site IS a sink: it splits "the bytes are in the program and no
           code-execution sink has run while they were live" from "sinks RAN and none of their strings held a
           byte of this search's probe". See s_substituted for the producer facts and why every class has both.
        */
        { "s-eval-runway", s_eval_way, "state.code", SESS_EXPLORE },
        { "s-eval-substituted", s_eval_sub, "state.code", SESS_EXPLORE },
        { "s-eval-sinkstrings", s_eval_str, "state.code", SESS_EXPLORE },
        { "s-eval-witnessed", s_eval_wit, "state.code", SESS_EXPLORE },
        { "s-eval-derived", s_eval_built, "state.code", SESS_EXPLORE },
        { "s-eval-atsink", st_eval >= S_ARRIVED, "state.code", SESS_EXPLORE },
        { "s-evalc-seen", st_evalc >= S_SEEN, "state.note", SESS_EXPLORE },
        { "s-evalc-ran", st_evalc >= S_RAN, "state.note", SESS_EXPLORE },
        { "s-evalc-runway", s_evalc_way, "state.note", SESS_EXPLORE },
        { "s-evalc-substituted", s_evalc_sub, "state.note", SESS_EXPLORE },
        { "s-evalc-sinkstrings", s_evalc_str, "state.note", SESS_EXPLORE },
        { "s-evalc-witnessed", s_evalc_wit, "state.note", SESS_EXPLORE },
        { "s-evalc-derived", s_evalc_built, "state.note", SESS_EXPLORE },
        { "s-evalc-atsink", st_evalc >= S_ARRIVED, "state.note", SESS_EXPLORE },
        { "s-html-seen", st_html >= S_SEEN, "innerHTML = '<div>' + state.html + '</div>'", SESS_EXPLORE },
        { "s-html-ran", st_html >= S_RAN, "innerHTML = '<div>' + state.html + '</div>'", SESS_EXPLORE },
        { "s-html-runway", s_html_way, "innerHTML = '<div>' + state.html + '</div>'", SESS_EXPLORE },
        { "s-html-substituted", s_html_sub, "innerHTML = '<div>' + state.html + '</div>'", SESS_EXPLORE },
        { "s-html-sinkstrings", s_html_str, "innerHTML = '<div>' + state.html + '</div>'", SESS_EXPLORE },
        { "s-html-witnessed", s_html_wit, "innerHTML = '<div>' + state.html + '</div>'", SESS_EXPLORE },
        { "s-html-derived", s_html_built, "innerHTML = '<div>' + state.html + '</div>'", SESS_EXPLORE },
        { "s-html-atsink", st_html >= S_ARRIVED, "innerHTML = '<div>' + state.html + '</div>'", SESS_EXPLORE },
        { "s-url-seen", st_url >= S_SEEN, "state.next", SESS_EXPLORE },
        { "s-url-ran", st_url >= S_RAN, "state.next", SESS_EXPLORE },
        /* AND THE URL SEARCH HAS BOTH, WHICH IS THE ASYMMETRY WORTH READING. It declares SINK_DERIVE_NONE, so it
           has no `-witnessed` and no `-derived` and its ladder used to go `-ran` straight to `-atsink` — a jump
           over the entire runway AND the sink-observation rung, on the one search whose first seeded candidate
           is already a breakout. These two are emitted unconditionally for every parked entry, so here they say
           the most they can say anywhere: with no derivation to wait on, `-ran=1, -substituted=0` is a pure
           statement about the path in front of the source read. */
        { "s-url-runway", s_url_way, "state.next", SESS_EXPLORE },
        { "s-url-substituted", s_url_sub, "state.next", SESS_EXPLORE },
        { "s-url-sinkstrings", s_url_str, "state.next", SESS_EXPLORE },
        { "s-url-atsink", st_url >= S_ARRIVED, "state.next", SESS_EXPLORE },
        { "s-url-witnessed", s_url_wit, "state.next", SESS_EXPLORE },
        { "s-url-derived", s_url_built, "state.next", SESS_EXPLORE },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_statesinks);
