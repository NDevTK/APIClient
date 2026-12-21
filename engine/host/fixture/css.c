#include "test_forced_rows.h"

/* The rows of the `css` document. */
static void probes_css(const char *js, Probe *tab, int *n) {
    /* §6.1's TWO CLAIMS, as the tokens the page's own comparison emitted. The expected bytes are in the
       document (see `/api/cssprop` in HTML_CSS above) because that is where the read happens and where nothing
       percent-encodes them; what reaches here is a verdict, and its failing spelling carries the actual value
       so a red row names what answered instead of only that something did.
       BOTH ARE ASKED OF THEIR OWN ENDPOINT'S OWN PARAM, because `CSSTEXTOK` is a SUFFIX of `CQCSSTEXTOK`,
       the container-query statement's passing value of `/api/csscontainerText2`: a token is unique only until
       some other statement chooses a longer name that contains it. */
    const char *cssprop_why = NULL;
 int cssprop_tt = 1;
    fold_row(&cssprop_tt, &cssprop_why, !!strstr(js, "\"/api/cssprop\""),
             "NOT REACHED: there is no /api/cssprop record at all, so this run did not answer the statement");
    fold_row(&cssprop_tt, &cssprop_why, param_value_is(js, "/api/cssprop", "v", "CSSPROPOK"),
             "§6.1 the CSSPropertyRule members did not answer as the page compared them (the record carries "
             "the CSSPROPBAD: spelling with the value that answered instead)");
    const char *csspropText_why = NULL;
 int csspropText_tt = 1;
    fold_row(&csspropText_tt, &csspropText_why, !!strstr(js, "\"/api/csspropText\""),
             "NOT REACHED: there is no /api/csspropText record at all, so this run did not answer the statement");
    fold_row(&csspropText_tt, &csspropText_why, param_value_is(js, "/api/csspropText", "v", "CSSTEXTOK"),
             "§6.1 the @property cssText serialisation is not what the page compared it against (the record "
             "carries the CSSTEXTBAD: spelling with the value that answered instead)");
    const char *csspropCv_why = NULL;
    int csspropCv_tt = 1;
    fold_row(&csspropCv_tt, &csspropCv_why, !!strstr(js, "\"/api/csspropCv\""),
             "NOT REACHED: there is no /api/csspropCv record at all, so this run did not answer the statement");
    fold_row(&csspropCv_tt, &csspropCv_why, param_value_is(js, "/api/csspropCv", "v", "CSSCVOK"),
             "CSS Properties and Values API 1 §2.1's registration did not decide the custom properties' computed "
             "values as the page compared them (the record carries CSSCVBAD: with the values that answered)");
    const char *csssys_why = NULL;
    int csssys_tt = 1;
    fold_row(&csssys_tt, &csssys_why, !!strstr(js, "\"/api/csssysfont\""),
             "NOT REACHED: there is no /api/csssysfont record at all, so this run did not answer the statement");
    fold_row(&csssys_tt, &csssys_why, param_value_is(js, "/api/csssysfont", "v", "CSSSYSOK"),
             "css-fonts-4 §2.7's system fonts did not answer what Chrome 155 answers (the record carries "
             "CSSSYSBAD: with the values that answered)");
    /* CSS COMPATIBILITY STANDARD §3.1's ALIAS, as the two tokens the page's own comparisons emitted — see the
       `<style id=kfsheet>` block in HTML above for what each one covers and why they are two. A red row here
       is a document that BOOTED, which is itself the first thing this fixture is about: the at-rule these
       cover used to abort at stage `create`, and a fixture that only proved the crash was gone would go green
       on a build that dropped the rule instead of building it. */
    int csswkkf_tt = page_verdict(js, "/api/csswkkf", "WKKF");
    int csswkkfText_tt = page_verdict(js, "/api/csswkkfText", "WKKFTEXT");
    /* CSS NESTING'S THREE CLAIMS, as the tokens the page's own comparisons emitted — the same arrangement the
       two rows above have and for the same reason: §6 "CSSOM"'s absolutized `selectorText`, §4's `:is()`
       specificity carried through the resolved cascade, and §3.3's nested group rule are three capabilities,
       and one boolean over them would say only that one of three unrelated things is wrong. The failing
       spelling of each carries the value that answered instead, so a red row names what to fix. */
    int cssnestsel_tt = page_verdict(js, "/api/cssnestsel", "NESTSEL");
    int cssnest_tt = page_verdict(js, "/api/cssnest", "NEST");
    int cssnestmedia_tt = page_verdict(js, "/api/cssnestmedia", "NESTMEDIA");
    /* Selectors 4 §3.6's pseudo-elements, parsed and serialized as Chrome 155 does and matching no element. */
    int csspseudoel_tt = page_verdict(js, "/api/csspseudoel", "PSEUDOEL");
    /* CSSOM §7.2's getComputedStyle of a pseudo-element: its cascade, inheritance and Chrome 155's step 3. */
    int cssgcspseudo_tt = page_verdict(js, "/api/cssgcspseudo", "GCSPSEUDO");
    /* CSS Generated Content 3 §1's `content`: grammar, specified serialization and computed value. */
    int csscontent_tt = page_verdict(js, "/api/csscontent", "CSSCONTENT");
    /* css-lists-3 §4.1 and §4.2's counter properties: grammar, specified serialization and computed value. */
    int csscounter_tt = page_verdict(js, "/api/csscounter", "CSSCOUNTER");
    /* css-content-3 §4.1's `quotes`: grammar, specified serialization and inherited computed value. */
    int cssquotes_tt = page_verdict(js, "/api/cssquotes", "CSSQUOTES");
    /* CSSOM §6.7.2's <number> as Chrome 155 serializes it: six significant digits, an exponent outside [1e-4, 1e6). */
    int cssnumber_tt = page_verdict(js, "/api/cssnumber", "CSSNUMBER");
    /* css-counter-styles-3 §9.2's CSSCounterStyleRule: preludes, descriptor grammars, cssText and setters. */
    int csscounterstyle_tt = page_verdict(js, "/api/csscounterstyle", "CSSCOUNTERSTYLE");
    /* SVG 2's stroke-dasharray with math function items: grammar, specified and computed values. */
    int cssdasharray_tt = page_verdict(js, "/api/cssdasharray", "CSSDASHARRAY");
    const Probe rows[] = {
        { "cssprop", cssprop_tt, "/api/cssprop?", SESS_EXPLORE, cssprop_why },
        { "cssprop-text", csspropText_tt, "/api/csspropText", SESS_EXPLORE, csspropText_why },
        { "cssprop-computed", csspropCv_tt, "/api/csspropCv", SESS_EXPLORE, csspropCv_why },
        { "css-system-font", csssys_tt, "/api/csssysfont", SESS_EXPLORE, csssys_why },
        { "css-webkit-keyframes", csswkkf_tt, "/api/csswkkf?", SESS_EXPLORE },
        { "css-webkit-keyframes-text", csswkkfText_tt, "/api/csswkkfText", SESS_EXPLORE },
        { "css-nesting-selectortext", cssnestsel_tt, "/api/cssnestsel", SESS_EXPLORE },
        { "css-nesting-cascade", cssnest_tt, "/api/cssnest?", SESS_EXPLORE },
        { "css-nesting-group-rule", cssnestmedia_tt, "/api/cssnestmedia", SESS_EXPLORE },
        { "css-pseudo-element-selector", csspseudoel_tt, "/api/csspseudoel", SESS_EXPLORE },
        { "css-pseudo-element-computed-style", cssgcspseudo_tt, "/api/cssgcspseudo", SESS_EXPLORE },
        { "css-content-property", csscontent_tt, "/api/csscontent", SESS_EXPLORE },
        { "css-counter-properties", csscounter_tt, "/api/csscounter", SESS_EXPLORE },
        { "css-quotes-property", cssquotes_tt, "/api/cssquotes", SESS_EXPLORE },
        { "css-number-serialization", cssnumber_tt, "/api/cssnumber", SESS_EXPLORE },
        { "css-counter-style-rule", csscounterstyle_tt, "/api/csscounterstyle", SESS_EXPLORE },
        { "css-stroke-dasharray-math", cssdasharray_tt, "/api/cssdasharray", SESS_EXPLORE },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_css);
