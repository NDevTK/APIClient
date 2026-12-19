#include "test_forced_rows.h"

/* The rows of the `scrollflex` document (fixture/scrollflex.h); Chrome 155.0.8059.84 and Firefox 158.0.1 give
   every number they expect but h5, which is css-flexbox-1 §9.6 step 14's centring of a 30px item on a 10px line. */
static void probes_scrollflex(const char *js, Probe *tab, int *n) {
    const char *sf_why = NULL; int sf_tt = !!strstr(js, "\"/api/scrollflex\"");

    fold_row(&sf_tt, &sf_why, sf_tt,
             "NOT REACHED: there is no /api/scrollflex record at all, so the document aborted before its fetch");
    fold_row(&sf_tt, &sf_why, param_value_is(js, "/api/scrollflex", "d1", "300"),
             "CSSOM VIEW §2: an anonymous flex item after a 300px item does not end the scrolling area 300px past the same text in a block");
    fold_row(&sf_tt, &sf_why, param_value_is(js, "/api/scrollflex", "w2", "50"),
             "CSSOM VIEW §2: an anonymous flex item that fits widens its 50px container's scrolling area");
    fold_row(&sf_tt, &sf_why, param_value_is(js, "/api/scrollflex", "d3", "0"),
             "CSSOM VIEW §2: a stretched anonymous flex item's line boxes do not reach as far down as the same text in a block");
    fold_row(&sf_tt, &sf_why, param_value_is(js, "/api/scrollflex", "h4", "5"),
             "CSSOM VIEW §2: an anonymous flex item aligned to its 5px line's end deepens its container's scrolling area");
    fold_row(&sf_tt, &sf_why, param_value_is(js, "/api/scrollflex", "h5", "20"),
             "CSSOM VIEW §2: an element flex item centred on a 10px line does not reach 20px down its scroller's scrolling area");
    fold_row(&sf_tt, &sf_why, param_value_is(js, "/api/scrollflex", "d6", "0"),
             "CSSOM VIEW §2: a wrapped anonymous flex item's lines do not reach as far down as the same content in a block");
    fold_row(&sf_tt, &sf_why, param_value_is(js, "/api/scrollflex", "c7", "70"),
             "css-flexbox-1 §9.7: a `flex: 1` column item's clientHeight is not the 70px its line leaves it");
    const Probe rows[] = {
        { "scrolling-area-anonymous-flex-item", sf_tt, "/api/scrollflex", SESS_EXPLORE, sf_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_scrollflex);
