#include "test_forced_rows.h"

/* The rows of the `fitcontrol` document (fixture/fitcontrol.h): each group's boxes, as Chrome for Testing
   159.0.8154.112 answers them. */
static void probes_fitcontrol(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *want, *why; } R[] = {
        { "fitcontrol-controls", "/api/fitc/controls",
          "0_0_55.140625_26|0_0_55.140625_26|0_0_55.140625_26|0_0_55.140625_24|0_0_55.140625_24|0_0_215_26|4_3_"
          "13_13|0_0_207_46|0_0_62_21",
          "a block-level control's `auto` width is not its fit-content width" },
        { "fitcontrol-inner", "/api/fitc/inner",
          "0_0_215_26|0_0_308_46|0_0_62_21|0_0_207_46|0_0_303_24|0_0_215_26|0_0_120_24",
          "an input, a select or a textarea with a flex or grid display is not laid out as the control it is" },
        { "fitcontrol-margins", "/api/fitc/margins",
          "122.421875_0_55.140625_26|244.859375_0_55.140625_26|0_0_150_26|0_0_30_46|0_0_33.796875_46|0_0_63.140"
          "625_24",
          "a control's margins, limits or box sizing were not solved from its fit-content width" },
        { "fitcontrol-content", "/api/fitc/content",
          "0_0_43.140625_29|0_0_180_60|0_0_300_20",
          "a percentage or ratio in a control, or a block that fills its container, is not sized as Chrome sizes it" },
        { "fitcontrol-fine", "/api/fitc/fine", "0_0_45.140625_82.75|0_0_300_39.59375",
          "a list box's rows are not whole 1/64 px high (82.8), or a fieldset has no 2px border and padding of whole 1/64 "
          "px (35.6)" },
        { "fitcontrol-floats", "/api/fitc/floats",
          "200_0_55.140625_26|255_0_45_46|0_62_55.140625_26",
          "a control beside a float did not shrink to the band, or did not go below it" },
        { "fitcontrol-items", "/api/fitc/items",
          "0_0_300_26|0_0_55.140625_26|0_0_300_26|0_0_300_21|0_0_300_26|0_0_300_80",
          "a control that is a flex or grid item was not stretched or aligned as its container has it" },
    };
    Probe rows[COUNTOF(R)];
    char quoted[64];
    unsigned i;

    for (i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(quoted, sizeof quoted, "\"%s\"", R[i].addr);
        fold_row(&t, &w, !!strstr(js, quoted), "NOT REACHED: there is no record of the row's address");
        fold_row(&t, &w, param_unforced_is(js, R[i].addr, "v", R[i].want), R[i].why);
        rows[i] = (Probe){ R[i].row, t, "/api/fitc/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fitcontrol);
