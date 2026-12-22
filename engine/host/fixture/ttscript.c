#include "test_forced_rows.h"

/* The rows of the `ttscript` document (fixture/ttscript.h). */
static void probes_ttscript(const char *js, Probe *tab, int *n) {
    static const char NONE[] =
        "-append.-again.2.-clone.-parsed.parsed.-split.4.-inner.5.-plain.TypeError.-data.-html.-s"
        "vg.-type.-null.-throw.-other.12.-remove.-two.-src.-end.VHTMLScriptElementtextstL.VHTMLSc"
        "riptElementtextstL.VHTMLScriptElementtextCon.VHTMLScriptElementtextstL.VHTMLScriptElemen"
        "ttextstL.VSVGScriptElementtextstLp.VHTMLScriptElementtextstL.VHTMLScriptElementtextstL.V"
        "HTMLScriptElementtextstL.VHTMLScriptElementtextstL.VHTMLScriptElementtextstL.VHTMLScript"
        "ElementtextstL.VHTMLScriptElementtextstL.VHTMLScriptElementtextstL.VHTMLScriptElementtex"
        "tstL.20";
    static const char POLICY[] =
        "-append.DHTM11.1.-again.-clone.DHTM11.3.-parsed.parsed.-split.4.-inner.5.-plain.DHTM0.0."
        "-data.DHTM11.6.-html.DHTM11.7.-svg.DSVG11.8.-type.DHTM11.-null.DHTM12.-throw.DHTM12.-oth"
        "er.DHTM12.12.12.-remove.DHTM12.-two.DHTM12.17.DHTM12.18.-src.DHTM12.DHTM12.-end.VHTMLScr"
        "iptElementtextstL.20";
    const char *why = NULL;
    int tt = 1;

    /* The page asks once its last script, whose `data:` address is an arrival, has run. */
    fold_row(&tt, &why, param_value_only_observed(js, "/api/st-done-none", "l", NONE),
             "NOT REACHED, or a script ran or was refused where Chrome does not, on the path with no default policy");
    fold_row(&tt, &why, param_undriven_count(js, "/api/st-done-policy", "l", POLICY) > 0,
             "a script ran, was refused or asked the default policy where Chrome does not");
    const Probe rows[] = { { "trusted-script-text", tt, "/api/st-done-", SESS_EXPLORE, why } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_ttscript);
