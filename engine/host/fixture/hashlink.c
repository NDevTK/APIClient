#include "test_forced_rows.h"

/* The row of the `hashlink` document (fixture/hashlink.h): a click on a hash link navigates its document to the
   fragment, as Chrome does: the `navigate` event of a same-document push from the link, user-initiated, then
   `hashchange` at the new hash. */
static void probes_hashlink(const char *js, Probe *tab, int *n) {
    const char *why = NULL; int tt = 1;
    fold_row(&tt, &why, !!strstr(js, "\"/api/hl/click"),
             "NOT REACHED: there is no /api/hl/click record, so no click on the hash link ran");
    fold_row(&tt, &why, param_value_is(js, "/api/hl/nav", "same", "true") &&
                        param_value_is(js, "/api/hl/nav", "type", "push"),
             "there is no /api/hl/nav record with Chrome's same=true and type=push: the link's activation did not "
             "fire §7.4.2.3.3's navigate event as a same-document push");
    fold_row(&tt, &why, param_value_is(js, "/api/hl/nav", "src", "hlLink") &&
                        param_value_is(js, "/api/hl/nav", "ui", "true"),
             "there is no /api/hl/nav record with Chrome's src=hlLink and ui=true: the navigate event did not carry "
             "the link as its sourceElement and the person's click as userInitiated");
    fold_row(&tt, &why, param_value_is(js, "/api/hl/hash", "h", "%23user%2F42"),
             "there is no /api/hl/hash record with Chrome's h=%23user%2F42: the fragment navigation did not move "
             "the address and queue `hashchange`");
    const Probe rows[] = { { "hashlink", tt, "href='#user/42'", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_hashlink);
