#include "test_forced_rows.h"
#include "solver/engine.h"
#include "solver/delivery_compose.h"
#include "fixture/strdomrest.h"
#include "test_forced_host.h"

/* `strdomrest`'s act (fixture/strdomrest.h): at every host turn where the verification of /api/sdr-gate composes
   its delivery and another member holds the thread, sells members through the allocator's refusal edge until the
   composing one is sold. `turns` such turns, `sold` the members given back. */
typedef struct { long turns, sold; } TfCpsState;
static TfCpsState g_tf_cps;
static void tf_compose_sale_act(void) {
    const Flow *f = NULL;

    if (g_tf_pressure_none) return;
    for (int i = 0; flow_at(i) && !f; i++)
        if (flow_at(i)->compose && flow_at(i)->fire.kind == FIRE_REQUEST && !flow_cold(flow_at(i)) &&
            flow_at(i) != flow_running() && strstr(fire_target_key(&flow_at(i)->fire), "/api/sdr-gate"))
            f = flow_at(i);
    if (!f) return;
    g_tf_cps.turns++;
    while (!flow_cold(f) && tf_sellable() > (flow_running() != NULL) && engine_reclaim_at_rest() > 0) g_tf_cps.sold++;
}

static void strdomrest_act(JSContext *ctx) {
    (void)ctx;
    tf_compose_sale_act();
}

/* The rows of the `strdomrest` document (fixture/strdomrest.h). sdr-verified: the gate's request is reached and a
   witness of it verified by the delivery the string domain proposes. sdr-compose-rested: that composition rested
   between its units more than once, so its search was the verification flow's own work over several quanta, and
   no turn held the thread for a quantum between two offers. sdr-compose-sold: the composing member was sold while
   it rested and its composition resumed, from the bytes it was parked as (a dev build asserts they read back to
   the same bytes) or from its recipe, and the verified delivery is the one an unsold run composes. */
static void probes_strdomrest(const char *js, Probe *tab, int *n) {
    static const char verified[] = "{\"verification\":\"verified\"";
    static const char pre[] = "\"address\":\"https://x.test/p#";
    static char addr[sizeof pre + TF_STRDOMREST_UNITS + 1];
    const char *vwhy = NULL, *rwhy = NULL, *swhy = NULL, *at = strstr(js, "\"sliceOverrunGapWork\":");
    long rested = tf_step_unit_runs(js, "compose-a-delivery-rested");
    long composed = tf_step_unit_runs(js, "compose-a-delivery");
    long gap = at ? strtol(at + strlen("\"sliceOverrunGapWork\":"), NULL, 10) : -1, parks, unparks, restarts;
    int vtt = 1, rtt = 1, stt = 1;
    EmittedRec r[EMITTED_REC_MAX];

    memcpy(addr, pre, sizeof pre - 1);
    memset(addr + sizeof pre - 1, 'a', TF_STRDOMREST_UNITS);
    memcpy(addr + sizeof pre - 1 + TF_STRDOMREST_UNITS, "\"", 2);
    delivery_compose_census(&parks, &unparks, &restarts);
    fold_row(&vtt, &vwhy, emitted_records_prefixed(js, "/api/sdr-gate", r, EMITTED_REC_MAX) > 0,
             "NOT REACHED: there is no record of the request the gate's true arm sends");
    fold_row(&vtt, &vwhy, sq_witness_has(js, "/api/sdr-gate", verified, addr),
             "no witness of the gate's request is verified by opening the address with the delivery the string "
             "domain's shortest witness spells");
    fold_row(&rtt, &rwhy, composed >= 1 && rested >= 2,
             "the verification's composition did not rest at least twice before it composed: its search ran as "
             "one unit, or no verification composed a delivery at all");
    fold_row(&rtt, &rwhy, gap >= 0 && gap < ENGINE_QUANTUM_WORK,
             "a turn held the thread for a quantum or more between two offers");
    fold_row(&stt, &swhy, g_tf_pressure_none || (g_tf_cps.turns > 0 && g_tf_cps.sold > 0),
             "NOT REACHED: no host turn found the composing member resting while another held the thread, or no "
             "sale gave a member back there");
    fold_row(&stt, &swhy, g_tf_pressure_none || (parks > 0 && unparks + restarts > 0),
             "the composing member was sold and its composition was neither parked and read back nor restarted "
             "from its recipe");
    fold_row(&stt, &swhy, vtt, "the delivery composed across the sale is not the one the string domain proposes");
    const Probe rows[] = {
        { "sdr-verified", vtt, "/api/sdr-gate", SESS_EXPLORE, vwhy },
        { "sdr-compose-rested", rtt, "/api/sdr-gate", SESS_EXPLORE, rwhy },
        { "sdr-compose-sold", stt, "/api/sdr-gate", SESS_EXPLORE, swhy },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_strdomrest);
TF_HOST(strdomrest, .docs = TF_HOST_DOCS("strdomrest"), .act = strdomrest_act);
