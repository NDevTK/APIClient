#include "test_forced_rows.h"

/* The rows of the `fpaselect` document (fixture/fpaselect.h): the prompt's filter over the record's unknown suffix
   takes the world where it equals the saved file's `.txt`, which the page then reads back, and the world where
   no key or suffix admits the file. */
static void probes_fpaselect(const char *js, Probe *tab, int *n) {
    const char *p_why = NULL; int p_tt = 1;
    fold_row(&p_tt, &p_why, param_value_is(js, "/api/fps-pick", "got", "picked-a.txt-.txt-1"),
             "no /api/fps-pick?got=picked-a.txt-.txt-1 record: no arm admitted a.txt by the record's unknown "
             "suffix with the page's own read of that suffix answering \".txt\"");
    const char *m_why = NULL; int m_tt = 1;
    fold_row(&m_tt, &m_why, param_value_is(js, "/api/fps-pick", "got", "AbortError-none-1"),
             "no /api/fps-pick?got=AbortError-none-1 record: no arm had the record's unknown key and suffix admit "
             "nothing, leaving the prompt empty");
    const Probe rows[] = {
        { "fps-suffix-pin", p_tt, "/api/fps-pick", SESS_EXPLORE, p_why },
        { "fps-none", m_tt, "/api/fps-pick", SESS_EXPLORE, m_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_fpaselect);
