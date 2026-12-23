#include "test_forced_rows.h"

/* The rows of the `flowhints` document (fixture/flowhints.h): each list's values, a case after another. */
static void probes_flowhints(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *path, *v; } WANT[] = {
        { "flowhints-f1", "/api/hint/f1",
          "-webkit-center%7Cblock~-webkit-center~-webkit-center~-webkit-left~-webkit-right~justify~start~-webkit-ce"
          "nter~-webkit-center~right~rgb(255%2C%200%2C%200)~rgb(130%2C%20130%2C%20130)~rgb(18%2C%2052%2C%2086)~Verd"
          "ana%2C%20Geneva~%22Times%20New%20Roman%22~10px~13px~16px~18px~24px~32px~48px~48px~10px~18px~13px~10px~48"
          "px~18px~18px~16px~16px~8px%7C0px%7C8px%7C0px%7C1px%7C1px%7C1px%7C1px%7Cinset%7Cinset%7Cinset%7Cinset%7Cr"
          "gb(128%2C%20128%2C%20128)%7Crgb(128%2C%20128%2C%20128)%7Crgb(128%2C%20128%2C%20128)%7Chidden%7C0px~8px%7"
          "C298px%7C8px%7C0px%7C100px~8px%7C0px%7C8px%7C298px~8px%7C149px%7C8px%7C149px~0px~solid%7Csolid%7Csolid%7"
          "Csolid%7Crgb(128%2C%20128%2C%20128)%7Crgb(128%2C%20128%2C%20128)%7C1px%7C1px%7C1px%7C1px%7Crgb(128%2C%20"
          "128%2C%20128)" },
        { "flowhints-f2", "/api/hint/f2",
          "solid%7Csolid%7Csolid%7Csolid%7Crgb(255%2C%200%2C%200)%7Crgb(255%2C%200%2C%200)%7C1px%7C1px%7C1px%7C1px%"
          "7Crgb(128%2C%20128%2C%20128)%7Crgb(255%2C%200%2C%200)~1px%7C1px%7C0px%7C1px%7C0px~1px%7C1px%7C0px%7C1px%"
          "7C0px~1px%7C1px%7C1px%7C1px%7C8px~1px%7C1px%7C1px%7C1px%7C3px~1px%7C1px%7C0px%7C1px%7C0px~1px%7C1px%7C1p"
          "x%7C1px%7C4px~both~both~left~right~none~pre-wrap~pre%7C400px~pre~pre-wrap~nowrap~rgb(0%2C%20255%2C%200)%"
          "7C50px%7C30px%7C4px%7C3px%7C4px%7C3px~square~center~right~center~center~center~left~-webkit-right~-webki"
          "t-left~justify~center~center~center~start~start~8px%7C149px%7C8px%7C149px~rgb(255%2C%200%2C%200)%7Crgb(2"
          "55%2C%200%2C%200)%7C1px%7C1px%7C1px%7C1px%7C1px%7Crgb(255%2C%200%2C%200)~solid%7Csolid%7Csolid%7Csolid%7"
          "Crgb(128%2C%20128%2C%20128)%7Crgb(128%2C%20128%2C%20128)%7C1px%7C1px%7C1px%7C1px%7C1px%7Crgba(0%2C%200%2"
          "C%200%2C%200)~1px%7C1px%7C0px%7C1px%7C0px~1px%7C1px%7C0px%7C1px%7C0px" },
        { "flowhints-f3", "/api/hint/f3",
          "1px%7C1px%7C1px%7C1px%7C48px~1px%7C1px%7C1px%7C1px%7C0px~398px~none~none~none~16px~%22Times%20New%20Roma"
          "n%22~13px~%22Comic%20Sans%20MS%22~serif~%22Times%20New%20Roman%22~rgb(15%2C%200%2C%200)~pre-wrap~pre-wra"
          "p~pre-wrap~nowrap~rgba(0%2C%200%2C%200%2C%200)%7C400px~200px~disc~upper-roman~decimal~center~start~start"
          "~center~center~start~end~left~start~%22Times%20New%20Roman%22~%22Times%20New%20Roman%22~0px%7C0px~3px~0p"
          "x%7C0px" },
        { "flowhints-place", "/api/hint/place",
          "150~30~300~280~160~300~0~0~0~150~50~0~150~0~150~0~150~153~150~175~151~170" },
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

TF_ROWS(probes_flowhints);
