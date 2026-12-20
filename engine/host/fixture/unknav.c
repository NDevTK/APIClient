#include "test_forced_rows.h"
#include "solver/engine.h"

/* The rows of the `unknav` document (fixture/unknav.h). Each arrival over a member its forced arm holds no example
   of navigates to the proposal, a forced world's load the zone is shown pinned, and never unpinned; the observed
   run's navigation to a member's observed example is its own unforced act. */
static void unknav_row(const char *js, Probe *tab, int *n, const char *forced, const char *observed,
                       const char *dest, const char *why_forced, const char *why_dest) {
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, !!strstr(js, observed), "NOT REACHED: the observed run's request is missing");
    fold_row(&tt, &why, !!strstr(js, forced), why_forced);
    fold_row(&tt, &why, tf_seen_line(dest, PENDING_PINNED_YES, PENDING_PROVENANCE_FORCED), why_dest);
    fold_row(&tt, &why, !tf_seen_line(dest, PENDING_PINNED_NO, NULL),
             "the proposal's navigation was shown to the zone unpinned, which the egress default sends");
    const Probe rows[] = { { "unknav", tt, forced + 1, SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

static void probes_unknav(const char *js, Probe *tab, int *n) {
    unknav_row(js, tab, n, "\"/api/unopenforced", "\"/api/unopenobserved", "https://x.test/unknav/open",
               "there is no /api/unopenforced record: window.open's url held no example on the forced arm",
               "no pinned forced load of /unknav/open: window.open did not navigate to the url's proposal");
    unknav_row(js, tab, n, "\"/api/unhrefforced", "\"/api/unhrefobserved", "https://x.test/unknav/href",
               "there is no /api/unhrefforced record: the href setter's value held no example on the forced arm",
               "no pinned forced load of /unknav/href: the href setter did not navigate to the value's proposal");
    unknav_row(js, tab, n, "\"/api/unassignforced", "\"/api/unassignobserved", "https://x.test/unknav/assign",
               "there is no /api/unassignforced record: assign()'s url held no example on the forced arm",
               "no pinned forced load of /unknav/assign: assign() did not navigate to the url's proposal");
    unknav_row(js, tab, n, "\"/api/uncatforced", "\"/api/uncatobserved", "https://x.test/unknav/cat/",
               "there is no /api/uncatforced record: the href setter's concatenated value held no example on the "
               "forced arm",
               "no pinned forced load under /unknav/cat/: the href setter did not navigate to the concatenation "
               "derived again over the member's proposal");
    {
        const char *why = NULL; int tt = 1;

        fold_row(&tt, &why, tf_seen_unforced("https://x.test/unknav/obs"),
                 "no unforced load of /unknav/obs: assign() over a member holding its observed example did not "
                 "navigate the observed run");
        const Probe rows[] = { { "unknav", tt, "location.assign(u.g)", SESS_EXPLORE, why } };
        probes_append(tab, n, rows, (int)COUNTOF(rows));
    }
}

TF_ROWS(probes_unknav);
