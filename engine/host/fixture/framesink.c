#include "test_forced_rows.h"

/* The rows of the `framesink` document (fixture/framesink.h). */
static void probes_framesink(const char *js, Probe *tab, int *n) {
    static const struct { const char *sink, *src, *want, *row, *why; } ROW[] = {
        { "location", "location.hash", "\"step\":\"open\",\"address\":\"https://x.test/p#javascript:", "fs-frame-address",
          "the attack on a frame's address does not open the page that frames it" },
        { "eval", ".run", "\"step\":\"post\",\"frames\":[\"#fsIn\"],\"windows\":[0]", "fs-frame-post",
          "the message a frame's listener evaluates does not name the frame" },
        { "eval", "[c]", "\"target\":\"#fsGo\",\"type\":\"click\",\"frames\":[\"#fsIn\"]", "fs-frame-click",
          "the click on a frame's button does not name the frame" },
    };
    char src[256];
    Probe rows[COUNTOF(ROW)];

    for (size_t i = 0; i < COUNTOF(ROW); i++) {
        const char *why = NULL;
        int ok = 1;

        fold_row(&ok, &why, s_rooted_source(js, ROW[i].sink, ROW[i].src, src, sizeof src),
                 "NOT REACHED: no search is rooted in the value the frame's sink takes");
        fold_row(&ok, &why, src[0] && s_stage(js, ROW[i].sink, src) == S_FIRED, "the frame's sink did not fire");
        fold_row(&ok, &why, src[0] && s_field(js, ROW[i].sink, src, ROW[i].want), ROW[i].why);
        rows[i] = (Probe){ ROW[i].row, ok, i ? "fsOnMessage" : "fsTo", SESS_EXPLORE, why };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_framesink);
