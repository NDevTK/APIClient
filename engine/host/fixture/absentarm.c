#include "test_forced_rows.h"

/* The rows of the `absentarm` document. */
static void probes_absentarm(const char *js, Probe *tab, int *n) {
    /* The branch over `window.__tfAbsentGate`: this session reads undefined there, so the falsy arm is the one
       it takes and the truthy arm is the engine's choice. The chosen arm's request is graded forced and its
       throw is this engine's exploration; the observed arm's request is derived and its throw is the page's
       own. The invented message is the control that the explored array is not every message. */
    const TfErrEdges *e_arm = tf_err_edges("absBOOMARM");
    const TfErrEdges *e_obs = tf_err_edges("absBOOMOBS");
    const char *absarm_why = NULL; int absarm_tt = 1;

    fold_row(&absarm_tt, &absarm_why, !!strstr(js, "\"/api/abschosen\"") && !!strstr(js, "\"/api/absobserved\""),
             "NOT REACHED: no /api/abschosen or no /api/absobserved record, so the branch over the absent global "
             "did not run both arms");
    fold_row(&absarm_tt, &absarm_why, e_arm && e_arm->stands > 0 && e_obs && e_obs->stands > 0,
             "the stream did not announce both `absBOOMARM` and `absBOOMOBS`, so an arm's uncaught throw was not "
             "reported");
    fold_row(&absarm_tt, &absarm_why, emitted_record_graded_has(js, "/api/abschosen", "forced", "\"door\":\"fetch\""),
             "the chosen arm's /api/abschosen is not graded forced — the absent mint's observation (undefined) "
             "did not reach decide_real_arm, so the arm the session does not take was left unmarked");
    fold_row(&absarm_tt, &absarm_why,
             emitted_record_graded_has(js, "/api/absobserved", "derived", "\"door\":\"fetch\""),
             "the observed arm's /api/absobserved is not graded derived — the arm this session takes was marked "
             "forced, so the observation picked the wrong arm");
    fold_row(&absarm_tt, &absarm_why, tf_err_listed(js, "pageErrorsExplored", "absBOOMARM"),
             "the chosen arm's throw is not in `pageErrorsExplored` — it is raised only on the arm decide.c marks "
             "forced, so result_page_error did not read that arm's provenance");
    fold_row(&absarm_tt, &absarm_why,
             tf_err_listed(js, "pageErrors", "absBOOMOBS") && !tf_err_listed(js, "pageErrorsExplored", "absBOOMOBS"),
             "the observed arm's throw is not the page's own — it is raised on the arm this session takes, so it "
             "must stand in `pageErrors` and stay out of `pageErrorsExplored`");
    fold_row(&absarm_tt, &absarm_why, !tf_err_listed(js, "pageErrorsExplored", "absINVENTED"),
             "`pageErrorsExplored` names a message no program of this document raises");
    /* One property name bought four times: `k + ""`, `k`, `String(k)` and `${k}` are one key by §7.1.21
       ToPropertyKey, so the write under the first is read under each of the others (`same`, `str`, `tpl`).
       `k + "5"` names no slot this object holds, so its read is an unknown and `other` is never the concrete
       `false` a shared slot would give. */
    const char *abskey_why = NULL; int abskey_tt = 1;

    fold_row(&abskey_tt, &abskey_why, !!strstr(js, "\"/api/abskey\""),
             "NOT REACHED: no /api/abskey record, so the script spending the absent key twice did not finish");
    fold_row(&abskey_tt, &abskey_why, param_value_is(js, "/api/abskey", "same", "true"),
             "a value written under `k + \"\"` was not read back under `k` — the two bought different slots for "
             "one §7.1.21 property key");
    fold_row(&abskey_tt, &abskey_why,
             param_value_is(js, "/api/abskey", "str", "true") && param_value_is(js, "/api/abskey", "tpl", "true"),
             "a value written under `k + \"\"` was not read back under `String(k)` or `${k}`, which convert `k` with "
             "the hint §7.1.21 ToPropertyKey passes, so the string form bought a slot of its own");
    fold_row(&abskey_tt, &abskey_why, param_value_count_of(js, "/api/abskey", "other", "false") == 0,
             "`k + \"5\"` read the slot written under `k + \"\"` — two property names shared one slot");
    /* `0 + s` is §13.15.3's numeric arm and `"0" + s` its string arm. An address carries its example's bytes
       where every hole holds one (`s` holds `undefined`), and otherwise shapes: the expression for the sum, the
       produced string for the concatenation. `"…&t=" + ("0" + s)` joins two Strings, so no `+` appears. */
    const char *abssum_why = NULL; int abssum_tt = 1;

    fold_row(&abssum_tt, &abssum_why, !!strstr(js, "\"/api/abssum\""),
             "NOT REACHED: no /api/abssum record, so the script adding the absent global did not run, or the "
             "address lost its query structure because a concatenation onto it took the numeric arm");
    fold_row(&abssum_tt, &abssum_why,
             param_value_is(js, "/api/abssum", "n", "NaN") && param_value_is(js, "/api/abssum", "t", "0undefined"),
             "`n` is not `NaN` or `t` is not `0undefined` — over the read's `undefined` example §13.15.3 adds "
             "(ToNumeric(undefined) is NaN) and concatenates, so an arm was chosen against the example");
    fold_row(&abssum_tt, &abssum_why, !!strstr(js, "\"/api/abssumx\""),
             "NOT REACHED: no /api/abssumx record, so the second request of that script did not run");
    fold_row(&abssum_tt, &abssum_why,
             param_value_is(js, "/api/abssumx", "n", "0+{__tfAbsSum}") &&
                 param_value_is(js, "/api/abssumx", "t", "0{__tfAbsSum}"),
             "on /api/abssumx `n` is not `0+{__tfAbsSum}` or `t` is not `0{__tfAbsSum}` — beside a hole with no "
             "example the address spells shapes, and a sum and a concatenation of one operand shared one");
    /* `m?.deep` is §13.3.9.1's optional chain: the session's `m` is undefined, so its own arm short-circuits and
       its record is not forced; the arm where `m` is an object reads `deep` and is. */
    const char *absopt_why = NULL; int absopt_tt = 1;

    fold_row(&absopt_tt, &absopt_why, !!strstr(js, "\"/api/absopt\""),
             "NOT REACHED: no /api/absopt record, so the optional-chain statement did not run");
    fold_row(&absopt_tt, &absopt_why, emitted_record_graded_has(js, "/api/absopt", "derived", "aoSHORT"),
             "no derived /api/absopt record carries `aoSHORT` — the optional chain over an unknown whose session "
             "value is undefined did not short-circuit on the session's own arm");
    /* §20.1.3.6 Object.prototype.toString answers "[object Undefined]" for the session's `t` before its tag read,
       so the read leaves the session's arm unforced and the request after it has a derived record. */
    const char *abstag_why = NULL; int abstag_tt = 1;

    fold_row(&abstag_tt, &abstag_why, emitted_record_graded_has(js, "/api/abstag", "derived", "atRAN"),
             "no derived /api/abstag record — Object.prototype.toString's own @@toStringTag read over an unknown "
             "whose session value is undefined forced the session's arm, though that algorithm never throws there");
    /* §27.5.1.3 resolveSteps over an example-free unknown forks three ways; the row reads step 2.g's arm, the
       abrupt `then` read that rejects at once. Its rejection reaction runs before the later microtask turns
       `trNOW` into `trJOB`, which an adoption's rejection (a job later) does not. The ask is counted first. */
    const char *thenrej_why = NULL; int thenrej_tt = 1;

    fold_row(&thenrej_tt, &thenrej_why, !!strstr(js, "27.5.1.3 resolution is a thenable"),
             "NOT ASKED: the fork table names no §27.5.1.3 thenable ask, so the unknown resolution never reached "
             "PRF_THENABLE (an example or member_never_callable settled it at the head)");
    fold_row(&thenrej_tt, &thenrej_why, param_value_is(js, "/api/tnrej", "w", "trNOW"),
             "no /api/tnrej record carries `trNOW` — no arm rejected at resolve time, so §27.5.1.3 step 2.g's "
             "abrupt `then` read is missing from the thenable fork's partition");
    /* Fetch §5.3's text() is UTF-8 decode, a String whatever bytes a body over an unknown holds. */
    const char *abstext_why = NULL; int abstext_tt = 1;

    fold_row(&abstext_tt, &abstext_why, !!strstr(js, "\"/api/abstext\""),
             "NOT REACHED: no /api/abstext record, so text() over a body built from an unknown never settled");
    fold_value_only(&abstext_tt, &abstext_why, js, "/api/abstext", "w", "string",
                    "text() over a body built from an unknown resolved with a value whose type is not String in every "
                    "world, so `typeof` forked arms Fetch §5.3's UTF-8 decode never produces");
    const Probe rows[] = {
        { "absent-arm", absarm_tt, "__tfAbsentGate", SESS_EXPLORE, absarm_why },
        { "absent-body-text", abstext_tt, "/api/abstext", SESS_EXPLORE, abstext_why },
        { "then-throws", thenrej_tt, "/api/tnrej", SESS_EXPLORE, thenrej_why },
        { "absent-optchain", absopt_tt, "__tfMaybe", SESS_EXPLORE, absopt_why },
        { "absent-totag", abstag_tt, "__tfAbsTag", SESS_EXPLORE, abstag_why },
        { "absent-key-slot", abskey_tt, "__tfAbsentKey", SESS_EXPLORE, abskey_why },
        { "absent-sum-shape", abssum_tt, "__tfAbsSum", SESS_EXPLORE, abssum_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_absentarm);
