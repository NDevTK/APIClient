#include "test_forced_rows.h"

/* The rows of the `storednote` document (fixture/storednote.h). */
static void probes_storednote(const char *js, Probe *tab, int *n) {
    const StoredSend s = stored_send(js, "/api/sr-note", 0);
    const Probe rows[] = {
        { "sq-note-reached", s.reached_tt, "srNoteAsk", SESS_EXPLORE, s.reached_why },
        { "sq-note-marked", s.marked_tt, "srNoteAsk", SESS_EXPLORE, s.marked_why },
        { "sq-note-verified", s.verified_tt, "srNoteAsk", SESS_EXPLORE, s.verified_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_storednote);
