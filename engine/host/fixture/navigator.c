#include "test_forced_rows.h"
#include "core/frame/display.h"

/* The rows of the `navigator` document. */
static void probes_navigator(const char *js, Probe *tab, int *n) {
    /* THE HEADLINE @H CLAIM, WHICH THREE UNSCOPED CLAUSES WERE ASSERTING AS THREE UNRELATED EXISTENCES. The
       statement is `fetch('/api/u?uid=' + state.id)`, so what this row is about is ONE param of ONE endpoint
       carrying ONE value: `uid` on `/api/u` is `{state}.id`. What it ASKED was whether `/api/u` appears, and
       whether the six bytes `"uid"` appear ANYWHERE, and whether `{state}.id` appears ANYWHERE — three
       questions no clause of which is about the other two.
       THE JOIN IS THE WHOLE ASSERTION AND IT WAS THE ONE PART NOT BEING MADE. `"uid"` is satisfied by a param
       NAME as readily as by a value — it IS this endpoint's own param name, emitted whatever the value turned
       out to be — so the middle clause is true on every run that reaches the statement at all, whatever
       happened to the source. That leaves the row resting on `{state}.id` appearing SOMEWHERE, which is a
       claim about the document and not about this param: the day a second statement carries that shape, a
       `state.id` that had collapsed to a bare concrete here — the exact loss this row exists to catch, since a
       concolic root losing its shape is what makes a gated endpoint unreachable — would still read green.
       `param_value_is` asks the join directly and matches the value WHOLE, so neither a longer shape derived
       from this source (`{state}.id.toString()`, composed by solver/concolic.c over its operand) nor a
       same-named param on another endpoint can answer it.
       AND THE EXISTENCE CLAUSE IS SPLIT OFF because the two failures take opposite actions: no record at all is
       the SCHEDULE not having reached the statement, and a record whose `uid` carries something else is the
       CONCOLIC having been lost between the source and the param. A single 0 named both. */
    const char *uid_why = NULL;
 int has_uid_param = 1;
    fold_row(&has_uid_param, &uid_why, strstr(js, "\"/api/u\"") != NULL,
             "NOT REACHED: there is no /api/u record at all, so this run never answered the statement "
             "`fetch('/api/u?uid=' + state.id)`. That is the SCHEDULE and says nothing about whether a "
             "concolic source survives into an @H param");
    fold_row(&has_uid_param, &uid_why, param_value_is(js, "/api/u", "uid", "{state}.id"),
             "the statement RAN and /api/u's `uid` does not carry `{state}.id` as a whole value: the record "
             "EXISTS and the SOURCE was lost between `state.id` and the param — a collapse to the bare "
             "example, or a shape derived from it where the row asks for the source itself");
    /* THE HOLE THAT STANDS OVER SEVERAL EXAMPLE SEGMENTS — the claim `path-example` above cannot make,
       because ITS hole covers exactly one and that is the case an equal-count aligner already answered. The
       product's own spelling is the same shape one region to the left (`fetch(cfg.apiBase + "/v1/users/" +
       id)`, where the run spans the scheme), and this document has no source whose example is a whole origin;
       what it has is one whose example holds a `/`, which is the same question asked of the same walk.
       THE VALUE IS COUNTED AND NOT SPELLED. It is `navigator.userAgent`'s example, a `#define` in
       core/frame/navigator.c that no header exports, so asserting the bytes here would be a SECOND COPY of a
       constant this file cannot include — and the day that constant is edited the row would redden for a
       reason that is not about the engine. What the widening moves is a 0 to a 1: before it the alignment
       failed on the segment counts alone, so every param on this address carried no value.
       `path-example` AND `path-param` ARE THIS ROW'S NEGATIVE CONTROL and are deliberately not restated
       here. Both of their holes cover exactly ONE segment, so `path_align`'s own equal-count assertion forces
       their spans to 1 and their answers are the ones the equal-count matcher gave; a widening that moved
       them reddens THOSE rows, which is what says whether a red here is this case or the whole aligner. */
    const char *path_run_why = NULL;
 int path_run = 1;
    fold_row(&path_run, &path_run_why, !!strstr(js, "\"/api/ua/{navigator.userAgent}/v4\""),
             "NOT REACHED: there is no /api/ua/{navigator.userAgent}/v4 record at all, so the multi-segment "
             "statement never ran and the clause below is not being reported on. That is the SCHEDULE");
    fold_row(&path_run, &path_run_why,
             param_value_count(js, "/api/ua/{navigator.userAgent}/v4", "navigator.userAgent") >= 1,
             "the record EXISTS and its PATH hole `navigator.userAgent` carries NO value — that hole stands "
             "over a RUN of example segments because the value the code computed holds a `/`, so a valueless "
             "param here is path_align refusing an address whose reading is unique, or path_scan reading the "
             "run at the wrong boundary");
    /* THE SAME HOLE ONE HALF OF THE ADDRESS OVER — A QUERY HOLE STANDING OVER A RUN OF EXAMPLE PAIRS, which
       is the claim `query_align` landed WITHOUT A WITNESS and said so in its own commit. The row is here
       rather than a clause of `path-run` because the two walks are two functions over two grammars: the path
       aligns `/`-separated segments with no anchor, and the query aligns `&`-separated pairs whose run must
       BEGIN at a pair carrying the shape pair's own name, which is a refusal the path half does not make.
       THE EQUAL-COUNT POPULATION IS GUARDED BY AN ASSERT AND NOT BY A ROW, AND NO ROW CAN GUARD IT. The
       widening's own landing commit named `path-example` and `path-param` as this case's negative controls,
       and re-deriving that is what this paragraph is: BOTH halves of it are wrong, in two different ways,
       and the second is the one worth keeping.
       `path-param` HAS NO QUERY AT ALL — `fetch('/v1/users/' + state.id + '/posts', {…})`, and
       `endpoint_record` calls `kv_pairs` only for a display holding a `?` with a byte after it — so it has
       zero query params and controls nothing about this walk. That is an ordinary miscount.
       `path-example`'s query pair IS equal-count (`deep=1` in the shape and `deep=1` in the example, ONE
       pair each), and it STILL cannot be a control, which is the structural half: at equal counts the two
       matchers emit the SAME BYTES. A literal pair like `deep` takes the shape's own value under every
       alignment and under none, and a HOLE at equal counts is forced to span one, whose run end IS the first
       pair's end — so `kv_pairs` writes `evn` either way. A row over such a param is the check whose two
       sides cannot disagree, and this document has no query row that a regression at equal counts could
       redden. What holds that case is `query_align`'s own `DCHECK(n != m || span[i] == 1)`, which ABORTS a
       dev build; restating it as a probe row would be the second copy §AN-AUDITOR-DERIVES-THE-RULE forbids,
       and it would read 1 in every build where the abort is compiled in.
       `uid-param` IS A REAL CONTROL AND IS FOR A DIFFERENT ARM. `state.id` determines no example, so
       `kv_pairs` never calls the aligner at all (`ex ? query_align(…) : NULL`) and the param carries its
       SHAPE `{state}.id` — which says the widening left the exampleless query hole reporting what it always
       reported. It is not restated here.
       THE CORRECTION IS RECORDED HERE AND NOT AT `query_align`, WHOSE BANNER NEVER MADE THE CLAIM: it was
       made in a commit message, which is durable, greppable and attributable, and a reader counting this
       walk's controls off it would count two that do not exist and would conclude the equal-count case is
       watched by rows when it is watched by an abort.
       THE THREE CLAUSES ARE ENTAILED AND THE LOWEST 0 IS THE LOCALISATION. The third implies the second (a
       param carrying the run's bytes carries a value the SHAPE does not spell, so its shape held a brace)
       and the second implies the first. There is NO fourth clause over `tail`: its shape value holds no
       brace, so `kv_pairs` emits the SHAPE for it under every alignment and under none, and an assertion
       that reads `z` in every world is the check whose two sides cannot disagree. */
    /* URL §4.4 "URL parsing" path state's two exits, one row each, over the navigator document's two statements.
       A segment ends at a `/` the page wrote, so `{screen.width}/2`, whose `/` is the division's, is one hole: the
       record is spelled `{screen.width/2}` and its param carries the quotient. The example is computed from
       core/frame/display.h's own answer, so this row holds no copy of the modelled width. */
    const char *path_slash_why = NULL;
 int path_slash = 1;
    char path_slash_want[32];
    snprintf(path_slash_want, sizeof path_slash_want, "%.17g", display_screen().width / 2.0);
    fold_row(&path_slash, &path_slash_why, !!strstr(js, "\"/api/pdiv/"),
             "NOT REACHED: there is no /api/pdiv record at all, so the division statement never ran. That is "
             "the SCHEDULE");
    fold_row(&path_slash, &path_slash_why, !strstr(js, "\"/api/pdiv/{screen.width}/2\""),
             "the division's `/` was read as a segment separator: the record splits one hole into `{screen.width}` "
             "and a literal `2`, which is path_scan splitting on a byte the page did not write");
    fold_row(&path_slash, &path_slash_why,
             param_value_is(js, "/api/pdiv/{screen.width/2}", "screen.width/2", path_slash_want),
             "the record is spelled as one hole and its param `screen.width/2` does not carry the quotient — "
             "path_align did not line the example's one segment up with the hole");
    /* And the path ends at a `?` no page byte wrote: the data block's `k/j?x=1` is one hole's value over two
       segments and the query after them, so the param carries all of it. A value of `k/j` is the example cut at
       its first `?` as though the page had written that `?`. */
    const char *path_query_why = NULL;
 int path_query = 1;
    fold_row(&path_query, &path_query_why, !!strstr(js, "\"/api/pend/{script#pq}\""),
             "NOT REACHED: there is no /api/pend/{script#pq} record at all, so the data-block statement never "
             "ran. That is the SCHEDULE");
    fold_row(&path_query, &path_query_why,
             param_value_is(js, "/api/pend/{script#pq}", "script#pq", "k/j?x=1"),
             "the record EXISTS and its hole does not carry `k/j?x=1` — the example was cut at a `?` the shape "
             "does not have, so the hole lost the query its value carried on into");
    const char *query_run_why = NULL;
 int query_run = 1;
    fold_row(&query_run, &query_run_why, !!strstr(js, "\"/api/qrun\""),
             "NOT REACHED: there is no /api/qrun record at all, so the data-block statement never ran and "
             "the clauses below are not being reported on. That is the SCHEDULE, and it says nothing "
             "whatever about how a query hole is aligned");
    fold_row(&query_run, &query_run_why,
             emitted_record_has(js, "/api/qrun",
                                "\"name\":\"f\",\"location\":\"query\",\"valueClass\":\"unknown\""),
             "the record EXISTS and its `f` param is not a HOLE: `valueClass` is `concrete`, so "
             "`document.getElementById('qrun').textContent` reached the address as a plain string and there "
             "was no alignment question to ask. THAT IS THE §4.12.1 DATA-BLOCK MINT AND NOT THE ALIGNER — "
             "core/loader/data_block.c wraps the child text content of a `script` whose type is none of the "
             "four HTML §4.12.1.1 names, and this block's type is `application/x-www-form-urlencoded` — and "
             "it is its own clause for exactly that reason");
    fold_row(&query_run, &query_run_why,
             param_value_is(js, "/api/qrun", "f", "a=1&page=2"),
             "the `f` param IS a hole and does not carry the RUN it stands over. Two readings and they take "
             "different work: `{script#qrun}` there is `query_align` refusing an address whose reading is "
             "unique — the shape holds two pairs and the example three, which is the count difference the "
             "widening exists for — while `a=1` alone is the alignment having succeeded and `kv_pairs` "
             "reading the run at its FIRST pair's value instead of from that value's start to the end of "
             "the last pair");
    /* THE NAVIGATOR GATES. A UA sniff and a touch check are where a real bundle hides its other endpoints, and
       both are exactly the shape that would be LOST if the member were bare-concrete: the example decides one
       arm and the sibling is never reached. Both arms present is the whole claim.
       AND `touch` WAS ENTAILED BY THIS ROW'S OWN FIRST CLAUSE. The world token is a substring of the very
       endpoint the presence clause asks for — `"/api/touch"` CONTAINS `touch` — so the two-world row was a
       one-clause row: reaching the statement at all satisfied both terms, and the `mouse` arm was the only
       thing it could ever lose. `untouched`, which the §4.4 clone statement emits, satisfied it too.
       THE OTHER TWO GO THE SAME WAY, and not because they were caught lying: `other` is a substring of the
       `https://other.test/p` this document opens, and nothing in the layout pair collides today. A mint is a
       claim about every token the document will EVER emit and scoping is the only proof of it, so a row that
       is safe by inspection and one that is safe by construction must not sit in one block looking alike. */
    const char *uafork_why = NULL;
 int uafork_tt = 1;
    FORK_ROW(js, &uafork_tt, &uafork_why, "/api/uafork", "v",
             "the UA-sniff gate, whose concolic userAgent must fork rather than decide on its example",
             "chrome", "other");
    const char *touchfork_why = NULL;
 int touchfork_tt = 1;
    FORK_ROW(js, &touchfork_tt, &touchfork_why, "/api/touch", "v",
             "the touch gate, whose concolic maxTouchPoints must fork rather than decide on its example",
             "touch", "mouse");
    const char *layoutfork_why = NULL;
 int layoutfork_tt = 1;
    FORK_ROW(js, &layoutfork_tt, &layoutfork_why, "/api/layout", "v",
             "the viewport gate, whose concolic screen.width must fork rather than decide on its example",
             "mobile", "desktop");
    /* THE BITWISE/SHIFT FAMILY OVER UNKNOWN INPUT. Both arms present is the whole claim: a `&` whose result
       collapsed to a bare number (or to NaN) decides the branch and the sibling is never reached, which is
       precisely the coverage §Re-execution means by "opacity SURVIVES numeric coercion". `bwhash` asserts only
       that the shift/xor chain COMPLETED — before the family had concolic semantics it aborted the document,
       so the endpoint's existence is the measurement. `bwtramp` is the mixed shape: an unknown on the left and
       the page's own suspending valueOf on the right. */
    const char *bwfork_why = NULL;
 int bwfork_tt = 1;
    FORK_ROW(js, &bwfork_tt, &bwfork_why, "/api/bwfork", "v",
             "a `&` over unknown input keeping its opacity — a result that collapsed to a bare number (or to "
             "NaN) decides the branch and the sibling endpoint is never reached",
             "bwwide", "bwnarrow");
    int bwhash_tt  = (strstr(js, "\"/api/bwhash\"") != NULL);
    const char *bwtramp_why = NULL;
 int bwtramp_tt = 1;
    FORK_ROW(js, &bwtramp_tt, &bwtramp_why, "/api/bwtramp", "v",
             "the MIXED shape — an unknown on the left of the `&` and the page's own suspending valueOf on "
             "the right, so the operand is resolved through the tramp and the result is still opaque",
             "bwand", "bwzero");
    const Probe rows[] = {
        { "uid-param", has_uid_param, "/api/u?uid=", SESS_EXPLORE, uid_why },
        { "path-run", path_run, "/api/ua/", SESS_EXPLORE, path_run_why },
        { "path-slash", path_slash, "/api/pdiv/", SESS_EXPLORE, path_slash_why },
        { "path-query", path_query, "/api/pend/", SESS_EXPLORE, path_query_why },
        /* KEYED ON THE STATEMENT'S OWN SPELLING, for the reason `lazy` states: `/api/qrun` is composed by
           a `+` over a data block's text and the record's address is the PATH half alone, so the key is the
           `fetch` this document writes and not the answer it produces. */
        { "query-run", query_run, "/api/qrun?f=", SESS_EXPLORE, query_run_why },
        { "ua", uafork_tt, "/api/uafork", SESS_EXPLORE, uafork_why },
        { "touch", touchfork_tt, "/api/touch", SESS_EXPLORE, touchfork_why },
        { "layout", layoutfork_tt, "/api/layout", SESS_EXPLORE, layoutfork_why },
        { "bitwise", bwfork_tt, "/api/bwfork", SESS_EXPLORE, bwfork_why },
        { "bitwise-chain", bwhash_tt, "/api/bwhash", SESS_EXPLORE },
        { "bitwise-tramp", bwtramp_tt, "/api/bwtramp", SESS_EXPLORE, bwtramp_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_navigator);
