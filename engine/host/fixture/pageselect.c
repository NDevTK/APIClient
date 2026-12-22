#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "fixture/pageselect.h"

static size_t g_ps_handed;

static void pageselect_act(JSContext *ctx) {
    person_keys_hand(ctx, "ps", PAGESELECT_ACTS, COUNTOF(PAGESELECT_ACTS), &g_ps_handed);
}

/* The rows of the `pageselect` document (fixture/pageselect.h), one a case of the page's list: the selection and
   the events after each act. */
static void probes_pageselect(const char *js, Probe *tab, int *n) {
    static const char *const R[] = {
        "%230a4-%230a4n.selectionchange%40doc.selectstart%40%23a_%230a4-%230a4n",
        "%230bb1-%230bb1n.selectionchange%40doc.selectstart%40%23bb_%230bb1-%230bb1n",
        "%232a6-%232a6n.selectionchange%40doc.selectstart%40a_%232a6-%232a6n",
        "%230a5-%230a5n.selectionchange%40doc.selectstart%40%23a_%230a5-%230a5n_"
        "%230a4-%230a7f.selectionchange%40doc.selectstart%40%23a_%230a4-%230a7f_"
        "%230a0-c0f.selectionchange%40doc.selectstart%40%23a_%230a0-c0f_%230a0-c0f.copy%40a_"
        "%230a0-c0f.paste%40a%3Done%20two%20bold%20three%0A%0A",
        "%232a6-%232a6n.selectionchange%40doc.selectstart%40a_%232a6-%232a6n_"
        "%232a6-c0f.selectionchange%40doc.selectstart%40a_%232a6-c0f",
        "%230c3-%230c3n.selectionchange%40doc.selectstart%40%23c_%230c3-%230c3n_"
        "%230c0-%230c4f.selectionchange%40doc.selectstart%40%23c_%230c0-%230c4f_"
        "%230c0-c2f.selectionchange%40doc.selectstart%40%23c_%230c0-c2f",
        "%230a4-%230a4n.selectionchange%40doc.selectstart%40%23a_%230a4-%230a8f.selectionchange%40doc_"
        "%230a4-%232c9f.selectionchange%40doc_%230a4-%232c9f_%230a4-%232c9f.copy%40a_"
        "%230a4-%232c9f.paste%40a%3Dtwo%20bold%20three%0A%0Aline%20one%0Aline%20tw",
        "%232c9-%232c9n.selectionchange%40doc.selectstart%40%23c_%232c9-%230bb0b.selectionchange%40doc_"
        "%232c9-%230a4b.selectionchange%40doc_%232c9-%230a4b",
        "%230a4-%230a4n.selectionchange%40doc.selectstart%40%23a_%230a4-%230a8f.selectionchange%40doc_"
        "%230a4-%230d17f.selectionchange%40doc_%230a4-%230d17f_%230a4-%230d17f.copy%40a_"
        "%230a4-%230d17f.paste%40a%3Dtwo%20bold%20three%0A%0Aline%20one%0Aline%20two%20is%20long%20%26%20x%0A%0Aa"
        "aa%20bbb%20ccc%20ddd%20e",
        "%230a4-%230a4n.selectionchange%40doc.selectstart%40%23a_%230a4-%230a8f.selectionchange%40doc_"
        "%230a4-%230z4f.selectionchange%40doc_%230a4-%230z4f_%230a4-%230z4f.copy%40a_"
        "%230a4-%230z4f.paste%40a%3Dtwo%20bold%20three%0A%0Aline%20one%0Aline%20two%20is%20long%20%26%20x%0A%0Aaa"
        "a%20bbb%20ccc%20ddd%20eee%20fff%0Ait1%0Ait2%0Alink%20text%20Btn%0A%0Apre%20%201%0A%20pre2%0Alast",
        "%230a5-%230a5n.selectionchange%40doc.selectstart%40%23a_%230a5-%230a5n_"
        "%230a4-%230a7f.selectionchange%40doc.selectstart%40%23a_%230a4-%230bb4f.selectionchange%40doc_"
        "%230a4-%232a6f.selectionchange%40doc_%230a4-%232a6f",
        "%230a5-%230a5n.selectionchange%40doc.selectstart%40%23a_%230a5-%230a5n_"
        "%230a4-%230a7f.selectionchange%40doc.selectstart%40%23a_%230a4-%230a7f_"
        "%230a0-c0f.selectionchange%40doc.selectstart%40%23a_%230a0-d0f.selectionchange%40doc_%230a0-d0f_"
        "%230a0-d0f.copy%40a_"
        "%230a0-d0f.paste%40a%3Done%20two%20bold%20three%0A%0Aline%20one%0Aline%20two%20is%20long%20%26%20x%0A%0A",
        "%230a0-%230z4f.selectionchange%40doc.selectstart%40BODY_%230a0-%230z4f.copy%40a_"
        "%230a0-%230z4f.paste%40a%3Done%20two%20bold%20three%0A%0Aline%20one%0Aline%20two%20is%20long%20%26%20x%0"
        "A%0Aaaa%20bbb%20ccc%20ddd%20eee%20fff%0Ait1%0Ait2%0Alink%20text%20Btn%0A%0Apre%20%201%0A%20pre2%0Alast",
        "%230a4-%230a4n.selectionchange%40doc.selectstart%40%23a_%230a4-%230a4n_"
        "%230a4-%232a1f.selectionchange%40doc.selectstart%40%23a_%230a4-%232a1f_"
        "%230a4-%232a2f.selectionchange%40doc_%230a4-%232a6f.selectionchange%40doc_"
        "%230a4-%232a5f.selectionchange%40doc_%230a4-%232a1f.selectionchange%40doc",
        "%230a4-%230a4n.selectionchange%40doc.selectstart%40%23a_%230a4-%230a8f.selectionchange%40doc_"
        "%230a4-%232a1f.selectionchange%40doc_%230a4-%232a1f_%230a4-%232a1f_none.selectionchange%40doc",
        "%230l10-%230l10n.selectionchange%40doc.selectstart%40l_%230l10-%230l10n",
        "none_none",
        "none_none",
        "%230z3-%230z3n.selectionchange%40doc.selectstart%40%23z_%230z3-%230z3n_"
        "%230z0-%230z4f.selectionchange%40doc.selectstart%40%23z_%230z0-%230z4f_"
        "%230z0-%230z4f.selectstart%40%23z_%230z0-%230z4f",
        "%230c8-%230c8n.selectionchange%40doc.selectstart%40c_%230c8-%230c8n_c1-%232c11f.selectionchange%40doc_"
        "c1-%232c11f_c1-%232c10f.selectionchange%40doc_c1-%232c9f.selectionchange%40doc",
        "%230a8-%230a8n.selectionchange%40doc.selectstart%40%23a_%230bb0-%230bb4f.selectionchange%40doc_"
        "%230bb0-%230bb4f",
        "%230bb4-%230bb4n.selectionchange%40doc.selectstart%40%23bb_%230bb4-%230bb0b.selectionchange%40doc_"
        "%230bb4-%230bb0b",
        "%230q1-%230q1n.selectionchange%40doc.selectstart%40%23q_%230q1-%230q12f.selectionchange%40doc_"
        "%230q1-%230q12f_%230q1-%230q12f.copy%40q_%230q1-%230q12f.paste%40q%3Dre%20%201%0A%20pre2",
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "ps-%zu", i);
        snprintf(addr[i], sizeof addr[i], "/api/ps/%zu", i);
        fold_row(&t, &w, g_ps_handed > 0, "NOT REACHED: the document never asked for the person's first act");
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i]), "a case's selections or events are not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/ps/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_pageselect);
TF_HOST(pageselect, .docs = TF_HOST_DOCS("pageselect"), .person_world = true, .act = pageselect_act);
