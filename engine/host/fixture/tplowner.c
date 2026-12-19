#include "test_forced_rows.h"

/* The rows of the `tplowner` document (fixture/tplowner.h). template-owner-inert: a created and a parsed template's
   contents name one inert document, not the page, with no browsing context and no document element, and a
   template of a document with no browsing context has an owner of its own (HTML §4.12.3). template-owner-no-fetch:
   the `<img>` in the parsed template's contents was never fetched. template-owner-tree: a parsed template's
   element, Text, comment and nested template contents name its owner (HTML §13.2.6.1). template-owner-adopt:
   importNode, cloneNode, adoptNode and innerHTML leave every node in the document its operation names. */
static void probes_tplowner(const char *js, Probe *tab, int *n) {
    static const char *const tree_keys[] = { "t", "m", "q", "i" }, *const adopt_keys[] = { "i", "l", "j", "h", "g" };
    const char *why = NULL, *fwhy = NULL, *rwhy = NULL, *awhy = NULL;
    int tt = 1, ft = 1, rt = 1, at = 1;
    size_t k;

    fold_row(&tt, &why, param_value_count(js, "/api/to-owner", "c") > 0,
             "NOT REACHED: no /api/to-owner record, so the page did not report its templates' owners");
    fold_row(&tt, &why, param_value_is(js, "/api/to-owner", "c", "1") && param_value_is(js, "/api/to-owner", "p", "1"),
             "HTML §4.12.3 establish the template contents step 1: a template's contents name the page, not its "
             "appropriate template contents owner document");
    fold_row(&tt, &why, param_value_is(js, "/api/to-owner", "s", "1") && param_value_is(js, "/api/to-owner", "b", "1"),
             "a created and a parsed template of one document do not share its associated inert template document");
    fold_row(&tt, &why, param_value_is(js, "/api/to-owner", "v", "1") && param_value_is(js, "/api/to-owner", "e", "1"),
             "the template contents owner has a browsing context or a document element; §4.12.3 creates it empty "
             "with a null browsing context");
    fold_row(&tt, &why, param_value_is(js, "/api/to-owner", "n", "1"),
             "a template of a document with no browsing context shares the page's owner or names its own document");
    fold_row(&ft, &fwhy, param_value_count(js, "/api/to-owner", "c") > 0,
             "NOT REACHED: no /api/to-owner record, so the page's script did not run after the template");
    fold_row(&ft, &fwhy, strstr(js, "\"url\":\"/api/to-inert-img\"") == NULL,
             "the `<img>` in a template's contents was fetched: its node document has a browsing context");
    fold_row(&rt, &rwhy, param_value_count(js, "/api/to-tree", "t") > 0,
             "NOT REACHED: no /api/to-tree record, so the page did not report its parsed template's children");
    for (k = 0; k < COUNTOF(tree_keys); k++)
        fold_row(&rt, &rwhy, param_value_is(js, "/api/to-tree", tree_keys[k], "1"),
                 "HTML §13.2.6.1: a node parsed into a template's contents is not in its target parent's node "
                 "document (t: Text, m: comment, q: a nested template, i: the owner's own template)");
    fold_row(&at, &awhy, param_value_count(js, "/api/to-adopt", "i") > 0,
             "NOT REACHED: no /api/to-adopt record, so the page did not report its moves");
    for (k = 0; k < COUNTOF(adopt_keys); k++)
        fold_row(&at, &awhy, param_value_is(js, "/api/to-adopt", adopt_keys[k], "1"),
                 "a node is not in the document its operation names (i: importNode, l: a clone's contents, "
                 "j: a template adopted into another document, h: innerHTML on it, g: adoptNode of contents)");
    const Probe rows[] = {
        { "template-owner-inert", tt, "toParsed", SESS_EXPLORE, why },
        { "template-owner-no-fetch", ft, "toParsed", SESS_EXPLORE, fwhy },
        { "template-owner-tree", rt, "toParsed", SESS_EXPLORE, rwhy },
        { "template-owner-adopt", at, "toParsed", SESS_EXPLORE, awhy },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_tplowner);
