#include "test_forced_rows.h"

/* The rows of the `inputbutton` document (fixture/inputbutton.h). */
static void probes_inputbutton(const char *js, Probe *tab, int *n) {
    const char *lb_why = NULL, *ua_why = NULL; int lb_tt = 1, ua_tt = 1;
    int reached = !!strstr(js, "\"/api/inputbutton\"");
    /* HTML §15.5.12: the button's contents are its label, laid out in its own box. */
    fold_row(&lb_tt, &lb_why, reached,
             "NOT REACHED: there is no /api/inputbutton record, so the document aborted before its fetch");
    fold_row(&lb_tt, &lb_why, param_value_is(js, "/api/inputbutton", "b1", "62x24"),
             "HTML §15.5.12: `value=\"Send it\"` is not its label's 49.8px line plus 12px of padding and border");
    fold_row(&lb_tt, &lb_why, param_value_is(js, "/api/inputbutton", "b2", "62x24") &&
                              param_value_is(js, "/api/inputbutton", "b3", "54x24"),
             "HTML §15.5.12: a Submit or Reset Button with no `value` is not its derived label's line");
    fold_row(&lb_tt, &lb_why, param_value_is(js, "/api/inputbutton", "b4", "33x24"),
             "HTML §15.5.12: a Button's `value` is not its label");
    fold_row(&lb_tt, &lb_why, param_value_is(js, "/api/inputbutton", "b5", "12x24"),
             "HTML §15.5.12: a Button with no `value` is not as high as one with a character");
    /* HTML §15.3.10 Form controls' rules. */
    fold_row(&ua_tt, &ua_why, reached,
             "NOT REACHED: there is no /api/inputbutton record, so the document aborted before its fetch");
    fold_row(&ua_tt, &ua_why, param_value_is(js, "/api/inputbutton", "b6", "100x24") &&
                              param_value_is(js, "/api/inputbutton", "bs", "border-box") &&
                              param_value_is(js, "/api/inputbutton", "tbs", "content-box"),
             "HTML §15.3.10: a Submit Button is not `box-sizing: border-box`, or a Text input is");
    fold_row(&ua_tt, &ua_why, param_value_is(js, "/api/inputbutton", "lh", "normal"),
             "HTML §15.3.10: an input's `line-height` is not `initial`, so it inherited its body's 40px");
    fold_row(&ua_tt, &ua_why, param_value_is(js, "/api/inputbutton", "th", "16x21_normal.14x37_33px.30x19_normal.34x39_33px"),
             "a natively painted button or drop-down box took the author's `line-height`, or a styled one did not");
    const Probe rows[] = {
        { "input-button-label", lb_tt, "/api/inputbutton", SESS_EXPLORE, lb_why },
        { "input-button-ua-sheet", ua_tt, "/api/inputbutton", SESS_EXPLORE, ua_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_inputbutton);
