#include "test_forced_rows.h"

/* The rows of the `inputclass` document (fixture/inputclass.h): each record's minimal input class for the
   fragment, read by the getter the page read. */
static void probes_inputclass(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *url, *cls; } want[] = {
        { "input-class-any", "/api/icany", "{\"source\":\"location.hash\",\"class\":\"any\"}" },
        { "input-class-domain", "/api/icdomain", "{\"source\":\"location.hash\",\"class\":\"domain\"}" },
        { "input-class-exact", "/api/icexact", "{\"source\":\"location.hash\",\"class\":\"exact\"}" },
    };
    Probe rows[3];

    for (int i = 0; i < 3; i++) {
        const char *why = NULL; int tt = 1;
        fold_row(&tt, &why, emitted_record_has(js, want[i].url, "\"inputClass\""),
                 "NOT REACHED: the record is absent or states no input class");
        fold_row(&tt, &why, emitted_record_has(js, want[i].url, want[i].cls),
                 "the record's input class for location.hash is not the class its gate states");
        rows[i] = (Probe){ want[i].row, tt, want[i].url, SESS_EXPLORE, why };
    }
    probes_append(tab, n, rows, 3);
}

TF_ROWS(probes_inputclass);
