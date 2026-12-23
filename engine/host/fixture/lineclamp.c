#include "test_forced_rows.h"

/* The rows of the `lineclamp` document (fixture/lineclamp.h): each list's values, a case after another. */
static void probes_lineclamp(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *path, *v; } WANT[] = {
        { "lineclamp-clamp", "/api/clamp/clamp",
          "56%2040%4016~56%2040%4016~56%2040%4016%200%4072~56%2040%4016~56%2040%4016%2040%4016~58%2058%400%2040%401"
          "7~56%2040%4016%2040%4016~100%20100%400~30%2030%400~30%2030%400~70%2070%400~30%2030%400~72%2020%4016%2020"
          "%4052%2020%4088~88%2020%4016%2020%4052~60%2060%400~20~40%209%4040~40%209%4040~40%200%4049~40~40~40~80~40"
          "~40~40~40~200~60~56%2040%4016%2020%4016%2020%4036%2020%4056~40~52%2052%400~60%2020%400~40~54~30~20~60~40" },
        { "lineclamp-items", "/api/clamp/items",
          "17.796875%2C0%20265.296875x20%20292%2C0%208x20%20283.09375%2C0%208.90625x20~140%2C20%2020x20%20130%2C40%"
          "2040x20~280%2C0%2020x60%20130%2C0%2040x60%200%2C0%2020x60~0%2C0%20100x90%20100%2C0%20100x90~0%2C0%20213."
          "5625x20%20213.5625%2C0%20150x20~100%2C0%2017.796875x60~0%2C0%2075.640625x20%2075.640625%2C0%2075.640625x"
          "20%20151.28125%2C0%2068.453125x20~0%2C0%2031.546875x40%2031.546875%2C0%200x40%2031.546875%2C0%2068.45312"
          "5x40~0%2C30%2017.796875x20%2017.796875%2C30%208.90625x20~0%2C0%2017.796875x20%2017.796875%2C0%208.90625x"
          "20" },
        { "lineclamp-values", "/api/clamp/values",
          "-webkit-box%20none%20horizontal%20normal%20stretch%20start%200%201%20clip~-webkit-inline-box%20none%20ho"
          "rizontal%20normal%20stretch%20start%200%201%20clip~flow-root%202%20vertical%20normal%20stretch%20start%2"
          "00%201%20clip~flow-root%203%20vertical%20normal%20stretch%20start%200%201%20clip~block%20none%20horizont"
          "al%20normal%20stretch%20start%20-1.5%201%20clip~block%204%20horizontal%20reverse%20baseline%20justify%20"
          "2%203%20clip~block%20none%20horizontal%20normal%20stretch%20start%200%201%20%22%E2%86%92a%22~block%20non"
          "e%20horizontal%20normal%20stretch%20start%20-2%201%20ellipsis~block%20none%20horizontal%20normal%20stret"
          "ch%20start%200%201%20clip~block%20none%20horizontal%20normal%20stretch%20start%200%201%20clip" },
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

TF_ROWS(probes_lineclamp);
