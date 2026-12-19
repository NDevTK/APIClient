#include "test_forced_rows.h"

/* The rows of the `flexwrap` document (fixture/flexwrap.h). */
static void probes_flexwrap(const char *js, Probe *tab, int *n) {
    const char *fw_why = NULL; int fw_tt = !!strstr(js, "\"/api/flexwrap\"");

    fold_row(&fw_tt, &fw_why, fw_tt,
             "NOT REACHED: there is no /api/flexwrap record at all, so the document aborted before its fetch");
    fold_row(&fw_tt, &fw_why, param_value_is(js, "/api/flexwrap", "a1", "0"),
             "css-flexbox-1 §9.6: the first line's item under `align-content: normal` is not at the top");
    fold_row(&fw_tt, &fw_why, param_value_is(js, "/api/flexwrap", "b1", "25"),
             "css-flexbox-1 §9.6: the second line under `align-content: normal` does not start at 25px (§9.4 step 9 stretches the 10px line to 25px)");
    fold_row(&fw_tt, &fw_why, param_value_is(js, "/api/flexwrap", "a2", "15"),
             "css-flexbox-1 §9.6: the lines under `align-content: center` do not start 15px down");
    fold_row(&fw_tt, &fw_why, param_value_is(js, "/api/flexwrap", "b2", "25"),
             "css-flexbox-1 §9.6: the second line under `align-content: center` does not start at 25px");
    fold_row(&fw_tt, &fw_why, param_value_is(js, "/api/flexwrap", "a3", "0"),
             "css-flexbox-1 §9.6: the first line under `align-content: space-between` is not at the top");
    fold_row(&fw_tt, &fw_why, param_value_is(js, "/api/flexwrap", "b3", "40"),
             "css-flexbox-1 §9.6: the second line under `align-content: space-between` is not flush with the bottom");
    fold_row(&fw_tt, &fw_why, param_value_is(js, "/api/flexwrap", "a4", "7.5"),
             "css-flexbox-1 §9.6: an `align-items: center` item is not centred in its stretched 25px line");
    fold_row(&fw_tt, &fw_why, param_value_is(js, "/api/flexwrap", "b4", "32.5"),
             "css-flexbox-1 §9.6: an `align-items: center` item is not centred in its stretched 35px second line");
    fold_row(&fw_tt, &fw_why, param_value_is(js, "/api/flexwrap", "a5", "0"),
             "css-flexbox-1 §9.6: the first line of an auto-height container is not at the top");
    fold_row(&fw_tt, &fw_why, param_value_is(js, "/api/flexwrap", "b5", "10"),
             "css-flexbox-1 §9.6: the second line of an auto-height container does not start below the 10px first line");
    fold_row(&fw_tt, &fw_why, param_value_is(js, "/api/flexwrap", "c5", "10"),
             "css-flexbox-1 §9.6: the third item does not share the second line");
    fold_row(&fw_tt, &fw_why, param_value_is(js, "/api/flexwrap", "c5l", "60"),
             "css-flexbox-1 §9.6: the third item is not beside the second on its line");
    fold_row(&fw_tt, &fw_why, param_value_is(js, "/api/flexwrap", "f5h", "30"),
             "css-flexbox-1 §9.6: the auto-height container is not its two lines' 30px");
    fold_row(&fw_tt, &fw_why, param_value_is(js, "/api/flexwrap", "h6", "50"),
             "css-flexbox-1 §9.4 step 11: an empty item is not stretched over the 50px line its sibling sizes");
    fold_row(&fw_tt, &fw_why, param_value_is(js, "/api/flexwrap", "h7", "29"),
             "css-flexbox-1 §9.4 step 8.1: an empty item is not stretched over the 29px line its baseline-aligned "
             "sibling sizes");
    const Probe rows[] = {
        { "flex-wrap-placement", fw_tt, "/api/flexwrap", SESS_EXPLORE, fw_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_flexwrap);
