#include "test_forced_rows.h"
#include "test_forced_host.h"

/* The questions a hundred reads leave to a body: one layout's in `keptread`, and a hundred layouts' in `keptwrite`, where
   every read follows a write. Each is under twice what it leaves. */
#define KL_READ_BODIES 2800
#define KL_WRITE_BODIES 55000

/* The rows of the kept layout documents (fixture/keptlayout.h), one per document. */
static void probes_keptlayout(const char *js, Probe *tab, int *n) {
    static const TfNestWant READ[] = {
        { "/api/keptread", "s", "30000", "CSSOM View §6: a box below sixty 5px rows is not at 300px in each of a hundred reads" }
    };
    static const TfNestWant WRITE[] = {
        { "/api/keptwrite", "s", "34950", "CSSOM View §6: a read after a write of the box's margin does not answer the margin "
                                          "written before it" }
    };
    static const TfNestWant STEP[] = {
        { "/api/keptstep", "s", "3000", "CSSOM View §6: a box below sixty 5px rows is not at 300px in each of ten tasks" }
    };
    const char *rwhy = NULL, *wwhy = NULL, *swhy = NULL;
    int rt = 1, wt = 1, st = 1;

    tf_nest_fold(js, READ, COUNTOF(READ), &rt, &rwhy);
    fold_row(&rt, &rwhy, tf_result_long(js, "_layoutJobsKept") >= 99,
             "a hundred reads in one task with no write between them did not each find the last one's layout");
    fold_row(&rt, &rwhy, tf_result_long(js, "_layoutStackedDeferred") < KL_READ_BODIES,
             "a hundred reads with no write between them laid the page out more than once");
    tf_nest_fold(js, WRITE, COUNTOF(WRITE), &wt, &wwhy);
    fold_row(&wt, &wwhy, tf_result_long(js, "_layoutStackedDeferred") < KL_WRITE_BODIES,
             "a read after a write laid the page out more than once");
    tf_nest_fold(js, STEP, COUNTOF(STEP), &st, &swhy);
    fold_row(&st, &swhy, tf_result_long(js, "_layoutJobsKept") >= 9,
             "ten reads in ten tasks of a world that forks nothing did not each find the last one's layout");
    const Probe rows[] = {
        { "layout-kept-read", rt, READ[0].addr, SESS_EXPLORE, rwhy },
        { "layout-kept-write", wt, WRITE[0].addr, SESS_EXPLORE, wwhy },
        { "layout-kept-step", st, STEP[0].addr, SESS_EXPLORE, swhy },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_keptlayout);
TF_HOST(keptstep, .docs = TF_HOST_DOCS("keptstep"), .person_world = true);
