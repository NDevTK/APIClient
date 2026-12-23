#include <stdio.h>

#include "test_forced_rows.h"

/* Folds the one value `val` of `pname` over the requests the page's own control flow made: a drive of the page's
   `skNote` leaves its unknown argument in the list a later request reports. `wrong` is stated with what arrived. */
static void sk_only(int *tt, const char **why, const char *js, const char *url, const char *pname, const char *val,
                    const char *wrong, char *buf, size_t cap) {
    char got[1024];

    if (!*tt || param_value_only_undriven(js, url, pname, val)) return;   /* the first reason stays in `buf` */
    param_undriven_values(js, url, pname, got, sizeof got);
    snprintf(buf, cap, "%s (%s: %s)", wrong, pname, got);
    fold_row(tt, why, 0, buf);
}

/* The rows of the `slotkeys` document (fixture/slotkeys.h). */
static void probes_slotkeys(const char *js, Probe *tab, int *n) {
    static char leaks[1024];
    const char *sk_why = NULL; int sk_tt = 1;

    fold_row(&sk_tt, &sk_why, !!strstr(js, "\"/api/slotkeys\""),
             "NOT REACHED: there is no /api/slotkeys record at all, so the document aborted before its fetch");
    sk_only(&sk_tt, &sk_why, js, "/api/slotkeys", "ctl", "2",
            "the control is not armed: a page object's unique and registered symbols are not both reported", leaks, sizeof leaks);
    sk_only(&sk_tt, &sk_why, js, "/api/slotkeys", "k", "none", "a key that is no property its interface defines is listed",
            leaks, sizeof leaks);
    sk_only(&sk_tt, &sk_why, js, "/api/slotkeys", "n", "0",
            "ECMAScript §6.1.7.2: a platform object lists a key that is no property its interface defines", leaks, sizeof leaks);
    static char seen[1024];
    const char *tr_why = NULL; int tr_tt = 1;

    fold_row(&tr_tt, &tr_why, !!strstr(js, "\"/api/slotkeystrap\""),
             "NOT REACHED: there is no /api/slotkeystrap record at all, so the document aborted before its fetch");
    sk_only(&tr_tt, &tr_why, js, "/api/slotkeystrap", "tk", "none", "a key that is no property its interface defines is listed",
            seen, sizeof seen);
    sk_only(&tr_tt, &tr_why, js, "/api/slotkeystrap", "trap", "0",
            "ECMAScript §6.1.7.2: an internal slot is not inherited, and a slot write walked a prototype chain "
            "into a page's Proxy", seen, sizeof seen);
    sk_only(&tr_tt, &tr_why, js, "/api/slotkeystrap", "frz", "1",
            "DOM §2.7: a listener added to a non-extensible element did not fire, so its listener list was "
            "refused as a property", seen, sizeof seen);
    sk_only(&tr_tt, &tr_why, js, "/api/slotkeystrap", "brand", "TypeError",
            "DOM §2.2: an Event getter over a Proxy did not throw a TypeError", seen, sizeof seen);
    sk_only(&tr_tt, &tr_why, js, "/api/slotkeystrap", "rcv", "TypeError-TypeError",
            "Web IDL §3.7 Interfaces: addEventListener or the classList getter did not refuse a Proxy "
            "receiver, which implements no interface, with a TypeError", seen, sizeof seen);
    static char meta[512];
    const char *mt_why = NULL; int mt_tt = 1;

    fold_row(&mt_tt, &mt_why, !!strstr(js, "\"/api/slotkeysmeta\""),
             "NOT REACHED: there is no /api/slotkeysmeta record at all, so the module script did not run");
    sk_only(&mt_tt, &mt_why, js, "/api/slotkeysmeta", "k", "none", "a key that is no property its interface defines is listed",
            meta, sizeof meta);
    sk_only(&mt_tt, &mt_why, js, "/api/slotkeysmeta", "n", "0",
            "HTML §8.1.6.7.1 HostGetImportMetaProperties: import.meta or its resolve function lists a key "
            "no specification defines", meta, sizeof meta);
    const Probe rows[] = {
        { "internal-slot-keys-unobservable", sk_tt, "/api/slotkeys", SESS_EXPLORE, sk_why },
        { "internal-slot-not-inherited", tr_tt, "/api/slotkeystrap", SESS_EXPLORE, tr_why },
        { "import-meta-slot-keys-unobservable", mt_tt, "/api/slotkeysmeta", SESS_EXPLORE, mt_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_slotkeys);
