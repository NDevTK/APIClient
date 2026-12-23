#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "fixture/pagepress.h"

static size_t g_pp_handed;

static void pagepress_act(JSContext *ctx) {
    person_keys_hand(ctx, "pgpress", PAGEPRESS_ACTS, COUNTOF(PAGEPRESS_ACTS), &g_pp_handed);
}

/* The rows of the `pagepress` document (fixture/pagepress.h), one a case of the page's list: the selection and
   the events after each act. */
static void probes_pagepress(const char *js, Probe *tab, int *n) {
    static const char *const R[] = {
        "none_none.click%40k.hashchange%40undefined",
        "%233BODY5-%233BODY5n.selectionchange%40doc.selectstart%40BODY_%233BODY5-%233BODY5n.click%40BODY",
        "%230c0-%230c0n.selectionchange%40doc.selectstart%40BODY_%230c0-%230c0n.click%40BODY",
        "%230e0-%230e0n.selectionchange%40doc.selectstart%40BODY_%230e0-%230e0n.click%40BODY",
        "BODY8-BODY8n.selectionchange%40doc.selectstart%40BODY_BODY8-BODY8n.click%40BODY",
        "%230gi1-%230gi1n.selectionchange%40doc.selectstart%40%23gi_%230gi1-%230gi1n.click%40gi",
        "none_none.click%40m",
        "%230z4-%230z4n.selectionchange%40doc.selectstart%40HTML_%230z4-%230z4n.click%40HTML",
        "none_none.click%40k",
        "%230e1-%230e1n.selectionchange%40doc.selectstart%40%23e_%230e1-%230e1n.click%40e",
        "%230a5-%230a5n.selectionchange%40doc.selectstart%40a_%230a5-%230k4f.selectionchange%40doc_%230a5-e0f"
        ".selectionchange%40doc_%230a5-%230gi2f.selectionchange%40doc_%230a5-%230gi2f.click%40BODY",
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "pgpress-%zu", i);
        snprintf(addr[i], sizeof addr[i], "/api/pgpress/%zu", i);
        fold_row(&t, &w, g_pp_handed > 0, "NOT REACHED: the document never asked for the person's first act");
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i]), "a case's selections or events are not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/pgpress/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_pagepress);
TF_HOST(pagepress, .docs = TF_HOST_DOCS("pagepress"), .person_world = true, .act = pagepress_act);
