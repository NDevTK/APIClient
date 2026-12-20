#include "test_forced_rows.h"

/* The rows of the `unkaddr` document (fixture/unkaddr.h): each address arrival given a reply member its forced
   arm holds no example of runs past its sink, and the observed run takes the arm the reply's example gives. */
static void unkaddr_row(const char *js, Probe *tab, int *n, const char *name, const char *forced,
                        const char *observed, const char *why_forced) {
    const char *why = NULL; int tt = 1;

    fold_row(&tt, &why, !!strstr(js, observed), "NOT REACHED: the observed run's request is missing");
    fold_row(&tt, &why, !!strstr(js, forced), why_forced);
    const Probe rows[] = { { name, tt, forced + 1, SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

static void probes_unkaddr(const char *js, Probe *tab, int *n) {
    unkaddr_row(js, tab, n, "unkaddr", "\"/api/uapushforced", "\"/api/uapushobserved",
                "there is no /api/uapushforced record: pushState's url held no example on the forced arm and the "
                "world ended at its address");
    unkaddr_row(js, tab, n, "unkaddr", "\"/api/uareplaceforced", "\"/api/uareplaceobserved",
                "there is no /api/uareplaceforced record: replaceState's url held no example on the forced arm");
    unkaddr_row(js, tab, n, "unkaddr", "\"/api/uasearchforced", "\"/api/uasearchobserved",
                "there is no /api/uasearchforced record: the search setter's value held no example on the forced "
                "arm");
    unkaddr_row(js, tab, n, "unkaddr", "\"/api/uapathforced", "\"/api/uapathobserved",
                "there is no /api/uapathforced record: the pathname setter's value held no example on the forced "
                "arm");
    unkaddr_row(js, tab, n, "unkaddr", "\"/api/uapushcatforced", "\"/api/uapushcatobserved",
                "there is no /api/uapushcatforced record: pushState's url, a concatenation of a page literal and a "
                "member, held no example on the forced arm");
}

TF_ROWS(probes_unkaddr);
