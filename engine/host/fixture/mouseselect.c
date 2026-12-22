#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "fixture/mouseselect.h"

static size_t g_ms_handed;

static void mouseselect_act(JSContext *ctx) {
    person_keys_hand(ctx, "ms", MOUSESELECT_ACTS, COUNTOF(MOUSESELECT_ACTS), &g_ms_handed);
}

/* The rows of the `mouseselect` document (fixture/mouseselect.h), one a case of the page's list: the selection after each act of the case and the selection events it made. */
static void probes_mouseselect(const char *js, Probe *tab, int *n) {
    static const char *const R[] = {
        "4-4f.selectionchange_4-4f",
        "23-23f.selectionchange_23-23f",
        "0-0f_0-0f",
        "2-2f.selectionchange_2-5f.selectionchange_2-8f.selectionchange_2-8f.select",
        "8-8f.selectionchange_5-8b.selectionchange_2-8b.selectionchange_2-8b.select",
        "5-5f.selectionchange_5-8f.selectionchange_0-5b.selectionchange_0-5b.select",
        "5-5f.selectionchange_5-8f.selectionchange_5-23f.selectionchange_5-23f.select",
        "3-12f.selectionchange_3-12f.select_2-3b.selectionchange_2-3b.select",
        "2-2f.selectionchange_2-2f_0-3f.selectionchange_0-3f.select_0-23f.selectionchange_0-23f.select",
        "10-10f.selectionchange_10-10f_9-12f.selectionchange_4-12b.selectionchange_0-12b.selectionchange_"
        "9-18f.selectionchange_9-18f.select",
        "2-2f.selectionchange_2-2f_0-3f.selectionchange_0-3f.select_0-3f_2-2f.selectionchange",
        "23-23f.selectionchange_23-23f_19-23f.selectionchange_19-23f.select",
        "2-2f.selectionchange_2-7f.selectionchange_2-10f.selectionchange_2-10f.select",
        "10-10f.selectionchange_7-10b.selectionchange_4-10b.selectionchange_4-10b.select",
        "10-10f.selectionchange_10-10f_8-13f.selectionchange_8-19f.selectionchange_0-13b.selectionchange_"
        "0-13b.select",
        "10-10f.selectionchange_10-10f_8-13f.selectionchange_8-13f.select_8-21f.selectionchange_"
        "7-21b.selectionchange_0-21b.selectionchange_0-21b.select",
        "6-6f.selectionchange_6-6f_6-7f.selectionchange_6-7f.select_0-7f.selectionchange_0-7f.select",
        "0-0f_0-0f",
        "5-5f.selectionchange_5-5f",
        "0-0f_0-0f_0-0f",
        "2-2f.selectionchange_2-2f_0-8f.selectionchange_0-8f.select",
        "12345.selectionchange_12345_129345.selectionchange",
        "36-36f.selectionchange_14-14f.selectionchange_14-14f",
        "36-36f.selectionchange_31-31f.selectionchange_25-31b.selectionchange_18-31b.selectionchange_"
        "18-31b.select",
        "17-17f.selectionchange_10-10f.selectionchange_10-10f",
        "4-4f.selectionchange_4-4f",
        "3-3f.selectionchange_3-4f.select.selectionchange_23-23f.selectionchange_23-23f",
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "ms-%zu", i);
        snprintf(addr[i], sizeof addr[i], "/api/ms/%zu", i);
        fold_row(&t, &w, g_ms_handed > 0, "NOT REACHED: the document never asked for the person's first act");
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i]), "a case's selections or events are not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/ms/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_mouseselect);
TF_HOST(mouseselect, .docs = TF_HOST_DOCS("mouseselect"), .person_world = true, .act = mouseselect_act);
