#include "test_forced_rows.h"

/* The rows of the `parsermerge` document (fixture/parsermerge.h): HTML §13.2.6.1 flush pending text's merge into
   a Text node, each against Chrome 155's answer. */
static void probes_parsermerge(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *param, *want, *why; } R[] = {
        { "parsermerge-write-flush", "w1", "AA",
          "a document.write()'s text was not in the tree when the write returned: HTML §13.2.5's text states emit "
          "each character they consume, so the tokenizer holds none at the end of the written input" },
        { "parsermerge-write-same", "same", "1", "the second document.write()'s text made a second Text node" },
        { "parsermerge-write-data", "data", "AABB", "the two document.write() texts are not one node's data" },
        { "parsermerge-write-record", "cd", "1",
          "DOM §4.10 replace data step 4: the parser's merge into a Text node queued no characterData record" },
        { "parsermerge-write-old", "old", "AA", "the merge's characterData record does not carry the old data" },
        { "parsermerge-script-nodes", "cn", "3", "the parser's `C` did not join the Text node the script appended" },
        { "parsermerge-script-same", "cs", "1", "the script's Text node is not the element's last child" },
        { "parsermerge-script-data", "cdata", "BC", "the script's Text node did not take the parser's `C`" },
        { "parsermerge-script-record", "ccd", "1",
          "DOM §4.10 replace data step 4: merging `C` into the script's Text node queued no characterData record" },
        { "parsermerge-script-old", "cold", "B", "the merge's characterData record does not carry `B`" },
    };
    int i;

    for (i = 0; i < (int)COUNTOF(R); i++) {
        const char *why = NULL; int tt = 1;
        fold_row(&tt, &why, !!strstr(js, "\"/api/parsermerge\""),
                 "NOT REACHED: there is no /api/parsermerge record, so the animation frame callback never ran or "
                 "the document aborted before it");
        fold_row(&tt, &why, param_value_is(js, "/api/parsermerge", R[i].param, R[i].want), R[i].why);
        const Probe row[] = { { R[i].row, tt, "/api/parsermerge", SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }
}

TF_ROWS(probes_parsermerge);
