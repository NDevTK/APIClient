#include "test_forced_rows.h"
#include "check.h"
#include "solver/engine.h"
#include "fixture/modshare.h"   /* MS_MODULE_OPEN, which compilejoin.h requires */
#include "fixture/compilejoin.h"

/* The source bytes of the first root module body in `html`: what one parse of it consumes. */
int64_t ms_body_bytes(const char *html) {
    const char *open = strstr(html, MS_MODULE_OPEN), *close = open ? strstr(open, "</script>") : NULL;

    DCHECK(open != NULL && close != NULL, "a shared-module document holds no module script");
    return (int64_t)(close - (open + strlen(MS_MODULE_OPEN)));
}

/* The rows of the compile-join documents (fixture/compilejoin.h). In each, worlds reach the long row while another
   world's stints have run part or all of its compile, which the paid work witnesses (`compile_paid_work`: a world
   charged compile work another world ran), and the compile is the body's: the tokenizer consumes the body once
   whichever worlds ran its stints, no world parses bytes another holds the parse of, and every world that reached the row
   starts its program but a verification's run that ended. The requests carry what the regular expression literal, the template object and the
   computed class keys of the shared parse evaluate to. */
static void probes_compilejoin(const char *js, Probe *tab, int *n) {
    const char *h_why = NULL, *p_why = NULL, *s_why = NULL, *v_why = NULL, *ch_why = NULL, *ca_why = NULL,
               *cv_why = NULL;
    int h_tt = 1, p_tt = 1, s_tt = 1, v_tt = 1, ch_tt = 1, ca_tt = 1, cv_tt = 1;
    static char h_buf[256], p_buf[320], s_buf[256], ca_buf[256];
    long reached = engine_module_rows_reached();
    long starts = engine_module_starts(), ended = tf_census_row(js, "_cold", "candsMeasured");
    /* Named residual. Not covered: a verification, which starts the page anew, begun once every world has let the module
       go. It compiles the bytes again, work and no wrong result. The Rust renderer keeps compiled code by its content
       (docs/renderer-design.md section 1). Shows as a second parse of the module in a run with a verification. */
    const long parses = engine_module_compiles();
    int64_t consumed = engine_module_parse_bytes(), one = ms_body_bytes(HTML_COMPILEJOIN);
    EngineStepUnitRuns runs;

    engine_step_unit_runs(&runs);
    const int64_t paid = runs.compile_paid_work;
    snprintf(h_buf, sizeof h_buf, "%lld unit(s) of compile work were paid from a record another world's stints ran: "
             "no second world reached the long row's compile, so the rows behind this one are unarmed",
             (long long)paid);
    fold_row(&h_tt, &h_why, paid > 0, h_buf);
    snprintf(p_buf, sizeof p_buf, "the tokenizer consumed %lld source byte(s) over the module's compile stints and %ld "
             "parse(s) where the one body is %lld and %ld verification(s) ran: a world parsed bytes another world held the "
             "parse of", (long long)consumed, parses, (long long)one, ended);
    fold_row(&p_tt, &p_why, paid > 0, h_buf);
    fold_row(&p_tt, &p_why, consumed == one * parses && parses <= 1 + ended, p_buf);
    /* A verification's run ends once its request is observed (solver/witness_verify.h), inside the compile too. */
    snprintf(s_buf, sizeof s_buf, "%ld world(s) reached the module row, %ld started the module and %ld run(s) of a "
             "verification ended early: a world that stood inside the compile did not complete it, or fewer than two "
             "started it", reached, starts, ended);
    fold_row(&s_tt, &s_why, starts >= 2 && starts <= reached && reached - starts <= ended, s_buf);
    fold_row(&v_tt, &v_why,
             param_value_is(js, "/api/cj-mod", "rx", "bbb") && param_value_is(js, "/api/cj-mod", "t", "x-y-z2") &&
                 param_value_is(js, "/api/cj-mod", "c", "10"),
             "the module's request does not carry what its regular expression literal, template object and "
             "computed class keys evaluate to");
    fold_row(&ch_tt, &ch_why, paid > 0, h_buf);
    snprintf(ca_buf, sizeof ca_buf, "%ld classic parse(s) finished over bytes another flow had already parsed to "
             "completion: a world mid-parse finished its own parse of a body another world had finished",
             runs.classic_compile_again);
    fold_row(&ca_tt, &ca_why, paid > 0, h_buf);
    fold_row(&ca_tt, &ca_why, runs.classic_compile_again == 0, ca_buf);
    fold_row(&cv_tt, &cv_why,
             param_value_is(js, "/api/cjc-cls", "rx", "bbb") && param_value_is(js, "/api/cjc-cls", "t", "x-y-z2") &&
                 param_value_is(js, "/api/cjc-cls", "c", "10"),
             "the classic script's request does not carry what its regular expression literal, template object "
             "and computed class keys evaluate to");
    const Probe rows[] = {
        { "cj-paid", h_tt, "/api/cj-mod", SESS_EXPLORE, h_why },
        { "cj-one-parse", p_tt, "/api/cj-mod", SESS_EXPLORE, p_why, .gate = "cj-paid" },
        { "cj-every-world-starts", s_tt, "/api/cj-mod", SESS_EXPLORE, s_why },
        { "cj-values", v_tt, "/api/cj-mod", SESS_EXPLORE, v_why },
        { "cjc-paid", ch_tt, "/api/cjc-cls", SESS_EXPLORE, ch_why },
        { "cjc-no-second-parse", ca_tt, "/api/cjc-cls", SESS_EXPLORE, ca_why, .gate = "cjc-paid" },
        { "cjc-values", cv_tt, "/api/cjc-cls", SESS_EXPLORE, cv_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_compilejoin);
