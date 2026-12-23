#include "test_forced_rows.h"

/* The rows of the `captionrects` document (fixture/captionrects.h): each list's values, a case after another. */
static void probes_captionrects(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *path, *v; } WANT[] = {
        { "captionrects-rects", "/api/captionrects/rects",
          "1%206%2C6%2C80%2C88%206%2C6%2C80%2C88%206%206%2080%2088%203%203%2080%2088%2080px%2088px%209%2C11%2C74%2C"
          "26%202%2015%2C53%2C62%2C32%2044~1%206%2C6%2C80%2C88%206%2C6%2C80%2C88%206%206%2080%2088%203%203%2080%208"
          "8%2080px%2088px%209%2C61%2C74%2C26%2052%2015%2C15%2C62%2C32%206~1%206%2C6%2C80%2C50%206%2C6%2C80%2C50%20"
          "6%206%2080%2050%203%203%2080%2050%2080px%2050px%2015%2C15%2C62%2C32%206~1%200%2C0%2C22%2C70%200%2C0%2C22"
          "%2C70%200%200%2022%2070%203%203%2022%2070%2022px%2070px%203%2C5%2C16%2C26%202%205%2C43%2C12%2C22%2040~1%"
          "206%2C6%2C80%2C126%206%2C6%2C80%2C126%206%206%2080%20126%203%203%2080%20126%2080px%20126px%209%2C11%2C74"
          "%2C26%202%209%2C49%2C74%2C26%2040%2015%2C91%2C62%2C32%2082~1%206%2C9%2C80%2C88%206%2C9%2C80%2C88%206%209"
          "%2080%2088%203%203%2080%2088%2080px%2088px%209%2C14%2C74%2C26%202%2015%2C56%2C62%2C32%2044~1%20-34%2C-38"
          "%2C160%2C176%20-34%2C-38%2C160%2C176%206%206%2080%2088%203%203%2080%2088%2080px%2088px%20-28%2C-28%2C148"
          "%2C52%202%20-16%2C56%2C124%2C64%2044~1%206%2C6%2C200%2C70%206%2C6%2C200%2C70%206%206%20200%2070%203%203%"
          "20200%2070%20200px%2070px%206%2C6%2C200%2C20%20-3%2015%2C35%2C182%2C32%2026~1%206%2C6%2C30%2C78%206%2C6%"
          "2C30%2C78%206%206%2030%2078%203%203%2030%2078%2030px%2078px%209%2C11%2C24%2C26%202%2015%2C53%2C12%2C22%2"
          "044~1%206%2C6%2C22%2C52%206%2C6%2C22%2C52%206%206%2022%2052%203%203%2022%2052%2022px%2052px%209%2C11%2C1"
          "6%2C26%202" },
    };

    for (size_t i = 0; i < COUNTOF(WANT); i++) {
        const char *why = NULL;
        int tt = 1;

        fold_row(&tt, &why, param_value_only_undriven(js, WANT[i].path, "v", WANT[i].v),
                 "NOT REACHED, or a case's values are not Chrome's");
        const Probe rows[] = { { WANT[i].row, tt, WANT[i].path, SESS_EXPLORE, why } };
        probes_append(tab, n, rows, (int)COUNTOF(rows));
    }
}

TF_ROWS(probes_captionrects);
