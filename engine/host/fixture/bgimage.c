#include "test_forced_rows.h"
#include "solver/engine.h"

/* Whether the zone was shown a request for /api/bgr/`name`: an image's is a pending line and no record of the page's. */
static int bgimage_asked(const char *name)
{
    char url[64];
    int n = snprintf(url, sizeof url, "https://x.test/api/bgr/%s", name);

    CHECK(n > 0 && (size_t)n < sizeof url, "a background image row's address did not fit its buffer");
    return tf_seen_line(url, PENDING_PINNED_NO, NULL) || tf_seen_line(url, PENDING_PINNED_YES, NULL);
}

/* The rows of the `bgimage` document (fixture/bgimage.h). */
static void probes_bgimage(const char *js, Probe *tab, int *n) {
    static const char *const ASKED[] = { "shown", "far", "hidden", "clear", "contents", "won", "pseudo-none", "marked", "final", "flushed", "after" };
    static const char *const NOT_ASKED[] = { "lost", "none", "child", "overwritten" };
    const char *px_why = NULL, *rq_why = NULL, *cv_why = NULL;
    int px_tt = 1, rq_tt = 1, cv_tt = 1;
    unsigned i;

    fold_row(&cv_tt, &cv_why, param_unforced_is(js, "/api/bgcomp", "v", "OK"),
             "a url or an image-set() does not compute as Chrome's (the record carries BAD with each value's index)");
    fold_row(&px_tt, &px_why, !!strstr(js, "\"/api/bgimage\""), "NOT REACHED: there is no record of the sampled frame");
    fold_row(&px_tt, &px_why, param_unforced_is(js, "/api/bgimage", "v", "OK"),
             "a background layer's pixel is not Chrome's (the record carries BAD with each point, its color and Chrome's)");
    for (i = 0; i < COUNTOF(ASKED); i++)
        fold_row(&rq_tt, &rq_why, bgimage_asked(ASKED[i]), "an image Chrome asks for was not asked for");
    for (i = 0; i < COUNTOF(NOT_ASKED); i++)
        fold_row(&rq_tt, &rq_why, !bgimage_asked(NOT_ASKED[i]), "an image Chrome does not ask for was asked for");
    {
        const Probe rows[] = {
            { "background-image-paint", px_tt, "/api/bgimage", SESS_EXPLORE, px_why },
            { "background-image-computed", cv_tt, "/api/bgcomp", SESS_EXPLORE, cv_why },
            { "background-image-fetch", rq_tt, "/api/bgr/shown", SESS_EXPLORE, rq_why },
        };

        probes_append(tab, n, rows, (int)COUNTOF(rows));
    }
}

TF_ROWS(probes_bgimage);
