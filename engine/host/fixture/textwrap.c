#include "test_forced_rows.h"

/* The rows of the `textwrap` document (fixture/textwrap.h): each list's values, a case after another. */
static void probes_textwrap(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *path, *v; } WANT[] = {
        { "textwrap-lines", "/api/textwrap/lines",
          "0%200%200%200%201%201%201%201%201%202%202%202%202%202%203%203%203%203%203%2C0%200%200%200%200%201%201%20"
          "1%201%201%201%202%202%202%202%202%202%203%203~0%200%200%200%201%201%201%201%201%202%202%202%202%2C0%200%"
          "200%200%200%201%201%201%201%201%201%202%202~0%200%200%200%201%201%201%201%2C0%200%200%200%200%201%201%20"
          "1~0%200%201%201%2C0%200%201%201~0%201%201%2C0%200%201~0%200%200%200%200%201%201%201%201%201%201%202%202%"
          "202%202%202%202%203%203%203%203%203%204%204%204%204%204%204%205%205%205%205%205%206%206%206%206%206%2C0%"
          "200%200%200%200%201%201%201%201%201%201%202%202%202%202%202%202%203%203%203%203%203%204%204%204%204%204%"
          "204%205%205%205%205%205%206%206%206%206%206~0%200%200%201%201%201%201%201%201%202%202%202%202%202%203%20"
          "3%203%203%203%2C0%200%200%201%201%201%201%201%201%202%202%202%202%202%203%203%203%203%203~0%200%200%200%"
          "201%201%201%201%201%202%202%202%202%202%203%203%203%203%203%2C0%200%200%200%200%201%201%201%201%201%201%"
          "202%202%202%202%202%202%203%203~0%200%200%200%201%201%201%201%201%202%202%202%202%203%203%203%203%203%20"
          "4%204%204%204%204%204%205%205%2C0%200%200%200%200%201%201%201%201%201%201%202%202%203%203%203%203%203%20"
          "4%204%204%204%204%204%205%205~0%200%200%200%201%201%201%201%201%202%202%202%202%2C0%201%201%201%201%202%"
          "202%202%202%202%202%203%203~0%200%200%200%201%201%201%201%202%202%202%202%202%2C0%200%200%200%201%201%20"
          "1%201%202%202%202%202%202~0%200%200%201%202%202%202%2C0%200%200%201%202%202%202~0%200%200%201%202%202%20"
          "2%2C0%200%200%201%202%202%202~0%200%200%200%200%200%200%200%200%200%201%201%201%201%201%201%201%2C0%200%"
          "200%200%200%200%200%200%200%200%201%201%201%201%201%201%201~0%200%200%200%200%200%200%200%200%200%201%20"
          "1%201%201%201%201%201%201%201%202%202%202%202%202%202%202%202%202%202%2C0%200%200%200%200%200%200%200%20"
          "0%200%200%200%201%201%201%201%201%201%201%201%201%201%201%201%202%202%202%202%202~0%200%200%200%200%201%"
          "201%201%201%201%201%202%202%202%202%202%2C0%200%200%200%200%201%201%201%201%201%201%202%202%202%202%202~"
          "0%200%200%200%200%201%201%201%201%201%202%202%202%202%202%2C0%200%200%200%200%200%201%201%201%201%201%20"
          "2%202%202%202~0%200%200%200%201%201%201%201%201%202%202%202%202%203%203%203%203%203%204%204%204%2C0%200%"
          "200%200%200%201%201%201%201%201%201%202%202%203%203%203%203%203%204%204%204~0%200%201%201%202%202%203%20"
          "3%203%204%204%205%205%206%206%2C0%200%201%201%202%202%203%203%203%204%204%205%205%206%206~0%200%201%201%"
          "202%202%203%203%203%204%204%205%205%206%206%207%207%207%2C0%200%201%201%202%202%203%203%203%204%204%205%"
          "205%206%206%207%207%207~0%200%200%200%200%201%201%201%201%201%201%202%202%202%202%202%202%203%203%2C0%20"
          "0%200%200%200%201%201%201%201%201%201%202%202%202%202%202%202%203%203~0%200%200%200%201%201%201%201%201%"
          "202%202%202%202%202%203%203%203%203%203%2C0%200%200%200%200%201%201%201%201%201%201%202%202%202%202%202%"
          "202%203%203~0%200%200%200%200%201%201%201%201%201%201%202%202%2C0%200%200%200%200%201%201%201%201%201%20"
          "1%202%202~0%200%200%200%201%201%201%201%201%202%202%202%202%2C0%200%200%200%200%201%201%201%201%201%201%"
          "202%202~0%200%200%200%201%201%201%201%201%202%202%202%202%2C0%200%200%200%200%201%201%201%201%201%201%20"
          "2%202~0%200%200%200%201%201%201%201%201%202%202%202%202%202%2C0%200%200%200%200%201%201%201%201%201%201%"
          "202%202%202~0%200%200%200%200%201%201%201%201%201%202%202%202%202%2C0%200%200%200%200%201%201%201%201%20"
          "1%202%202%202%202~0%200%200%200%201%201%201%201%202%202%202%202%202%2C0%200%200%200%201%201%201%201%201%"
          "202%202%202%202~0%200%200%201%201%2C0%200%200%201%201~0%200%200%200%200%201%201%201%201%202%202%202%202%"
          "2C0%200%200%200%200%201%201%201%201%201%201%202%202~0%200%200%200%201%201%201%201%202%202%202%202%202%2C"
          "0%200%200%200%200%201%201%201%201%201%201%202%202~0%200%200%200%200%201%201%201%201%202%202%202%202%2C0%"
          "200%200%200%200%201%201%201%201%201%201%202%202~0%200%200%200%201%201%201%201%201%202%202%202%202%202%20"
          "3%203%203%203%203%2C0%200%200%200%200%201%201%201%201%201%201%202%202%202%202%202%202%203%203~0%201%201%"
          "201%201%202%202%202%202%202%203%203%203%203%204%204%204%204%205%205%205%205%205%206%206%206%206%2C0%201%"
          "201%201%201%201%202%202%202%202%202%202%203%203%204%204%204%204%204%205%205%205%205%205%205%206%206~0%20"
          "0%200%200%201%201%201%201%202%202%202%202%203%203%203%203%203%2C0%200%200%200%201%201%201%201%201%202%20"
          "2%202%202%203%203%203%203~0%200%200%200%200%201%201%201%201%201%202%202%202%202%2C0%200%200%200%200%200%"
          "201%201%201%201%201%201%202%202~0%200%200%200%201%201%201%201%201%202%202%202%202%2C0%200%200%200%200%20"
          "1%201%201%201%201%201%202%202~0%200%200%200%201%201%201%201%201%202%202%202%202%2C0%200%200%200%200%201%"
          "201%201%201%201%201%202%202~0%200%201%201%202%202%2C0%200%201%201%201%202~0%200%200%201%201%201%2C0%200%"
          "200%200%201%201~0%200%201%201%201%202%202%202%2C0%200%200%201%201%201%202%202" },
        { "textwrap-values", "/api/textwrap/values",
          "white-space%3A%20normal%3B%20normal%20collapse%20wrap%20wrap%20auto~white-space%3A%20pre%3B%20pre%20pres"
          "erve%20nowrap%20nowrap%20auto~white-space%3A%20nowrap%3B%20nowrap%20collapse%20nowrap%20nowrap%20auto~wh"
          "ite-space%3A%20pre-wrap%3B%20pre-wrap%20preserve%20wrap%20wrap%20auto~white-space%3A%20pre-line%3B%20pre"
          "-line%20preserve-breaks%20wrap%20wrap%20auto~white-space%3A%20break-spaces%3B%20break-spaces%20break-spa"
          "ces%20wrap%20wrap%20auto~white-space%3A%20normal%3B%20normal%20collapse%20wrap%20wrap%20auto~white-space"
          "%3A%20normal%3B%20normal%20collapse%20wrap%20wrap%20auto~white-space%3A%20pre-wrap%3B%20pre-wrap%20prese"
          "rve%20wrap%20wrap%20auto~white-space%3A%20pre-line%3B%20pre-line%20preserve-breaks%20wrap%20wrap%20auto~"
          "%20normal%20collapse%20wrap%20wrap%20auto~white-space%3A%20pre%3B%20pre%20preserve%20nowrap%20nowrap%20a"
          "uto~white-space%3A%20preserve-breaks%20nowrap%3B%20preserve-breaks%20nowrap%20preserve-breaks%20nowrap%2"
          "0nowrap%20auto~white-space%3A%20break-spaces%20nowrap%3B%20break-spaces%20nowrap%20break-spaces%20nowrap"
          "%20nowrap%20auto~white-space%3A%20nowrap%3B%20nowrap%20collapse%20nowrap%20nowrap%20auto~%20normal%20col"
          "lapse%20wrap%20wrap%20auto~%20normal%20collapse%20wrap%20wrap%20auto~white-space%3A%20inherit%3B%20norma"
          "l%20collapse%20wrap%20wrap%20auto~%20normal%20collapse%20wrap%20wrap%20auto~text-wrap%3A%20wrap%3B%20nor"
          "mal%20collapse%20wrap%20wrap%20auto~text-wrap%3A%20nowrap%3B%20nowrap%20collapse%20nowrap%20nowrap%20aut"
          "o~text-wrap%3A%20balance%3B%20normal%20collapse%20balance%20wrap%20balance~text-wrap%3A%20pretty%3B%20no"
          "rmal%20collapse%20pretty%20wrap%20pretty~text-wrap%3A%20stable%3B%20normal%20collapse%20stable%20wrap%20"
          "stable~text-wrap%3A%20wrap%3B%20normal%20collapse%20wrap%20wrap%20auto~text-wrap%3A%20nowrap%20balance%3"
          "B%20nowrap%20collapse%20nowrap%20balance%20nowrap%20balance~text-wrap%3A%20nowrap%3B%20nowrap%20collapse"
          "%20nowrap%20nowrap%20auto~%20normal%20collapse%20wrap%20wrap%20auto~%20normal%20collapse%20wrap%20wrap%2"
          "0auto~text-wrap%3A%20inherit%3B%20normal%20collapse%20wrap%20wrap%20auto~%20normal%20collapse%20wrap%20w"
          "rap%20auto~white-space-collapse%3A%20preserve-breaks%3B%20pre-line%20preserve-breaks%20wrap%20wrap%20aut"
          "o~%20normal%20collapse%20wrap%20wrap%20auto~%20normal%20collapse%20wrap%20wrap%20auto~text-wrap%3A%20pre"
          "tty%3B%20normal%20collapse%20pretty%20wrap%20pretty~white-space%3A%20normal%3B%20text-wrap-style%3A%20ba"
          "lance%3B%20normal%20collapse%20balance%20wrap%20balance~text-wrap%3A%20nowrap%20balance%3B%20white-space"
          "-collapse%3A%20collapse%3B%20nowrap%20collapse%20nowrap%20balance%20nowrap%20balance~white-space%3A%20pr"
          "e%3B%20pre%20preserve%20nowrap%20nowrap%20auto~white-space%3A%20pre%3B%20text-wrap-style%3A%20balance%3B"
          "%20pre%20preserve%20nowrap%20balance%20nowrap%20balance~white-space%3A%20inherit%3B%20normal%20collapse%"
          "20wrap%20wrap%20auto~white-space-collapse%3A%20inherit%3B%20text-wrap-mode%3A%20nowrap%3B%20nowrap%20col"
          "lapse%20nowrap%20nowrap%20auto" },
        { "textwrap-tags", "/api/textwrap/tags",
          "break-spaces%20nowrap%20break-spaces%20nowrap%20pretty%20nowrap%20pretty~pre%20preserve%20nowrap%20prett"
          "y%20nowrap%20pretty~pre-wrap%20preserve%20pretty%20wrap%20pretty~nowrap%20collapse%20nowrap%20pretty%20n"
          "owrap%20pretty~pre-wrap%20preserve%20pretty%20wrap%20pretty~pre%20preserve%20nowrap%20pretty%20nowrap%20"
          "pretty~break-spaces%20nowrap%20break-spaces%20nowrap%20pretty%20nowrap%20pretty~pre%20preserve%20nowrap%"
          "20pretty%20nowrap%20pretty~pre%20preserve%20nowrap%20pretty%20nowrap%20pretty~break-spaces%20nowrap%20br"
          "eak-spaces%20nowrap%20pretty%20nowrap%20pretty~pre%20preserve%20nowrap%20pretty%20nowrap%20pretty~nowrap"
          "%20collapse%20nowrap%20pretty%20nowrap%20pretty~nowrap%20collapse%20nowrap%20pretty%20nowrap%20pretty~br"
          "eak-spaces%20nowrap%20break-spaces%20nowrap%20pretty%20nowrap%20pretty~nowrap%20collapse%20nowrap%20pret"
          "ty%20nowrap%20pretty~break-spaces%20nowrap%20break-spaces%20nowrap%20pretty%20nowrap%20pretty~break-spac"
          "es%20nowrap%20break-spaces%20nowrap%20pretty%20nowrap%20pretty~pre%20preserve%20nowrap%20pretty%20nowrap"
          "%20pretty" },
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

TF_ROWS(probes_textwrap);
