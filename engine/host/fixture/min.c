#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "fixture/min.h"

/* The rows of the `min` document. */
static void probes_min(const char *js, Probe *tab, int *n) {
    /* OPAQUE ITERATION over unknown injected state. `state.items` has no length, so LengthOfArrayLike has no
       answer and every length is a world: the walk is a CHAIN of per-position outcome forks. Two facts are
       asserted and both are the point. (1) The two element reads are INDEPENDENT SOURCES — {state}.items.0 and
       {state}.items.1 — never one source answered twice, which is what the per-POSITION key in the outcome seam
       exists to guarantee. (2) `n` carries more than one value, because a chain that forked would report the
       length of each arm; one length would mean the walk decided a bound instead of forking it. This statement
       had NO row here at all, so nothing asserted it in either document — the fixture's own rule is that a probe
       which is not declared does not exist.
       THE SECOND FACT WAS NOT BEING ASSERTED. It read `strstr(js, "\"n\"")`, which is TRUE of every run that
       emits this endpoint at all — the statement always builds `?n=`, so the term could not fail, and the row
       reported the forked walk while checking only that the walk had happened once. The count is what the claim
       is about, so the count is what is read; the endpoint's own presence is subsumed by asking for it.
       AND THE FIRST FACT IS A CLAIM ABOUT WHICH PARAM CARRIED WHICH POSITION, WHICH AN UNSCOPED PAIR CANNOT
       MAKE. The statement is `?n=' + _af.length + '&a=' + _af[0] + '&b=' + _af[1]`, so the per-POSITION key
       this row exists to guarantee is exactly that `a` carries position 0's source and `b` carries position
       1's. Two whole-document `strstr`s assert only that both shapes exist SOMEWHERE, which is satisfied by a
       seam that answered one source twice and let the other shape reach the document from any other value on
       any other statement — and by a seam that SWAPPED them, which is the per-position key being wrong in the
       one way this row is named for. Scoped, each clause is about one param and is false when that param
       carries the other position's source.
       THE MATCH IS WHOLE, WHICH IS THE HALF THE SCAN CANNOT SEE. `{state}.items.1` is a PREFIX of
       `{state}.items.10`, and this is the one statement in the fixture whose sources are indexed by a walk
       with no length — §NO BOUNDS makes the per-position chain unbounded, so the tenth position is a shape
       this statement's own machinery can mint. probegate names that blind spot in its own footer ("a value
       built from a loop counter"), so no static scan of this file will ever report it: a containment test here
       is a row that a longer index answers, and whole-value equality is what removes the axis rather than
       out-running it. Today no arm emits `{state}.items.10` into the document, so the collision is REACHABLE
       IN PRINCIPLE and not reachable at this revision — the conversion is made for the per-param join above,
       and the prefix hazard is closed as a consequence rather than as the reason. */
    const char *optiter_why = NULL;
 int optiter_tt = 1;
    fold_row(&optiter_tt, &optiter_why, strstr(js, "\"/api/optiter\"") != NULL,
             "NOT REACHED: there is no /api/optiter record at all, so this run never walked `state.items`. "
             "That is the SCHEDULE and says nothing about whether an opaque iteration forks per position");
    fold_row(&optiter_tt, &optiter_why, param_value_count(js, "/api/optiter", "n") > 1,
             "the statement RAN and /api/optiter's `n` carries ONE length: the walk DECIDED a bound instead "
             "of forking it, so LengthOfArrayLike answered a question that has no answer");
    fold_row(&optiter_tt, &optiter_why, param_value_is(js, "/api/optiter", "a", "{state}.items.0"),
             "the statement RAN and /api/optiter's `a` does not carry `{state}.items.0` as a whole value: "
             "position 0's read is not an independent source on its own param — the per-POSITION key in the "
             "outcome seam answered some other position here, or answered one source twice");
    fold_row(&optiter_tt, &optiter_why, param_value_is(js, "/api/optiter", "b", "{state}.items.1"),
             "the statement RAN and /api/optiter's `b` does not carry `{state}.items.1` as a whole value: "
             "position 1's read is not an independent source on its own param — the per-POSITION key in the "
             "outcome seam answered some other position here, or answered one source twice");
    /* HTML §8.1.7.1's runnable task over §9.3.3 step 8's targetWindow: a message posted to a navigable's initial
       about:blank is not delivered to the document its navigation loads. */
    const char *blankpost_why = NULL;
    int blankpost_tt = 1;
    fold_row(&blankpost_tt, &blankpost_why, strstr(js, "\"/api/blankpost") != NULL,
             "NOT REACHED: there is no /api/blankpost record, so the srcdoc document never received the message "
             "posted after its load");
    fold_value_only(&blankpost_tt, &blankpost_why, js, "/api/blankpost", "v", "late",
             "the srcdoc document received a message other than `late`: the one posted to its navigable's initial "
             "about:blank before the load was delivered to the loaded document, whose Window was not the target");
    const Probe rows[] = {
        { "optiter", optiter_tt, "/api/optiter", SESS_EXPLORE, optiter_why },
        { "blank-post", blankpost_tt, "/api/blankpost", SESS_EXPLORE, blankpost_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_min);

/* The rows of the `min` document that the generator-sharing statements answer. */
static void probes_min_genshare(const char *js, Probe *tab, int *n) {
    /* §27.8.3.3 GeneratorResume across a fork made outside the generator's body: each arm resumes the
       baseline generator once, so each reads its second yield, and nothing else. */
    const char *genshare_why = NULL;
    int genshare_tt = 1;
    FORK_ROW(js, &genshare_tt, &genshare_why, "/api/genshare", "v",
             "a generator suspended across a fork outside its body, resumed once by each arm",
             "sg2A", "sg2P");
    fold_row(&genshare_tt, &genshare_why,
             param_value_count_of(js, "/api/genshare", "v", "sg2A") +
             param_value_count_of(js, "/api/genshare", "v", "sg2P") == param_value_count(js, "/api/genshare", "v"),
             "a /api/genshare value is neither `sg2A` nor `sg2P`: an arm resumed a generator state record its "
             "sibling had already advanced, so the two arms share one [[GeneratorState]]");
    /* §27.9.3.7 AsyncGeneratorEnqueue and the body run across a fork made outside the async generator's body:
       each arm's request settles with the second yield, and nothing else. */
    const char *agenshare_why = NULL;
    int agenshare_tt = 1;
    FORK_ROW(js, &agenshare_tt, &agenshare_why, "/api/agenshare", "v",
             "an async generator suspended across a fork outside its body, resumed once by each arm",
             "ag2A", "ag2P");
    fold_row(&agenshare_tt, &agenshare_why,
             param_value_count_of(js, "/api/agenshare", "v", "ag2A") +
             param_value_count_of(js, "/api/agenshare", "v", "ag2P") == param_value_count(js, "/api/agenshare", "v"),
             "a /api/agenshare value is neither `ag2A` nor `ag2P`: an arm wrote an async generator record its "
             "sibling had already advanced, so the two arms share one [[AsyncGeneratorState]] and queue");
    const Probe rows[] = {
        { "genshare", genshare_tt, "/api/genshare", SESS_EXPLORE, genshare_why },
        { "agenshare", agenshare_tt, "/api/agenshare", SESS_EXPLORE, agenshare_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_min_genshare);
