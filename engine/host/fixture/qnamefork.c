#include "test_forced_rows.h"

/* The rows of the `qnamefork` document (fixture/qnamefork.h). */
static void probes_qnamefork(const char *js, Probe *tab, int *n) {
    /* createElementNS over an unknown qualified name reaches each of §1.4's three completions. */
    const char *qn_why = NULL; int qn_tt = 1;
    fold_row(&qn_tt, &qn_why, !!strstr(js, "\"/api/qname\""),
             "NOT REACHED: there is no /api/qname record at all, so createElementNS did not complete over the "
             "unknown name");
    fold_row(&qn_tt, &qn_why, param_value_is(js, "/api/qname", "arm", "element"),
             "the arm in which the name is valid did not create an element");
    fold_row(&qn_tt, &qn_why, param_value_is(js, "/api/qname", "arm", "InvalidCharacterError"),
             "the arm in which the name fails §1.4's productions did not throw InvalidCharacterError");
    fold_row(&qn_tt, &qn_why, param_value_is(js, "/api/qname", "arm", "NamespaceError"),
             "the arm in which the name fails §1.4's namespace steps did not throw NamespaceError");
    /* createElement over the same name reaches step 1's two completions. */
    const char *ln_why = NULL; int ln_tt = 1;
    fold_row(&ln_tt, &ln_why, param_value_is(js, "/api/lname", "arm", "element"),
             "the arm in which the local name is valid did not create an element");
    fold_row(&ln_tt, &ln_why, param_value_is(js, "/api/lname", "arm", "InvalidCharacterError"),
             "the arm in which the local name is not valid did not throw InvalidCharacterError");
    /* toggleAttribute over an unknown name reaches §4.9 step 1's two completions. */
    const char *tg_why = NULL; int tg_tt = 1;
    fold_row(&tg_tt, &tg_why, param_value_is(js, "/api/tgname", "arm", "toggled"),
             "toggleAttribute's arm in which the name is valid did not toggle");
    fold_row(&tg_tt, &tg_why, param_value_is(js, "/api/tgname", "arm", "InvalidCharacterError"),
             "toggleAttribute's arm in which the name is not valid did not throw InvalidCharacterError");
    /* createProcessingInstruction over an unknown target reaches §4.13 step 1's two completions. */
    const char *pi_why = NULL; int pi_tt = 1;
    fold_row(&pi_tt, &pi_why, param_value_is(js, "/api/piname", "arm", "pi"),
             "createProcessingInstruction's arm in which the target is a Name did not create the node");
    fold_row(&pi_tt, &pi_why, param_value_is(js, "/api/piname", "arm", "InvalidCharacterError"),
             "createProcessingInstruction's arm in which the target is not a Name did not throw");
    /* createAttribute reaches §4.5 step 1's two completions and createAttributeNS §1.4's three. */
    const char *ca_why = NULL; int ca_tt = 1;
    fold_row(&ca_tt, &ca_why, param_value_is(js, "/api/caname", "arm", "attr"),
             "createAttribute's arm in which the name is valid did not create an attribute");
    fold_row(&ca_tt, &ca_why, param_value_is(js, "/api/caname", "arm", "InvalidCharacterError"),
             "createAttribute's arm in which the name is not valid did not throw InvalidCharacterError");
    fold_row(&ca_tt, &ca_why, param_value_is(js, "/api/cansname", "arm", "attr"),
             "createAttributeNS's arm in which the name is valid did not create an attribute");
    fold_row(&ca_tt, &ca_why, param_value_is(js, "/api/cansname", "arm", "InvalidCharacterError"),
             "createAttributeNS's InvalidCharacterError arm was not reached");
    fold_row(&ca_tt, &ca_why, param_value_is(js, "/api/cansname", "arm", "NamespaceError"),
             "createAttributeNS's NamespaceError arm was not reached");
    /* setAttribute reaches §4.9 step 1's two completions and setAttributeNS §1.4's three. */
    const char *an_why = NULL; int an_tt = 1;
    fold_row(&an_tt, &an_why, param_value_is(js, "/api/aname", "arm", "set"),
             "setAttribute's arm in which the name is valid did not set the attribute");
    fold_row(&an_tt, &an_why, param_value_is(js, "/api/aname", "arm", "InvalidCharacterError"),
             "setAttribute's arm in which the name is not valid did not throw InvalidCharacterError");
    fold_row(&an_tt, &an_why, param_value_is(js, "/api/nsname", "arm", "set"),
             "setAttributeNS's arm in which the name is valid did not set the attribute");
    fold_row(&an_tt, &an_why, param_value_is(js, "/api/nsname", "arm", "InvalidCharacterError"),
             "setAttributeNS's InvalidCharacterError arm was not reached");
    fold_row(&an_tt, &an_why, param_value_is(js, "/api/nsname", "arm", "NamespaceError"),
             "setAttributeNS's NamespaceError arm was not reached");
    const Probe rows[] = {
        { "unknown-qualified-name-forks", qn_tt, "/api/qname", SESS_EXPLORE, qn_why },
        { "unknown-local-name-forks", ln_tt, "/api/lname", SESS_EXPLORE, ln_why },
        { "unknown-attribute-name-forks", an_tt, "/api/aname", SESS_EXPLORE, an_why },
        { "unknown-attribute-factory-name-forks", ca_tt, "/api/caname", SESS_EXPLORE, ca_why },
        { "unknown-pi-target-forks", pi_tt, "/api/piname", SESS_EXPLORE, pi_why },
        { "unknown-toggle-name-forks", tg_tt, "/api/tgname", SESS_EXPLORE, tg_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_qnamefork);
