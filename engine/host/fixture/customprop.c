#include "test_forced_rows.h"

/* The rows of the `customprop` document (fixture/customprop.h), one a statement of the page's. */
static void probes_customprop(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "scope", "1~2%7C7~7%7C~x%7C5%7C5%7C5%7C5%7C%7C5%7C1~2%7Crgb(0%2C%200%2C%20255)%7C14px~400%2014px%2F20px%20"
          "serif%7C20px~2em" },
        { "cycle", "~~3%7C1~1%7C~%7C%7C~%7C%7C3px~20px%7C2em~40px%7C32px~32px%7C3px~" },
        { "text", "~~x%20%20y~%7C1%2F**%2Fpx~1%2F**%2F1~-var(--a)~a%2F**%2Fb~1~x%2F**%2F1%7C~2%7C~a%20%20b%2F**%2Fx"
          "~a%2Cb%7C%22x%22y~%22x%22%22x%22%7C%7Bx%3Ay%7D%7C3~3%7C3%2F**%2F-1~3%2F**%2F%25~3%2F**%2F%2B1~.%"
          "2F**%2F3~3%2F3%7Ca%2F**%2F(x)~a%23fff~a%2F**%2F--%3E~url(x)a%7C%23q%2F**%2F--x~5px%2F**%2F-x%7C2"
          "00px~4px%7C2px~1px" },
        { "typed", "96px~40px%7C41px~3px%7C9px~9px%7C3px~3px%7C9px~37.7953px%7C5.33333px~3px%7C2px~0px%7C-1px~16px%7"
          "C9px~3px%7C20px~3px%7C40px%7Crgb(0%2C%200%2C%20255)%7Crgb(255%2C%20255%2C%20255)%7Ccurrentcolor%"
          "7Crgba(1%2C%202%2C%203%2C%200.5)%7Crgb(0%2C%20255%2C%200)%7Ccolor(srgb%201%200%200)%7Crgb(255%2C"
          "%200%2C%200)%7C1.5~7~5%25~calc(5%25%20%2B%2020px)%7C0.333333~8~3%25~40px%7C1~1%7C1000~5%7C180deg"
          "~0.5s~1dppx%7C57.2958deg~1.001s~2dppx%7C20px%2C%2040px~20px%2040px~small~Foo%7Cbig~big%7C20px~bi"
          "g%7Ctranslate(20px%2C%202%25)%20rotate(180deg)~scale(2)%7Curl(%22https%3A%2F%2Fx.test%2Fb%22)~ur"
          "l(%22https%3A%2F%2Fx.test%2Fc%22)%7Cq~2%7C%7C~y" },
        { "env", "0px~0px~1~q~q%7C5px~10px%7C7px%7C3px%7C7px%7C7px%7C8px%7C3px%7C0px~4px" },
        { "font", "italic%20700%2012px%20%2F%2030px%20Georgia%2C%20serif%7C12px%20x%7Csmall-caps%2012px%20x%7C%7C%7"
          "Ccondensed%2012px%20x%7C%7C40px%20%22Times%20New%20Roman%22%7C%7C%7C12px%20%2F%2024px%20x%7C450%"
          "2012px%20x%7Coblique%2010deg%2012px%20x%7C12px%20x%7C20px%20%22Times%20New%20Roman%22%7C" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "cpp-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/cpp/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "a custom property's computed value is not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/cpp/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_customprop);
