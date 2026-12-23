#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/rendering/rendering.h"

/* The rows of the `scrollahead` document (fixture/scrollahead.h). */
static void probes_scrollahead(const char *js, Probe *tab, int *n) {
    static const TfNestWant WANT[] = {
        { "/api/scrollahead", "bad", "ok,ok,ok,ok,ok,ok,ok,ok,ok,ok",
          "a page scrolled by its layers' movers does not look as its frame painted there does" },
        { "/api/scrollahead", "held", "2,2",
          "not the scroll container with somewhere to go and the child navigable alone hold a wheel" },
        { "/api/scrollahead", "fixed", "null",
          "a page with a background fixed to the window was handed to be scrolled before it is painted" },
    };
    const char *why = NULL;
    int tt = 1;

    tf_nest_fold(js, WANT, COUNTOF(WANT), &tt, &why);
    const Probe rows[] = {
        { "scroll-ahead", tt, "/api/scrollahead", SESS_EXPLORE, why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_scrollahead);
TF_HOST(scrollahead, .docs = TF_HOST_DOCS("scrollahead"), .person_world = true, .begin = rendering_shows_frames);
