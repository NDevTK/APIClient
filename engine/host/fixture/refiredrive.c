#include "test_forced_rows.h"

/* The rows of the `refiredrive` document (fixture/refiredrive.h): the finding fires under its click listener's
   drive, its recipe holds that drive as an `O` entry, and a re-fire of it under a session marker seats the drive
   and fires on the recipe's path. */
static void probes_refiredrive(const char *js, Probe *tab, int *n) {
    char hs[1024] = "";
    int hh = s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, hs, sizeof hs);
    const char *f_why = NULL, *o_why = NULL, *r_why = NULL, *wa = "postMessage(" TF_REFIRE_A ",";
    int f_tt = 1, o_tt = 1, r_tt = 1;

    fold_row(&f_tt, &f_why, hh && s_stage(js, "innerHTML", hs) == S_FIRED && s_field(js, "innerHTML", hs,
                                                                                      "\"kind\":\"click\""),
             "NOT REACHED: no fired innerHTML PoC rooted in location.hash states the click act its write runs in");
    fold_row(&o_tt, &o_why, g_rd_drives >= 1,
             "the finding's recipe holds no `O` entry, though its fired path called the click listener's drive");
    fold_row(&r_tt, &r_why, g_rd_a == 1, "a re-fire of the finding under a session marker was not queued");
    fold_row(&r_tt, &r_why, rf_record_has(js, TF_REFIRE_A, 0, wa) == 1 && rf_record_has(js, TF_REFIRE_A, 1, wa) == 1,
             "the re-fire of a recipe with an `O` entry states no poc and attack carrying its own marker's witness");
    fold_row(&r_tt, &r_why, !strstr(js, "\"diverged\":"), "the re-fire of a recipe with an `O` entry diverged");
    const Probe rows[] = {
        { "rd-fired", f_tt, "rdOut", SESS_EXPLORE, f_why },
        { "rd-recipe-drive", o_tt, "rdOut", SESS_EXPLORE, o_why, .gate = "rd-fired" },
        { "rd-refired", r_tt, "rdOut", SESS_EXPLORE, r_why, .gate = "rd-recipe-drive" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_refiredrive);
