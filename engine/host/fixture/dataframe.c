#include <string.h>

#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "fixture/dataframe.h"

/* Whether a `navigable.navigate` record stated the response `data:text/html,<p>hi` holds, its type and its body in
   base64 (core/frame/navigable_notice.h), and how many document loads named a `data:` address. */
static bool g_df_stated;
static int g_df_loads;

static void dataframe_host_request(const char *op, size_t len) {
    static const char NAVIGATE[] = "navigable.navigate\t", STATED[] = "\tdGV4dC9odG1s\tPHA+aGk=";

    if (len > sizeof NAVIGATE && !memcmp(op, NAVIGATE, sizeof NAVIGATE - 1))
        g_df_stated |= memmem(op, len, STATED, sizeof STATED - 1) != NULL;
    else if (memmem(op, len, "\tdata:", 6) != NULL)
        g_df_loads++;
}

/* The rows of the `dataframe` document (fixture/dataframe.h). */
static void probes_dataframe(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, g_df_stated, "no provision record states the type and the body the data: URL holds");
    fold_row(&tt, &why, g_df_loads == 0, "the zone was asked to load a data: URL");
    fold_row(&tt, &why, !strstr(js, "\"url\":\"data:"), "a data: URL was recorded as an endpoint");
    fold_value_only(&tt, &why, js, "/api/df-remote", "at", "https:",
                    "the frame still had a content document, or the page left its address for a data: URL");
    const Probe rows[] = { { "dataframe", tt, "/api/df-remote", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_dataframe);
TF_HOST(dataframe, .docs = TF_HOST_DOCS("dataframe"), .host_request = dataframe_host_request);
