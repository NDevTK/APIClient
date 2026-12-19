#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `idb` document. */
static void probes_idb(const char *js, Probe *tab, int *n) {
    /* §5.1's open through to `success`, §2.7 + §2.8's request inside it, and §2.5's LIST key path over the
       store the same upgrade creates — the marker's own sentence-by-sentence account is beside the statement
       that builds it.
       THIS ROW READ AN ENDPOINT NOTHING EMITS. It was written for the `idbTransaction`/`idbGet` host edges the
       fixture used before `indexedDB.open` existed, and the commit that replaced them with the page's own door
       deleted both the edges and the `/api/idbreq` they fetched — and left this line reading it, and reading a
       `readonly:` marker the upgrade transaction never produced. So it has been 0 for every full-document run
       since, which is CLAUDE.md's greppable tell exactly: a name READ in one place and WRITTEN in none. The
       whole marker is named here rather than a fragment of it, because a fragment is what let the first half
       of this string go on looking right after the second half stopped existing. */
    const char *idbopen_why = NULL;
 int idbopen_tt = 1;
    fold_row(&idbopen_tt, &idbopen_why, !!strstr(js, "\"/api/idbopen\""),
             "NOT REACHED: there is no /api/idbopen record at all, so §5.1's open never reached `success`. "
             "That is the SCHEDULE");
    fold_value_only(&idbopen_tt, &idbopen_why,
                    js, "/api/idbopen", "v",
                              "0:1:versionchange:pending:a+b:same:plain:DataError:99:done:7:u-9"
                              ":a+b:perhandle:1:fixture",
                    "the open SUCCEEDED and /api/idbopen's `v` is not exactly the marker the statement composes — "
                    "§5.1's open, §2.7 + §2.8's request inside it, or §2.5's LIST key path over the store the same "
                    "upgrade creates answered differently. The WHOLE marker is asserted rather than a fragment, "
                    "because a fragment is what let the first half of this string go on looking right after the "
                    "second half stopped existing");
    /* §6.1 AND §5.5 STEP 2 OVER RECORDS, from the page's own door — the four claims the in-C round-trip
       fixture used to make before §6.1 became a step machine with no C entry. The taint term is read as the
       CONCOLIC's own rendering in the emitted URL: a store that de-tainted would emit the example instead,
       which is the one difference between a fork the solver keeps and one it silently loses. */
    /* §2.6's INDEX end to end: §4.5's createIndex (both arms of §2.6's multiEntry flag), §4.6's attributes and
       its one-handle-per-index note, §6.1 step 5's two write arms, §6.3's two retrievals and §6.5 over an
       index source. `multi2` is the multiEntry key doing the thing it exists for — one record per subkey, so
       both records answer for tag 'b' — which was dead code until §6.1 step 5 was built.
       `popben` and `back2` are §4.5's NOTE: an index created over a store that ALREADY HOLDS RECORDS, whose
       entries exist only because the population request §4.5 calls "an asynchronous request within the upgrade
       transaction" walked them. Both would read empty if createIndex populated nothing. */
    int idbidx_tt = strstr(js, "by_name:name:nu:me:own:same:refbob:pk2:popben:back2:multi2") != NULL;
    /* THE OTHER HALF OF THAT NOTE — §4.5's worked example, where the population's ConstraintError aborts the
       whole UPGRADE TRANSACTION rather than failing one `put`. Two errors, from two objects, and neither is
       derivable from the other: the transaction's is why it died, the open request's is §5.1 step 10.8's. */
    const char *idbuniq_why = NULL;
 int idbuniq_tt = 1;
    fold_row(&idbuniq_tt, &idbuniq_why, !!strstr(js, "\"/api/idbuniq\""),
             "NOT REACHED: there is no /api/idbuniq record at all, so the open request's `error` handler "
             "never ran. That is the SCHEDULE");
    fold_value_only(&idbuniq_tt, &idbuniq_why,
                    js, "/api/idbuniq", "v", "ConstraintError:AbortError",
                    "the handler RAN and /api/idbuniq's `v` is not exactly `ConstraintError:AbortError` — §4.5's "
                    "population failure did not abort the whole UPGRADE TRANSACTION, or the two errors are not the "
                    "two independent ones (the transaction's says why it died, §5.1 step 10.8's says what the open "
                    "request saw)");
    /* TWO ROWS BECAUSE THESE ARE TWO INDEPENDENT CLAIMS, and one boolean over both is not a measurement of
       either — the same reason `deepest` and `completed` are two numbers a few hundred lines up. This was ONE
       row, it has read 0 for as long as it has existed, and a 0 said only "one of two unrelated things is
       wrong": either §6.1/§5.5's record semantics, or the taint round trip, and no run could tell them apart.
       That is the shape §Offensive-programming calls a plausible datum — it has a value, and the value carries
       no information about what to fix.
       `idb-record` is the SEMANTICS chain, and it is one accumulating string in placement order, so the
       longest prefix that matches localises which stage stopped: §6.1 step 2's ConstraintError on `add`, §2.2's
       key ordering through §6.2, §6.1 step 3's overwrite, the two writes read back, then §5.5 step 2's revert
       of both across a real `abort()`.
       `idb-record-taint` is the half a browser's own suite cannot have: `location.hash` goes into a store and
       has to come back out STILL CONCOLIC, because a page keeps its session in here and reads it into gated
       code. It is a claim about §5.11's clone and §6.1 step 4's serialization, not about transactions at all —
       a store that de-tainted on the way in would emit the EXAMPLE and read as a perfectly healthy endpoint.
       AND IT IS A WHOLE-VALUE CLAIM, WHICH IS THE DIFFERENCE BETWEEN THE TWO WAYS THIS CAN GO WRONG. §5.11's
       clone seeds §2.7.1's `memory` with the concolic itself — core/indexeddb/idb_database.c states it in as
       many words, "the SAME symbol rather than a second one about which the flow's narrowing says nothing" —
       so what comes back out has the source's own shape and `?t=` carries exactly it. A containment test
       cannot tell that from a clone that DERIVED a new unknown from it, because a derived shape is composed
       over its operand's (`"%s.%s()"`, solver/concolic.c) and therefore contains it: the row would read 1 for
       a value carrying a narrowing this flow never made, which is the plausible datum the row exists to
       refuse. Whole-value equality is what "the same symbol" means. */
    int idbrec_tt = strstr(js, "ConstraintError:first1:over21:made77gone:undoneAD") != NULL;
    int idbtaint_tt = param_value_is(js, "/api/idbrec", "t", LOCATION_HASH_SHAPE);
    /* THE CONTROL, read off the same endpoint record: the same source, the same param list, no store in
       between. A 0 on BOTH means the loss is upstream of Indexed Database and a 0 on `t` alone means §5.11's
       clone or §6.1 step 4's serialization is where the triple collapses to its example.
       AND THE SHAPE IS THE COMPONENT'S OWN TOKEN, WHICH IS WHY BOTH ROWS READ 0 FOR EVERY RUN THEY HAVE
       EXISTED FOR. They asked for `{hash}` — a spelling nothing in this tree writes. It was the shape of the
       in-C `concolic_new(ctx, "{hash}", "{hash}", …)` these two rows were first written over, and when the
       fixture became the page's own `location.hash` the source's real shape (`{location.hash}`, and it is
       core/frame/location.h that spells it) was never carried across. So the control's 0 did not localise the
       loss upstream of the store: there was no loss. `location.hash` reached the @H param carrying its domain
       the whole time, and a row asserting a name no producer writes reports a healthy mechanism as broken
       forever — which is exactly the defect `idb-open` above is annotated for, one file away. Bound to the
       macro now: a probe cannot ask about a spelling the component does not have. A CONTROL IS ONLY A CONTROL
       IF IT ASKS THE SAME QUESTION: `?h=` is `location.hash` with nothing concatenated after it, so this is
       the same whole-value equality `t` is, and a containment test here would have gone on passing for a
       derived shape while `t`'s equality failed — the two rows would then disagree for a reason that is about
       the instruments and not about the store. */
    int lochash_tt = param_value_is(js, "/api/idbrec", "h", LOCATION_HASH_SHAPE);
    /* §5.12's `count` OVER A VALUE NOBODY KNOWS, AND THE ORDER ITS TYPE DECIDES — four rows, because these are
       four independent facts and a conjunction over them would name none of them.
       `idb-count-known` is the CONTROL and it is read first for that reason: two records out of three for a
       count of 2 is §6.2 Object store retrieval operations' "first count of store's list of records whose key
       is in range" honouring a count it HAS. Without it `idb-count-unknown` cannot fail, since a `getAll` that
       ignored `count` altogether answers all three for both.
       `idb-count-unknown` is the claim: the unknown crossed `[EnforceRange] unsigned long` as itself, carried
       no example, and §6.2 step 1's "If count is not given or is 0 (zero), let count be infinity" was the arm
       taken — the SUPERSET, which is exploration. Its two other readings are the ones this row exists to
       refuse: an invented number (one record, or two) is §RUN-DON'T-MATCH's fabricated observation, and a
       coercion that decided the completion takes the endpoint away entirely.
       Each is `param_value_only_all` and not `_has`: nothing on this path branches on an unknown, so a second
       value means the walk forked where this statement says it cannot, which is a finding and not a match.
       `idb-range-throw` and `idb-range-order` are the dictionary half, and they are two rows because a
       TypeError raised AFTER the page's `toString` ran is a different defect from no TypeError at all — the
       first is a refusal in the wrong place (the consumer's, not the type's), the second is no refusal. Web
       IDL §3.2.17 Dictionary types reads members "in lexicographical order" and converts each one where it
       reads it, so `count` is refused before `direction` is fetched off the object at all. */
    int idbcount_known_tt = param_value_only_all(js, "/api/idbcount", "k", "g1g2");
    int idbcount_unk_tt   = param_value_only_all(js, "/api/idbcount", "u", "g1g2g3");
    int idbrange_throw_tt = param_value_only_all(js, "/api/idbcount", "e", "TypeError");
    int idbrange_order_tt = param_value_only_all(js, "/api/idbcount", "d", "unread");
    const Probe rows[] = {
        { "idb-open", idbopen_tt, "/api/idbopen", SESS_EXPLORE, idbopen_why },
        { "idb-record", idbrec_tt, "/api/idbrec", SESS_EXPLORE },
        { "idb-record-taint", idbtaint_tt, "/api/idbrec", SESS_EXPLORE },
        { "loc-hash-param", lochash_tt, "/api/idbrec", SESS_EXPLORE },
        { "idb-count-known", idbcount_known_tt, "/api/idbcount", SESS_EXPLORE },
        { "idb-count-unknown", idbcount_unk_tt, "/api/idbcount", SESS_EXPLORE },
        { "idb-range-throw", idbrange_throw_tt, "/api/idbcount", SESS_EXPLORE },
        { "idb-range-order", idbrange_order_tt, "/api/idbcount", SESS_EXPLORE },
        { "idb-index", idbidx_tt, "/api/idbidx", SESS_EXPLORE },
        { "idb-index-uniq", idbuniq_tt, "/api/idbuniq", SESS_EXPLORE, idbuniq_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_idb);
