#include "test_forced_rows.h"
#include "fixture/roundedclip.h"

/* The rows of the `roundedclip` document (fixture/roundedclip.h). */
static void probes_roundedclip(const char *js, Probe *tab, int *n) {
    static const char *const PX[] = {
        "0000ff", "00ff00", "0000ff", "00ff00", "0000ff", "00ff00", "00ff00", "ff0000",
        "000000", "ff0000", "ff0000", "000000", "00ff00", "00ff00", "008000", "00ff00",
        "008000", "00ff00", "ffff00", "00ff00", "ff8000", "00ff00", "ff00ff", "00ffff",
        "00ff00", "800080", "00ff00", "800080", "ff00ff",
    };
    static char why[160];
    int wrong = -1;
    char key[4];

    for (int i = 0; i < (int)COUNTOF(PX) && wrong < 0; i++) {
        snprintf(key, sizeof key, "p%d", i);
        if (param_value_count_of(js, "/api/rclippaint", key, PX[i]) == 0) wrong = i;
        /* A point of the canvas shows no box's ink in any world. */
        for (int k = 0; k < (int)COUNTOF(PX) && !strcmp(PX[i], "00ff00"); k++)
            if (strcmp(PX[k], "00ff00") && param_value_is(js, "/api/rclippaint", key, PX[k])) wrong = i;
    }
    snprintf(why, sizeof why, "sampled pixel p%d is not Chrome's %s", wrong, wrong < 0 ? "" : PX[wrong]);
    const Probe rows[] = {
        { "rounded-clip-hit", param_value_is(js, "/api/rcliphit", "h", "OK"), "/api/rcliphit", SESS_EXPLORE },
        { "rounded-clip-paint", wrong < 0, "/api/rclippaint", SESS_EXPLORE, wrong < 0 ? NULL : why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_roundedclip);
