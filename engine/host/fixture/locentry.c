#include "test_forced_rows.h"
#include "solver/engine.h"

/* The rows of the `locentry` document (fixture/locentry.h), every value Chrome 159.0.8154.112's. */
static void probes_locentry(const char *js, Probe *tab, int *n) {
    static const struct { const char *at, *why; } SEEN[] = {
        { "https://x.test/locent/ifrunk/a.html", "a Location's `href` was not parsed against the calling frame's base" },
        { "https://x.test/locent/ifrunk/b.html", "a function the frame called was taken for an entry of its own" },
        { "https://x.test/ifrunk/c.html", "a listener the frame's event called was not an entry of its own" },
        { "https://x.test/locent/ifrunk/d.html", "window.open's url was not parsed against the calling frame's base" },
    };
    const char *why = NULL, *twhy = NULL, *ewhy = NULL; int at = 1, tt = 1, et = 1;

    for (size_t i = 0; i < COUNTOF(SEEN); i++) fold_row(&at, &why, tf_seen_unforced(SEEN[i].at), SEEN[i].why);
    fold_row(&tt, &twhy, param_value_is(js, "/api/loctype-before", "t", "replace"),
             "a navigation of a page still loading did not replace");
    fold_row(&tt, &twhy, param_value_is(js, "/api/loctype-before", "t", "push"),
             "a navigation of a page still loading did not push where the person had just acted");
    fold_value_only(&tt, &twhy, js, "/api/loctype-after", "t", "push", "a navigation of a loaded page did not push");
    fold_value_only(&et, &ewhy, js, "/api/locenc", "link", "?%DF", "a link's query is not in the document's encoding");
    fold_row(&et, &ewhy, tf_seen_unforced("https://x.test/locenc/?h=%C3%9F"), "`search`'s query is not UTF-8");
    fold_row(&et, &ewhy, tf_seen_unforced("https://x.test/ifrunk/enc.html?q=%DF%26%2320013%3B"),
             "`href`'s query is not in the document's encoding, with a reference where it has no code");
    const Probe rows[] = { { "locentry-base", at, "parent.leGo", SESS_EXPLORE, why },
                           { "locentry-replace", tt, "/api/loctype-", SESS_EXPLORE, twhy },
                           { "locentry-encoding", et, "/locenc/", SESS_EXPLORE, ewhy } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_locentry);
