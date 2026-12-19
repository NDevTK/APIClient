#include "test_forced_rows.h"

/* The rows of the `fragdialog` document. */
static void probes_fragdialog(const char *js, Probe *tab, int *n) {
    /* `replaceChildren` removes an open dialog and inserts another: the removed one's close watcher is destroyed
       before the inserted one's is established, so with a second group allowed the inserted dialog's group is
       its own and the close request that closes it leaves `c` open. With one group allowed `c` and the inserted
       dialog share it and close together, so `0open` is no world's: the arm and `c`'s state are the platform's
       answers, which a drive reads as a page timeline does. Every record is driven, since the close request is
       the tool's act; the orphan drive of the never-called `close` listener reports `0dopen` or `1dopen`. */
    const char *fragdialog_why = NULL;
 int fragdialog_tt = 1;
    fold_row(&fragdialog_tt, &fragdialog_why,
             param_value_is(js, "/api/fragdialogready", "a", "1") && !!strstr(js, "\"/api/fragdialog\""),
             "NOT REACHED: no arm both gained the second close-watcher group (the picker resolved) and closed "
             "the inserted dialog");
    fold_row(&fragdialog_tt, &fragdialog_why,
             param_value_is(js, "/api/fragdialog", "s", "1open") &&
                 !emitted_record_has(js, "/api/fragdialog", "\"1shut\""),
             "the close request that closed the inserted dialog also closed `c` on the arm with two groups "
             "allowed — the inserted dialog's close watcher joined `c`'s group because the removed dialog's "
             "was destroyed after it was established, where DOM §4.2.3's replace all removes before it inserts");
    fold_row(&fragdialog_tt, &fragdialog_why, !emitted_record_has(js, "/api/fragdialog", "\"0open\""),
             "a world saw the inserted dialog close with `c` open on the arm with one group allowed — HTML "
             "§6.10.2's establish appended the inserted dialog's close watcher to `c`'s group, so one close request "
             "closes both");
    const Probe rows[] = {
        { "frag-dialog", fragdialog_tt, "/api/fragdialog", SESS_EXPLORE, fragdialog_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fragdialog);
