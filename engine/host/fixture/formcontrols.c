#include "test_forced_rows.h"

/* The rows of the `formcontrols` document (fixture/formcontrols.h): Chrome 155's text field, button, checkbox,
   radio and textarea boxes. */
static void probes_formcontrols(const char *js, Probe *tab, int *n) {
    const char *fc_why = NULL; int fc_tt = 1;
    const char *bw_why = NULL; int bw_tt = 1;
    const char *tk_why = NULL; int tk_tt = 1;
    const char *ta_why = NULL; int ta_tt = 1;
    const char *ph_why = NULL; int ph_tt = 1;
    const char *mg_why = NULL; int mg_tt = 1;

    fold_row(&fc_tt, &fc_why, !!strstr(js, "\"/api/formcontrols\""),
             "NOT REACHED: no /api/formcontrols record, so the document aborted before its fetch (a form "
             "control's layout, or a 3-D border style's paint)");
    fold_row(&fc_tt, &fc_why, param_value_is(js, "/api/formcontrols", "f", "185x21"),
             "a default text field is not Chrome 155's 185x21: Blink's TextFieldIntrinsicInlineSize over "
             "13.333333px Arial, the 1px 2px padding and the 2px inset border (core/layout/layout_text_control.c)");
    fold_row(&fc_tt, &fc_why, param_value_is(js, "/api/formcontrols", "dy", "0"),
             "the text field's top is not level with the button's on their line: the field's baseline is its "
             "inner editor line's (layout_text_control_baseline)");
    fold_row(&tk_tt, &tk_why, !!strstr(js, "\"/api/formcontrols\""), "NOT REACHED: no /api/formcontrols record");
    fold_row(&tk_tt, &tk_why, param_value_is(js, "/api/formcontrols", "t", "13x13,13x13,3,3,20"),
             "a checkbox and a radio are not Chrome 155's 13x13, 3px below the top of a 20px line: the theme part's "
             "size (core/paint/native_theme.c) and the border-box baseline edge (layout_text_control_baseline)");
    fold_row(&tk_tt, &tk_why, param_value_is(js, "/api/formcontrols", "a", "auto,none,0x0,0x0"),
             "the computed `appearance` of a checkbox is not `auto`, or `-webkit-appearance: none` did not reach "
             "it, or an `appearance: none` checkbox or radio kept the theme part's size (Chrome 155: 0x0; "
             "core/layout/layout_theme.c's effective appearance)");
    fold_row(&ta_tt, &ta_why, !!strstr(js, "\"/api/formcontrols\""), "NOT REACHED: no /api/formcontrols record");
    fold_row(&ta_tt, &ta_why, param_value_is(js, "/api/formcontrols", "x", "182x36,87x51,auto,15"),
             "a textarea is not Chrome 155's: 182x36 by default and 87x51 at cols=10 rows=3 with `overflow: "
             "hidden` (Blink's TextAreaIntrinsicInlineSize/BlockSize with a 15px scrollbar), `overflow-y` "
             "computing `auto`, its top 15px into its paragraph (its bottom margin edge on the baseline)");
    fold_row(&ph_tt, &ph_why, !!strstr(js, "\"/api/formcontrols\""), "NOT REACHED: no /api/formcontrols record");
    fold_row(&ph_tt, &ph_why, param_value_is(js, "/api/formcontrols", "p",
                                             "185x21@15,185x21@15,185x36@22,185x36@22"),
             "a text field's inner line is not Chrome 155's under a percentage `height`: TextControlInnerEditorElement "
             "drops a 30px line height to `normal` where `height` holds a percentage, and keeps it for `auto` and "
             "an intrinsic keyword (core/layout/layout_text_control.c)");
    fold_row(&mg_tt, &mg_why, !!strstr(js, "\"/api/formcontrols\""), "NOT REACHED: no /api/formcontrols record");
    {
        static const char MG_CHROME[] = "80x16@1.1875/18,160x16@1.1875/18,120x24@2.796875/28";
        static char mg_seen[400], mg_text[600];

        param_values_other(js, "/api/formcontrols", "g", MG_CHROME, mg_seen, sizeof mg_seen);
        snprintf(mg_text, sizeof mg_text, "a meter or a progress is not Chrome 155's box (%s): html.css's "
                 "inline-block of 1em by 5em or 10em, border-box, lowered by 0.2em "
                 "(core/css/css_style_declaration.c's cssd_ua_form_control); this run gave %s", MG_CHROME, mg_seen);
        fold_row(&mg_tt, &mg_why, param_value_is(js, "/api/formcontrols", "g", MG_CHROME), mg_text);
    }
    fold_row(&bw_tt, &bw_why, !!strstr(js, "\"/api/formcontrols\""), "NOT REACHED: no /api/formcontrols record");
    fold_row(&bw_tt, &bw_why, param_value_is(js, "/api/formcontrols", "b", "64.17x21"),
             "a default button is not Chrome 155's 64.171875x21: its label's shrink-to-fit width in 13.333333px "
             "Arial, which Chrome takes in LayoutUnits (1/64 px), plus 1px 6px padding and a 2px border");
    const Probe rows[] = {
        { "form-control-boxes", fc_tt, "/api/formcontrols", SESS_EXPLORE, fc_why },
        { "form-control-button-width", bw_tt, "/api/formcontrols", SESS_EXPLORE, bw_why },
        { "form-control-tick-parts", tk_tt, "/api/formcontrols", SESS_EXPLORE, tk_why },
        { "form-control-textarea", ta_tt, "/api/formcontrols", SESS_EXPLORE, ta_why },
        { "form-control-field-height-percent", ph_tt, "/api/formcontrols", SESS_EXPLORE, ph_why },
        { "form-control-meter-progress", mg_tt, "/api/formcontrols", SESS_EXPLORE, mg_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_formcontrols);
