#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/engine.h"
#include "solver/pending.h"
#include "fixture/buvictim.h"

/* Whether the person's quit and close were relayed to the exploring session of the `buvictim` document. */
static int g_buv_relayed;

/* Its exploring session re-executes a person's presented world. */
static void buvictim_begin(void) {
    if (tf_exploring()) engine_replays_person();
}

/* The person's quit and close, relayed once, and the person's world's end. */
static void buvictim_consult(JSContext *ctx) {
    (void)ctx;
    if (!tf_exploring() || g_buv_relayed) return;
    {
        const char *why = engine_person_act_relayed(TF_BUVICTIM_QUIT);

        DCHECKF(why == NULL, "the fixture's relayed quit was refused: %s", why ? why : "");
        why = engine_person_act_relayed(TF_BUVICTIM_ACT);
        DCHECKF(why == NULL, "the fixture's relayed close was refused: %s", why ? why : "");
    }
    engine_person_world_ended();
    g_buv_relayed = 1;
}

/* The rows of the `buvictim` document (fixture/buvictim.h). Where the victim never interacted, no prompt shows and the
   close unloads the document as the person's act: an undriven `pagehide` beacon. Where the victim did, the tool
   answers the prompt for the victim: on the Leave arm the document unloads on a driven path, so its `pagehide` beacon
   is the tool's (Chrome 155: Leave commits the close with pagehide). The beacon names the event it was sent from, so
   a drive of the uncalled listener, whose argument is no pagehide event, is told apart, and the world's sticky
   activation, so the Leave arm's request is not one the no-activation world already answered. */
static void probes_buvictim(const char *js, Probe *tab, int *n) {
    const char *why = NULL;
    int tt = 1;

    fold_row(&tt, &why, g_buv_relayed, "the person's close was never relayed to the exploring session");
    fold_row(&tt, &why, strstr(js, "/api/buv-before") != NULL,
             "NOT REACHED: the beforeunload listener never ran, so the close's check never began");
    fold_row(&tt, &why, tf_seen_driven("https://x.test/api/buv-hide?t=pagehide&a=false", PENDING_DRIVEN_NO),
             "no undriven pagehide beacon: the world where the victim never interacted did not unload on the "
             "person's close");
    fold_row(&tt, &why, tf_seen_driven("https://x.test/api/buv-hide?t=pagehide&a=true", PENDING_DRIVEN_YES),
             "no driven pagehide beacon: the victim's Leave arm of the unload prompt did not unload the document");
    const Probe rows[] = {
        { "buv-prompt-arms", tt, "buvOnBefore", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_buvictim);
TF_HOST(buvictim, .docs = TF_HOST_DOCS("buvictim"), .begin = buvictim_begin, .consult = buvictim_consult);
