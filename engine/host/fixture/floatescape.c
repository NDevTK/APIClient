#include "test_forced_rows.h"

/* The rows of the `floatescape` document (fixture/floatescape.h): each box's border box and offset in the
   viewport, WxH@X_Y; Chrome for Testing 155.0.8059.84 gives every value they expect. */
static void probes_floatescape(const char *js, Probe *tab, int *n) {
    static const struct { const char *key, *want, *why; } ROWS[] = {
        { "f1", "50x10@8_20", "CSS 2.2 §9.5.1: a float before a paragraph is not at the body's collapsed top edge" },
        { "p1", "1264x10@8_20", "CSS 2.2 §8.3.1: the paragraph's margin does not collapse through the body's" },
        { "f2", "50x10@8_111", "CSS 2.2 §9.5.1: a float is not at the top edge two escaping blocks resolve" },
        { "w2", "1264x10@8_111", "CSS 2.2 §8.3.1: a block's top border edge is not its first child's" },
        { "h2", "1264x10@8_111", "CSS 2.2 §8.3.1: a heading's margin does not escape through two blocks" },
        { "f3", "40x10@1232_154", "CSS 2.2 §9.5.1: a right grid float is not at its block's collapsed top edge" },
        { "h3", "1264x10@8_154", "CSS 2.2 §8.3.1: the larger of two adjoining margins is not the one kept" },
        { "f6", "40x10@8_212", "CSS 2.2 §9.5.1: a float is not at the top an anonymous block box's lines resolve" },
        { "w6", "1264x24@8_212", "CSS 2.2 §8.3.1: an empty block's margin does not collapse through" },
        { "p6", "1264x10@8_226", "CSS 2.2 §9.4.1: a paragraph does not follow the anonymous block box" },
        { "f7", "40x10@8_275", "CSS 2.2 §9.5.1: a float is not at the top a bordered block resolves" },
        { "w7", "1264x15@8_275", "CSS 2.2 §8.3.1: a block's margin does not collapse with its bordered child's" },
        { "p7", "1264x10@8_280", "CSS 2.2 §8.3.1: a top border does not keep a paragraph's margin inside" },
    };
    const char *fe_why = NULL; int fe_tt = !!strstr(js, "\"/api/floatescape\"");
    unsigned i;

    fold_row(&fe_tt, &fe_why, fe_tt,
             "NOT REACHED: there is no /api/floatescape record at all, so the document aborted before its fetch");
    for (i = 0; i < COUNTOF(ROWS); i++)
        fold_row(&fe_tt, &fe_why, param_value_is(js, "/api/floatescape", ROWS[i].key, ROWS[i].want), ROWS[i].why);
    const Probe rows[] = {
        { "float-escape", fe_tt, "/api/floatescape", SESS_EXPLORE, fe_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_floatescape);
