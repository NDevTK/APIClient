#include "test_forced_rows.h"
#include "core/frame/location_source.h"

static int fcs_has(const char *js, const char *needle);

/* Whether every witness of every record of the address beginning `prefix` names `needle`: 1 for no record. */
static int rq_every_witness_has(const char *js, const char *prefix, const char *needle) {
    static const char W[] = "{\"verification\":";
    EmittedRec r[EMITTED_REC_MAX];
    int n = emitted_records_prefixed(js, prefix, r, EMITTED_REC_MAX), i;

    for (i = 0; i < n; i++) {
        const char *end = r[i].b + r[i].n, *w = memmem(r[i].b, r[i].n, W, sizeof W - 1);
        while (w) {
            const char *next = memmem(w + 1, (size_t)(end - w - 1), W, sizeof W - 1), *stop = next ? next : end;
            if (!memmem(w, (size_t)(stop - w), needle, strlen(needle))) return 0;
            w = next;
        }
    }
    return 1;
}

/* Whether `needle` occurs inside the result document's endpoint array, the span between its key and the @S
   array's key that result_json writes after it. */
static int fcs_has(const char *js, const char *needle) {
    const char *b = strstr(js, "\"fetchCallSites\":["), *e = b ? strstr(b, "],\"securitySinks\":[") : NULL;

    return b && e && memmem(b, (size_t)(e - b), needle, strlen(needle)) != NULL;
}

/* The rows of the `requestsink` document (fixture/requestsink.h). A request whose host the fragment decides is a
   request-class record and no API record. The rest carry the engine's security-relevant mark where an attacker
   source roots the address on a path an attacker reaches, stating whether a victim act stands on it (the click
   listener's DELETE), and are plain where a drive of a never-called function reaches the request or only stored
   state roots it. The zone's can-change-nothing predicate is not the engine's, so the uncredentialed rows carry
   the engine's mark here. */
static void probes_requestsink(const char *js, Probe *tab, int *n) {
    static const char *const marked_at[4] = { "/api/users/", "https://rq-other.test/q", "https://x.test/api/rq-pinned",
                                              "/api/drafts/" };
    static const char *const plain_at[2] = { "/api/rq-orphan/", "/api/rq-store" };
    const char *mk_why[4] = { NULL, NULL, NULL, NULL }, *pr_why[2] = { NULL, NULL }, *pl_why[2] = { NULL, NULL };
    int mk_tt[4] = { 1, 1, 1, 1 }, pr_tt[2] = { 1, 1 }, pl_tt[2] = { 1, 1 }, i, seen, marked, plain;
    const char *to_why = NULL, *tn_why = NULL, *tf_why = NULL, *go_why = NULL, *fg_why = NULL, *gs_why = NULL;
    const char *tl_why = NULL, *gl_why = NULL, *fl_why = NULL, *fa_why = NULL, *ta_why = NULL;
    int to_tt = 1, tn_tt = 1, tf_tt = 1, go_tt = 1, fg_tt = 1, gs_tt = 1, tl_tt = 1, gl_tt = 1;
    int fl_tt = 1, fa_tt = 1, ta_tt = 1;
    char to_src[1024] = "", go_src[1024] = "", fl_src[1024] = "";
    int has_go = s_rooted_source(js, "request", "[go]", go_src, sizeof go_src);
    int has_fl = s_rooted_source(js, "request", "[f]", fl_src, sizeof fl_src);

    fold_row(&to_tt, &to_why, s_rooted_source(js, "request", LOCATION_HASH_SRC, to_src, sizeof to_src),
             "NOT REACHED: no request-class record is rooted in the fragment, so the fetch to an address the "
             "fragment supplies was not read as a request whose host the attacker decides");
    fold_row(&tn_tt, &tn_why, !fcs_has(js, "\"addressRoot\":\"" LOCATION_HASH_SRC "\""),
             "an API record carries the fragment as its address root, so a request whose host the attacker picks "
             "was filed as an endpoint of the app");
    fold_row(&tf_tt, &tf_why, to_src[0] && s_stage(js, "request", to_src) == S_FIRED,
             "the request whose host the fragment decides was not seen leaving the engine for the attacker's host");
    fold_row(&go_tt, &go_why, has_go && s_stage(js, "request", go_src) == S_FIRED,
             "the click-sent request whose host a query value decides did not fire");
    fold_row(&go_tt, &go_why, has_go && s_field(js, "request", go_src, "\"acts\":"),
             "the click-sent request's finding lists no act, so its proof omits the click it needs");
    /* Each request finding states the request its fire saw leave, with the method and credentials mode its own
       fetch() call gave, so a value copied from another request or defaulted fails one of the two. */
    fold_row(&tl_tt, &tl_why,
             to_src[0] && s_field(js, "request", to_src, "\"requestLeft\":{\"method\":\"GET\",\"url\":\"") &&
                 s_field(js, "request", to_src, "\"destination\":\"\",\"credentials\":\"include\"}"),
             "the fragment-addressed request's finding does not state it left as a credentialed GET fetch()");
    fold_row(&gl_tt, &gl_why,
             has_go && s_field(js, "request", go_src, "\"requestLeft\":{\"method\":\"POST\",\"url\":\"") &&
                 s_field(js, "request", go_src, "\"destination\":\"\",\"credentials\":\"omit\"}"),
             "the click-sent request's finding does not state it left as an uncredentialed POST fetch()");
    /* A finding states the state its fired path assumed: the request behind the absent `__rqFlag` the arm that
       took it as present, and the fragment's request, whose path reads nothing absent, none. */
    fold_row(&fl_tt, &fl_why, has_fl && s_stage(js, "request", fl_src) == S_FIRED,
             "NOT REACHED: the request behind the absent global did not fire");
    fold_row(&fa_tt, &fa_why,
             has_fl && s_field(js, "request", fl_src, "\"assumes\":[{\"kind\":\"absent-arm\",\"name\":\"") &&
                 s_field(js, "request", fl_src, "__rqFlag"),
             "the finding behind the absent global does not state the arm that took it as present");
    fold_row(&ta_tt, &ta_why, to_src[0] && s_field(js, "request", to_src, "\"assumes\":[]"),
             "the fragment-addressed request's finding states an assumption its path never made");
    for (i = 0; i < 4; i++) {
        rq_marks(js, marked_at[i], &seen, &marked, &plain);
        fold_row(&mk_tt[i], &mk_why[i], seen > 0, "NOT REACHED: there is no record of this address");
        fold_row(&mk_tt[i], &mk_why[i], marked > 0,
                 "no record of this address carries the mark, though a query value roots it on a path an attacker "
                 "reaches");
        fold_row(&mk_tt[i], &mk_why[i], rq_victim_act(js, marked_at[i], i == 3),
                 i == 3 ? "the click-sent request's mark does not state that a victim act stands on its path"
                        : "the mark of a request the page sends unprompted states that it needs a victim act");
    }
    /* The click-sent fetch of a query-supplied address is an API record only on a path where Fetch's own
       same-origin test over it holds, the world in which the attacker's value names this origin; on every other
       path the attacker picks the host and it is the request class's finding. */
    fold_row(&gs_tt, &gs_why,
             rq_every_witness_has(js, "{location.search[go]}",
                                  ".origin()===\\\"https://x.test\\\"\",\"taken\":true"),
             "an API record of the address a query value supplies whole stands on a path where Fetch's same-origin "
             "test over it does not hold, so a request whose host the attacker picks was filed as an endpoint");
    rq_marks(js, "/api/rq-forge", &seen, &marked, &plain);
    fold_row(&fg_tt, &fg_why, seen > 0, "NOT REACHED: there is no /api/rq-forge record");
    fold_row(&fg_tt, &fg_why,
             rq_mark_has(js, "/api/rq-forge", "\"headers\":{\"x-tenant\":\"{" LOCATION_SEARCH_SRC "}[t]\"}"),
             "the POST's mark does not name the query value its X-Tenant header carries");
    fold_row(&fg_tt, &fg_why, rq_mark_has(js, "/api/rq-forge", "\"body\":[\"{" LOCATION_SEARCH_SRC "}[b]\"]"),
             "the POST's mark does not name the query value its body carries");
    for (i = 0; i < 2; i++) {
        rq_marks(js, plain_at[i], &seen, &marked, &plain);
        fold_row(&pr_tt[i], &pr_why[i], seen > 0, "NOT REACHED: there is no record of this address");
        fold_row(&pl_tt[i], &pl_why[i], marked == 0 && plain == seen,
                 i == 1 ? "a record rooted only in stored state carries the mark, so a precondition was read as an "
                          "attacker source"
                        : "a record only a drive of never-called code reaches carries the mark, so API learning was "
                          "read as an attacker's reach");
    }
    const Probe rows[] = {
        { "rq-to-found", to_tt, "rqTo", SESS_EXPLORE, to_why },
        { "rq-to-no-record", tn_tt, "rqTo", SESS_EXPLORE, tn_why, .reach = "rq-to-found" },
        { "rq-to-fired", tf_tt, "rqTo", SESS_EXPLORE, tf_why },
        { "rq-go-fired-with-act", go_tt, "rqGoBtn", SESS_EXPLORE, go_why },
        { "rq-to-left-stated", tl_tt, "rqTo", SESS_EXPLORE, tl_why, .gate = "rq-to-fired" },
        { "rq-go-left-stated", gl_tt, "rqGoBtn", SESS_EXPLORE, gl_why },
        { "rq-flag-fired", fl_tt, "__rqFlag", SESS_EXPLORE, fl_why },
        { "rq-flag-assumes", fa_tt, "__rqFlag", SESS_EXPLORE, fa_why, .gate = "rq-flag-fired" },
        { "rq-to-assumes-none", ta_tt, "rqTo", SESS_EXPLORE, ta_why, .gate = "rq-to-fired" },
        { "rq-go-record-same-origin", gs_tt, "rqGoBtn", SESS_EXPLORE, gs_why },
        { "rq-id-marked", mk_tt[0], "rqId", SESS_EXPLORE, mk_why[0] },
        { "rq-other-marked", mk_tt[1], "rqH", SESS_EXPLORE, mk_why[1] },
        { "rq-pinned-marked", mk_tt[2], "rqP", SESS_EXPLORE, mk_why[2] },
        { "rq-click-marked", mk_tt[3], "rqDel", SESS_EXPLORE, mk_why[3] },
        { "rq-forge-marked", fg_tt, "rq-forge", SESS_EXPLORE, fg_why },
        { "rq-orphan-reached", pr_tt[0], "rqNeverCalled", SESS_EXPLORE, pr_why[0] },
        { "rq-orphan-plain", pl_tt[0], "rqNeverCalled", SESS_EXPLORE, pl_why[0], .reach = "rq-orphan-reached" },
        { "rq-storage-reached", pr_tt[1], "rqStored", SESS_EXPLORE, pr_why[1] },
        { "rq-storage-plain", pl_tt[1], "rqStored", SESS_EXPLORE, pl_why[1], .reach = "rq-storage-reached" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_requestsink);
