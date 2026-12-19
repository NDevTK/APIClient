#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `flagflow` document (fixture/flagflow.h). */
static void probes_flagflow(const char *js, Probe *tab, int *n) {
    char src[1024] = "";
    int has_src = s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, src, sizeof src);
    int st = has_src ? s_stage(js, "innerHTML", src) : S_UNSEEN;
    const char *fa_why = NULL; int fa_tt = 1;
    fold_row(&fa_tt, &fa_why, !!strstr(js, "\"/api/ffa-armed\""),
             "NOT REACHED: there is no /api/ffa-armed record, so handler A was never driven");
    const char *fb_why = NULL; int fb_tt = 1;
    fold_row(&fb_tt, &fb_why, !!strstr(js, "\"/api/ffb-armed\""),
             "NOT REACHED: there is no /api/ffb-armed record, so handler B was never driven in a world where "
             "handler A had already run");
    const char *fu_why = NULL; int fu_tt = 1;
    fold_row(&fu_tt, &fu_why, !!strstr(js, "\"/api/ffb-unarmed\""),
             "NOT REACHED: there is no /api/ffb-unarmed record, so handler B was never driven in a world without "
             "handler A");
    const char *fs_why = NULL; int fs_tt = 1;
    fold_row(&fs_tt, &fs_why, has_src,
             "NOT REACHED: no innerHTML @S record carries a source rooted in location.hash, so the write in "
             "handler B was never reached tainted");
    const char *fp_why = NULL; int fp_tt = 1;
    fold_row(&fp_tt, &fp_why, st == S_FIRED,
             "the innerHTML <- location.hash search did not fire a PoC");
    fold_row(&fp_tt, &fp_why, has_src && s_field(js, "innerHTML", src, "\"deliveryPrefix\":\"#\""),
             "the PoC does not state its fragment delivery");
    fold_row(&fp_tt, &fp_why, has_src && s_names_in_order(js, "innerHTML", src, "ffArmClick", "ffFireClick"),
             "the PoC does not name the click on handler A followed by the click on handler B, so it cannot be "
             "reproduced by delivering the fragment alone");
    /* The request's reach condition states the clicks: a sighting of /api/ffb-armed is a world where handler A
       was clicked before handler B, so its witness lists both acts. */
    const char *fk_why = NULL; int fk_tt = 1;
    fold_row(&fk_tt, &fk_why, !!strstr(js, "\"/api/ffb-armed\""),
             "NOT REACHED: there is no /api/ffb-armed record to read a witness from");
    fold_row(&fk_tt, &fk_why,
             cl_witness_without(js, "/api/ffb-armed", "\"handler\":\"ffArmClick\"", "\"acts\":[]") &&
             cl_witness_without(js, "/api/ffb-armed", "\"handler\":\"ffFireClick\"", "\"acts\":[]"),
             "no witness of /api/ffb-armed lists the clicks on handlers A and B — the request reads as reached "
             "with no act, though no world reaches it without both");
    const Probe rows[] = {
        { "ff-a-driven", fa_tt, "/api/ffa-armed", SESS_EXPLORE, fa_why },
        { "ff-b-after-a", fb_tt, "/api/ffb-armed", SESS_EXPLORE, fb_why },
        { "ff-b-without-a", fu_tt, "/api/ffb-unarmed", SESS_EXPLORE, fu_why },
        { "ff-sink", fs_tt, "ffOut", SESS_EXPLORE, fs_why },
        { "ff-poc", fp_tt, "ffFireClick", SESS_EXPLORE, fp_why },
        { "ff-armed-acts", fk_tt, "/api/ffb-armed", SESS_EXPLORE, fk_why, .gate = "ff-b-after-a" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flagflow);
