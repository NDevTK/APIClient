#include "test_forced_rows.h"

/* The rows of the `scope` document (fixture/scope.h): CSS Cascade 6 §3.5's `@scope` and CSS Nesting 1 §5's nested
   declarations through CSSOM and the cascade answer what Chrome 155.0.8059.84 answers on the same page. */
static void probes_scope(const char *js, Probe *tab, int *n) {
    const char *sc_why = NULL; int sc_tt = 1;
    fold_row(&sc_tt, &sc_why, !!strstr(js, "\"/api/atscope\""),
             "NOT REACHED: no /api/atscope record, so the `@scope` document never reported");
    fold_row(&sc_tt, &sc_why,
             param_value_is(js, "/api/atscope", "r",
                            "5_T_T_T_T_T_T_T_.foo%7C%3Ascope%20%3E%20.b_c1%3D1_c1o%3Dauto_c2%3D2_c2l%3Dauto_c3%3D3"
                            "_c4%3Dauto_q1%3D1_q2%3D2_q4%3D1_q5%3Dauto_q6%3Dauto_sb%3D1_sb3%3D2_nc%3D1_nco%3Dauto"
                            "_amp%3D5_rel1%3D6_rel2%3Dauto_imp%3D8_impp%3D9_impo%3Dauto"),
             "the `@scope` page's CSSOM or cascade answers differ from Chrome 155's: compare the reported `r` "
             "field by field with fixture/scope.h's order");
    fold_row(&sc_tt, &sc_why,
             param_value_is(js, "/api/atscope", "d",
                            "3TT_T_33_T_ok21_SyntaxError_SyntaxError_SyntaxError_SyntaxError_SyntaxError"
                            "_1px2px1px2px3px2px"),
             "the nested declarations rules' CSSOM, insertRule fallback or cascade answers differ from Chrome "
             "155's: compare the reported `d` field by field with fixture/scope.h's order");
    fold_row(&sc_tt, &sc_why, param_value_is(js, "/api/atscope", "w", "TTTTT"),
             "a nested pseudo-class at a descendant, subsequent-sibling or `:has()` combinator refused one candidate "
             "and the walk did not go on to the next (Chrome 155 answers `w` TTTTT): see "
             "lxb_selectors_switch_to_not_found");
    fold_row(&sc_tt, &sc_why,
             param_value_is(js, "/api/atscope", "a",
                            ".a%20%3E%20%26%7C.c%20%26%7C%26%26.d%7C%26%20%2B%20%26%7C%26%20.x%7C%26%7C2%7Ctrue%7CHTML%7C1"),
             "CSS Nesting 1 §4's `&` serialized or matched differently from Chrome 155 (start, three nested and two "
             "top-level selectorText, the root's z-index, matches('&'), and a Document's `&` and `:scope` as its "
             "root element): compare the reported `a` field by field with fixture/scope.h's order");
    fold_row(&sc_tt, &sc_why,
             param_value_is(js, "/api/atscope", "n",
                            "5%7C%26%20%3E%20.c%2F%26%20~%20.s%2C%20%26%20%2B%20.t%2F%26%20.k%7C%3E%20.y%2F.z%20~%20"
                            "%3Ascope%7C%26%20%3E%20.a%7C~%20.b%7C%26%20.a%7C%3E%20.y%7C.z%7C%26%20%3E%20.n%7C%26%20"
                            "%3E%20.a%7C%2B%20.q%7C.p%7C%26%20%3E%20.ins"),
             "a `<relative-selector-list>` (nested and scoped rules, `@scope` start and end, the selectorText setter, "
             "insertRule) parsed or serialized differently from Chrome 155: compare the reported `n` field by field "
             "with fixture/scope.h's order");
    const Probe rows[] = {
        { "css-scope", sc_tt, "/api/atscope", SESS_EXPLORE, sc_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_scope);
