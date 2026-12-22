#include "test_forced_rows.h"

/* The rows of the `paattach` document (fixture/paattach.h): each arm of the branch inside the middle element's
   `then` call, and of the branch inside its `then` getter, settles its own aggregate with all three elements, and
   no arm settles one without the middle element; the arm whose getter throws rejects its aggregate with that
   throw, and the other arm settles it. */
static void probes_paattach(const char *js, Probe *tab, int *n) {
    const char *pa_why = NULL, *pp_why = NULL, *pw_why = NULL;
    int pa_tt = 1, pp_tt = 1, pw_tt = 1;
    fold_row(&pa_tt, &pa_why, param_value_is(js, "/api/pat", "v", "q0-q1A-q2"),
             "NOT REACHED: no /api/pat record carries v=q0-q1A-q2, so the arm of patThen where the fragment is "
             "'#pat' never settled its Promise.all with all three elements");
    fold_row(&pp_tt, &pp_why, param_value_is(js, "/api/pat", "v", "q0-q1P-q2"),
             "NOT REACHED: no /api/pat record carries v=q0-q1P-q2, so the arm of patThen where the fragment is not "
             "'#pat' never settled its Promise.all with all three elements");
    fold_row(&pw_tt, &pw_why,
             param_value_count(js, "/api/pat", "v") > 0 &&
             param_value_count_of(js, "/api/pat", "v", "q0-q1A-q2") +
             param_value_count_of(js, "/api/pat", "v", "q0-q1P-q2") == param_value_count(js, "/api/pat", "v"),
             "a /api/pat value is neither q0-q1A-q2 nor q0-q1P-q2 (or there is none): an arm's Promise.all settled "
             "without the element whose `then` call was out when it forked");
    const char *ga_why = NULL, *gp_why = NULL, *gw_why = NULL, *ea_why = NULL, *ep_why = NULL, *ew_why = NULL;
    int ga_tt = 1, gp_tt = 1, gw_tt = 1, ea_tt = 1, ep_tt = 1, ew_tt = 1;
    fold_row(&ga_tt, &ga_why, param_value_is(js, "/api/pag", "v", "g0-g1A-g2"),
             "NOT REACHED: no /api/pag record carries v=g0-g1A-g2, so the arm of pagThenGet where the fragment is "
             "'#pag' never settled its Promise.all with all three elements");
    fold_row(&gp_tt, &gp_why, param_value_is(js, "/api/pag", "v", "g0-g1P-g2"),
             "NOT REACHED: no /api/pag record carries v=g0-g1P-g2, so the arm of pagThenGet where the fragment is "
             "not '#pag' never settled its Promise.all with all three elements");
    fold_row(&gw_tt, &gw_why,
             param_value_count(js, "/api/pag", "v") > 0 &&
             param_value_count_of(js, "/api/pag", "v", "g0-g1A-g2") +
             param_value_count_of(js, "/api/pag", "v", "g0-g1P-g2") == param_value_count(js, "/api/pag", "v"),
             "a /api/pag value is neither g0-g1A-g2 nor g0-g1P-g2 (or there is none): an arm's Promise.all settled "
             "without the element whose `then` read was out when it forked");
    fold_row(&ea_tt, &ea_why, param_value_is(js, "/api/pae", "v", "pae"),
             "NOT REACHED: no /api/pae record carries v=pae, so the arm of pagThenGet that throws where the "
             "fragment is '#pae' never rejected its Promise.all with that throw");
    fold_row(&ep_tt, &ep_why, param_value_is(js, "/api/pae", "v", "e0-e1P-e2"),
             "NOT REACHED: no /api/pae record carries v=e0-e1P-e2, so the arm of pagThenGet where the fragment is "
             "not '#pae' never settled its Promise.all with all three elements");
    fold_row(&ew_tt, &ew_why,
             param_undriven_count(js, "/api/pae", "v", NULL) > 0 &&
             param_undriven_count(js, "/api/pae", "v", "pae") +
             param_undriven_count(js, "/api/pae", "v", "e0-e1P-e2") == param_undriven_count(js, "/api/pae", "v", NULL),
             "a /api/pae value is neither pae nor e0-e1P-e2 (or there is none): an arm's Promise.all settled "
             "without the element whose `then` read was out when it forked, or with another arm's outcome");
    const Probe rows[] = {
        { "pat-arm-hash", pa_tt, "patThen", SESS_EXPLORE, pa_why },
        { "pat-arm-plain", pp_tt, "patThen", SESS_EXPLORE, pp_why },
        { "pat-whole", pw_tt, "/api/pat", SESS_EXPLORE, pw_why },
        { "pag-arm-hash", ga_tt, "pagThenGet", SESS_EXPLORE, ga_why },
        { "pag-arm-plain", gp_tt, "pagThenGet", SESS_EXPLORE, gp_why },
        { "pag-whole", gw_tt, "/api/pag", SESS_EXPLORE, gw_why },
        { "pae-arm-throw", ea_tt, "pagThenGet", SESS_EXPLORE, ea_why },
        { "pae-arm-plain", ep_tt, "pagThenGet", SESS_EXPLORE, ep_why },
        { "pae-whole", ew_tt, "/api/pae", SESS_EXPLORE, ew_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_paattach);
