#include "test_forced_rows.h"

/* The rows of the `clientextent` document (fixture/clientextent.h). */
static void probes_clientextent(const char *js, Probe *tab, int *n) {
    /* CSSOM VIEW §6's `clientHeight`/`clientWidth` answers, and the rest the first one takes, read from the
       counter element_view.c raises where the step machine yields. */
    const char *rests = strstr(js, "\"_layoutClientExtentRests\":");
    long nrests = rests ? strtol(rests + strlen("\"_layoutClientExtentRests\":"), NULL, 10) : -1;
    const char *cext_why = NULL; int cext_tt = 1;
    const char *cextr_why = NULL; int cextr_tt = 1;

    fold_row(&cext_tt, &cext_why, !!strstr(js, "\"/api/cext\""),
             "NOT REACHED: there is no /api/cext record at all, so the document aborted before its fetch");
    fold_row(&cext_tt, &cext_why, param_value_is(js, "/api/cext", "h", "130"),
             "CSSOM VIEW §6 step 3: `clientHeight` is not the 130px padding edge of twelve 10px rows");
    fold_row(&cext_tt, &cext_why, param_value_is(js, "/api/cext", "w", "86"),
             "CSSOM VIEW §6 step 3: `clientWidth` is not the shrink-to-fit inline-block's 86px padding edge");
    fold_row(&cext_tt, &cext_why, param_value_is(js, "/api/cext", "s", "0"),
             "CSSOM VIEW §6 step 1: an inline box's `clientWidth` is not 0");
    fold_row(&cextr_tt, &cextr_why, rests != NULL,
             "the result document carries no `_layoutClientExtentRests` row from solver/metrics/layout.def");
    fold_row(&cextr_tt, &cextr_why, nrests >= 1,
             "CSSOM VIEW §6's `clientHeight` over a content height wider than one activation took no rest, so it "
             "ran to completion instead of yielding with its questions suspended");
    /* §6's getBoundingClientRect() and getClientRects() answers, and the rest the first one takes. */
    const char *rrests = strstr(js, "\"_layoutClientRectsRests\":");
    long nrrests = rrests ? strtol(rrests + strlen("\"_layoutClientRectsRests\":"), NULL, 10) : -1;
    const char *crect_why = NULL; int crect_tt = 1;
    fold_row(&crect_tt, &crect_why, param_value_is(js, "/api/cext", "bh", "130"),
             "CSSOM VIEW §6: getBoundingClientRect() is not the 130px border area of twelve 10px rows");
    fold_row(&crect_tt, &crect_why, param_value_is(js, "/api/cext", "rl", "1"),
             "CSSOM VIEW §6: an inline box on one line does not have one client rectangle");
    fold_row(&crect_tt, &crect_why, rrests != NULL,
             "the result document carries no `_layoutClientRectsRests` row from solver/metrics/layout.def");
    fold_row(&crect_tt, &crect_why, nrrests >= 1,
             "CSSOM VIEW §6's getBoundingClientRect() over a content height wider than one activation took no "
             "rest, so it ran to completion instead of yielding with its questions suspended");
    /* §9's Range members over the same box, and the rests they take on their own job. */
    const char *grests = strstr(js, "\"_layoutRangeRectsRests\":");
    long ngrests = grests ? strtol(grests + strlen("\"_layoutRangeRectsRests\":"), NULL, 10) : -1;
    const char *rg_why = NULL; int rg_tt = 1;
    fold_row(&rg_tt, &rg_why, param_value_is(js, "/api/cext", "rgh", "130"),
             "CSSOM VIEW §9: a range selecting the box does not have the box's 130px border area as its bounding "
             "rectangle");
    fold_row(&rg_tt, &rg_why, param_value_is(js, "/api/cext", "rgn", "1"),
             "CSSOM VIEW §9: a range selecting one box does not have that box's one client rectangle");
    fold_row(&rg_tt, &rg_why, param_value_is(js, "/api/cext", "rch", "120"),
             "CSSOM VIEW §9 steps 3 and 4: the bounding rectangle of a range over twelve 10px rows is not 120px tall");
    fold_row(&rg_tt, &rg_why, param_value_is(js, "/api/cext", "rcn", "12"),
             "CSSOM VIEW §9: a range over twelve rows does not have one client rectangle per row");
    fold_row(&rg_tt, &rg_why, grests != NULL,
             "the result document carries no `_layoutRangeRectsRests` row from solver/metrics/layout.def");
    fold_row(&rg_tt, &rg_why, ngrests >= 1,
             "CSSOM VIEW §9's Range members over a content height wider than one activation took no rest, so they "
             "ran to completion instead of yielding with their questions suspended");
    /* §10's offsetX/offsetY in a listener during dispatch and outside it, and the rests step 1 takes. */
    const char *mrests = strstr(js, "\"_layoutMouseOffsetRests\":");
    long nmrests = mrests ? strtol(mrests + strlen("\"_layoutMouseOffsetRests\":"), NULL, 10) : -1;
    const char *mo_why = NULL; int mo_tt = 1;
    fold_row(&mo_tt, &mo_why, param_value_is(js, "/api/cext", "ox", "17"),
             "CSSOM VIEW §10 step 1: offsetX during dispatch is not pageX 50 minus the target's 33px padding edge");
    fold_row(&mo_tt, &mo_why, param_value_is(js, "/api/cext", "oy", "17"),
             "CSSOM VIEW §10 step 1: offsetY during dispatch is not pageY 160 minus the target's 143px padding edge");
    fold_row(&mo_tt, &mo_why, param_value_is(js, "/api/cext", "ux", "50"),
             "CSSOM VIEW §10 step 2: offsetX outside dispatch is not the pageX 50");
    fold_row(&mo_tt, &mo_why, mrests != NULL,
             "the result document carries no `_layoutMouseOffsetRests` row from solver/metrics/layout.def");
    fold_row(&mo_tt, &mo_why, nmrests >= 1,
             "CSSOM VIEW §10's offsetY over a target below 130px of rows took no rest, so step 1's padding edge ran "
             "to completion instead of yielding with its questions suspended");
    const Probe rows[] = {
        { "client-extent-values", cext_tt, "/api/cext", SESS_EXPLORE, cext_why },
        { "client-extent-rests", cextr_tt, "/api/cext", SESS_EXPLORE, cextr_why },
        { "client-rects-rests", crect_tt, "/api/cext", SESS_EXPLORE, crect_why },
        { "range-rects", rg_tt, "/api/cext", SESS_EXPLORE, rg_why },
        { "mouse-offset", mo_tt, "/api/cext", SESS_EXPLORE, mo_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_clientextent);
