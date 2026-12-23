#include "test_forced_rows.h"
#include "test_forced_host.h"

/* The questions a hundred reads leave to a body: one layout's in `keptread`, and in `keptwrite`, where every read follows a write,
   one layout's and what each write moves. Each is under twice what it leaves. */
#define KL_READ_BODIES 2800
#define KL_WRITE_BODIES 12000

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
    static const TfNestWant STATE[] = {
        { "/api/keptstate", "s", "12000", "CSSOM View §6: a box no `:focus` rule moves is not at 300px after each focus move" },
        { "/api/keptstate", "c", "40", "Selectors 4 §9.3: a `:focus` rule's colour is not the focused element's, or stayed on it" },
        { "/api/keptstate", "t", "310", "Selectors 4 §9.3: a `:focus` rule's margin on a later sibling did not move its box" },
        { "/api/keptstate", "u", "300", "Selectors 4 §9.3: the box a `:focus` rule moved did not move back" }
    };
    static const TfNestWant ANIM[] = {
        { "/api/keptanim", "s", "6000", "CSSOM View §6: a box is not at 300px after each move of an animation of a colour" },
        { "/api/keptanim", "c", "41", "Web Animations §5.4: an animated colour is not the element's, or not what inherits it has" },
        { "/api/keptanim", "t", "320", "Web Animations §5.4: an animated margin did not move its box" },
        { "/api/keptanim", "u", "300", "Web Animations §4.5.14: the box a canceled animation moved did not move back" }
    };
    static const TfNestWant CLASS[] = {
        { "/api/keptclass", "s", "16500", "CSSOM View §6: a box no rule moved is not at 300px after each write of an attribute" },
        { "/api/keptclass", "c", "55", "Selectors 4 §6: a colour is not the one the rules give the attributes as written last" },
        { "/api/keptclass", "m", "310,320,330,300", "Selectors 4 §6: a box a class moves is not where the last one puts it" }
    };
    static const TfNestWant CONTAIN[] = {
        { "/api/keptcontain", "m", "8,58,8,58,8,58,8,58,8,58,8",
          "css-position-3 §2.1: a box is not placed against the ancestor that establishes its containing block now" }
    };
    static const TfNestWant BOX[] = {
        { "/api/keptbox", "n", "40", "forty writes of a class did not each lay a page out" },
        { "/api/keptbox", "c", "0", "CSSOM View §6: a rectangle read off the layout kept over a write is not the one a new layout "
                                    "gives its box" }
    };
    const char *xwhy = NULL, *bwhy = NULL, *cwhy = NULL, *awhy = NULL, *twhy = NULL, *rwhy = NULL, *wwhy = NULL, *swhy = NULL;
    int xt = 1, bt = 1, ct = 1, at = 1, rt = 1, wt = 1, st = 1, tt = 1;

    tf_nest_fold(js, READ, COUNTOF(READ), &rt, &rwhy);
    fold_row(&rt, &rwhy, tf_result_long(js, "_layoutJobsKept") >= 99,
             "a hundred reads in one task with no write between them did not each find the last one's layout");
    fold_row(&rt, &rwhy, tf_result_long(js, "_layoutStackedDeferred") < KL_READ_BODIES,
             "a hundred reads with no write between them laid the page out more than once");
    tf_nest_fold(js, WRITE, COUNTOF(WRITE), &wt, &wwhy);
    fold_row(&wt, &wwhy, tf_result_long(js, "_layoutStackedDeferred") < KL_WRITE_BODIES,
             "a read after a write of one box's margin laid out boxes the margin does not move");
    tf_nest_fold(js, STEP, COUNTOF(STEP), &st, &swhy);
    fold_row(&st, &swhy, tf_result_long(js, "_layoutJobsKept") >= 9,
             "ten reads in ten tasks of a world that forks nothing did not each find the last one's layout");
    tf_nest_fold(js, STATE, COUNTOF(STATE), &tt, &twhy);
    fold_row(&tt, &twhy, tf_result_long(js, "_layoutStackedDeferred") < KL_READ_BODIES * 3,
             "forty focus moves whose rules declare ink alone laid the page out again");
    tf_nest_fold(js, ANIM, COUNTOF(ANIM), &at, &awhy);
    fold_row(&at, &awhy, tf_result_long(js, "_layoutStackedDeferred") < KL_READ_BODIES * 4,
             "twenty moves of an animation of a colour laid the page out again");
    tf_nest_fold(js, CLASS, COUNTOF(CLASS), &ct, &cwhy);
    fold_row(&ct, &cwhy, tf_result_long(js, "_layoutStackedDeferred") < KL_READ_BODIES * 8,
             "fifty writes of attributes whose rules declare ink alone laid the page out again");
    tf_nest_fold(js, CONTAIN, COUNTOF(CONTAIN), &bt, &bwhy);
    tf_nest_fold(js, BOX, COUNTOF(BOX), &xt, &xwhy);
    const Probe rows[] = {
        { "layout-kept-box", xt, BOX[0].addr, SESS_EXPLORE, xwhy },
        { "layout-kept-containing-block", bt, CONTAIN[0].addr, SESS_EXPLORE, bwhy },
        { "layout-kept-class", ct, CLASS[0].addr, SESS_EXPLORE, cwhy },
        { "layout-kept-animation", at, ANIM[0].addr, SESS_EXPLORE, awhy },
        { "layout-kept-read", rt, READ[0].addr, SESS_EXPLORE, rwhy },
        { "layout-kept-write", wt, WRITE[0].addr, SESS_EXPLORE, wwhy },
        { "layout-kept-state", tt, STATE[0].addr, SESS_EXPLORE, twhy },
        { "layout-kept-step", st, STEP[0].addr, SESS_EXPLORE, swhy },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_keptlayout);
TF_HOST(keptstep, .docs = TF_HOST_DOCS("keptstep"), .person_world = true);
