#include "test_forced_rows.h"
#include "solver/flow.h"
#include "solver/engine.h"
#include "fixture/modshare.h"

/* The rows of the `modshare` documents (fixture/modshare.h). In each, both worlds run every module. `modshare`:
   every unit charged, the module's compile and the frameless work included, is service at the site its member
   stood at, so a member's rank moves with all it received, its compile at the compile's site and not at the
   program's entry; and the two worlds, reaching the one module one after
   the other, parse its body once. `modshare2`, the control: two bodies of equal length are two parses. `modsharebig`: both worlds
   complete a module whose parse outlasts several quanta. `modworld`: each of two worlds imports one module and
   parks its own fetch for it (HTML §8.1.4.2 fetch a single module script, step 7 over that world's map).
   `modworld2`: both worlds' imports settle when their fetches are in flight together. */
static void probes_modshare(const char *js, Probe *tab, int *n) {
    const char *r_why = NULL, *c_why = NULL, *p_why = NULL, *r2_why = NULL, *p2_why = NULL, *rb_why = NULL;
    const char *rw_why = NULL, *fw_why = NULL, *r2w_why = NULL;
    int r_tt = 1, c_tt = 1, p_tt = 1, r2_tt = 1, p2_tt = 1, rb_tt = 1, rw_tt = 1, fw_tt = 1, r2w_tt = 1;
    static char c_buf[256], p_buf[256], p2_buf[256], fw_buf[256];
    int64_t parsed = engine_module_compile_bytes();
    int64_t one = ms_body_bytes(HTML_MODSHARE), two = 2 * ms_body_bytes(HTML_MODSHARE2);
    int64_t site = flow_site_work_lifetime(), compile = flow_compile_work_lifetime();
    int64_t frameless = flow_frameless_work_lifetime(), charged = flow_charged_work_lifetime();
    int64_t compile_site = flow_compile_site_work_lifetime(), row_compile = engine_row_compile_work();
    const char *cs_why = NULL; int cs_tt = 1;
    static char cs_buf[256];

    fold_row(&r_tt, &r_why,
             param_value_is(js, "/api/ms-mod", "w", "A") && param_value_is(js, "/api/ms-mod", "w", "P"),
             "no /api/ms-mod record for one of the two arms, so a world did not run the module");
    snprintf(c_buf, sizeof c_buf, "the sites were charged %lld of %lld charged in all (compile %lld, frameless "
             "%lld): a share of a member's work reached no site, or no compile was charged", (long long)site,
             (long long)charged, (long long)compile, (long long)frameless);
    fold_row(&c_tt, &c_why, compile > 0 && site == charged, c_buf);
    snprintf(cs_buf, sizeof cs_buf, "the compile sites were charged %lld of the sites' %lld where the row compiles "
             "ran %lld: a compile was debited at the program's entry, whose service is then not the code run there",
             (long long)compile_site, (long long)site, (long long)row_compile);
    fold_row(&cs_tt, &cs_why, row_compile > 0 && compile_site >= row_compile && compile_site < site, cs_buf);
    snprintf(p_buf, sizeof p_buf, "root module parses finished over %lld source byte(s) where the one body is %lld: "
             "the second world parsed the body the first had parsed", (long long)parsed, (long long)one);
    fold_row(&p_tt, &p_why, parsed == one, p_buf);
    fold_row(&r2_tt, &r2_why,
             param_value_is(js, "/api/m2-one", "w", "A") && param_value_is(js, "/api/m2-one", "w", "P") &&
                 param_value_is(js, "/api/m2-two", "w", "A") && param_value_is(js, "/api/m2-two", "w", "P"),
             "a world did not run one of the two modules");
    snprintf(p2_buf, sizeof p2_buf, "root module parses finished over %lld source byte(s) where the two bodies are "
             "%lld: two bodies of equal length were taken for one, or a body was parsed per world",
             (long long)parsed, (long long)two);
    fold_row(&p2_tt, &p2_why, parsed == two, p2_buf);
    fold_row(&rb_tt, &rb_why,
             param_value_is(js, "/api/mb-mod", "w", "A") && param_value_is(js, "/api/mb-mod", "w", "P"),
             "no /api/mb-mod record for one of the two arms, so a world did not complete the long module");
    fold_row(&rw_tt, &rw_why,
             param_value_is(js, "/api/mw-done", "w", "A") && param_value_is(js, "/api/mw-done", "w", "P") &&
                 param_value_is(js, "/api/mw-done", "v", "mwOK"),
             "no /api/mw-done record carrying the module's export for one of the two arms, so a world's import "
             "did not settle with the module");
    snprintf(fw_buf, sizeof fw_buf, "%ld import fetch(es) parked where two worlds imported the module: a world "
             "took a record another world's load had entered in that world's module map",
             engine_module_fetch_parks());
    fold_row(&fw_tt, &fw_why, engine_module_fetch_parks() == 2, fw_buf);
    fold_row(&r2w_tt, &r2w_why,
             param_value_is(js, "/api/mw2-done", "w", "A") && param_value_is(js, "/api/mw2-done", "w", "P") &&
                 param_value_is(js, "/api/mw2-done", "v", "mw2OK"),
             "no /api/mw2-done record carrying the module's export for one of the two arms, so a world whose fetch "
             "was in flight beside the other's did not settle its import");
    const Probe rows[] = {
        { "ms-ran", r_tt, "/api/ms-mod", SESS_EXPLORE, r_why },
        { "ms-site-holds-all-work", c_tt, "/api/ms-mod", SESS_EXPLORE, c_why, .gate = "ms-ran" },
        { "ms-compile-at-its-site", cs_tt, "/api/ms-mod", SESS_EXPLORE, cs_why, .gate = "ms-ran" },
        { "ms-one-parse", p_tt, "/api/ms-mod", SESS_EXPLORE, p_why, .gate = "ms-ran" },
        { "m2-ran", r2_tt, "/api/m2-two", SESS_EXPLORE, r2_why },
        { "m2-two-parses", p2_tt, "/api/m2-two", SESS_EXPLORE, p2_why, .gate = "m2-ran" },
        { "mb-ran", rb_tt, "/api/mb-mod", SESS_EXPLORE, rb_why },
        { "mw-ran", rw_tt, "/api/mw-done", SESS_EXPLORE, rw_why },
        { "mw-own-fetch", fw_tt, "/api/mw-done", SESS_EXPLORE, fw_why, .gate = "mw-ran" },
        { "mw2-ran", r2w_tt, "/api/mw2-done", SESS_EXPLORE, r2w_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_modshare);
