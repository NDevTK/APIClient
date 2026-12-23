#include "test_forced_rows.h"

/* The rows of the `keyframeeffect` document (fixture/keyframeeffect.h), one a statement of the page's. */
static void probes_keyframeeffect(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "0", "1%7C1%7Ctrue" },
        { "1", "true%7CKeyframeEffect%7Ctrue%7Cnull%7Creplace" },
        { "2", "%7B%22delay%22%3A1000%2C%22direction%22%3A%22alternate%22%2C%22duration%22%3A2000%2C%22easing%22"
          "%3A%22linear%22%2C%22endDelay%22%3A0%2C%22fill%22%3A%22both%22%2C%22iterationStart%22%3A0%2C%22i"
          "terations%22%3A3%7D" },
        { "3", "%7B%22delay%22%3A1000%2C%22direction%22%3A%22alternate%22%2C%22duration%22%3A2000%2C%22easing%22"
          "%3A%22linear%22%2C%22endDelay%22%3A0%2C%22fill%22%3A%22both%22%2C%22iterationStart%22%3A0%2C%22i"
          "terations%22%3A3%2C%22activeDuration%22%3A6000%2C%22currentIteration%22%3A0%2C%22endTime%22%3A70"
          "00%2C%22localTime%22%3A0%2C%22progress%22%3A0%7D" },
        { "4", "%5B%7B%22offset%22%3Anull%2C%22easing%22%3A%22linear%22%2C%22composite%22%3A%22auto%22%2C%22opac"
          "ity%22%3A%220%22%2C%22computedOffset%22%3A0%7D%2C%7B%22offset%22%3Anull%2C%22easing%22%3A%22line"
          "ar%22%2C%22composite%22%3A%22auto%22%2C%22opacity%22%3A%221%22%2C%22computedOffset%22%3A1%7D%5D" },
        { "5", "%5B%7B%22composite%22%3A%22auto%22%2C%22computedOffset%22%3A0%2C%22easing%22%3A%22linear%22%2C%2"
          "2offset%22%3Anull%2C%22opacity%22%3A%220%22%7D%2C%7B%22composite%22%3A%22auto%22%2C%22computedOf"
          "fset%22%3A1%2C%22easing%22%3A%22linear%22%2C%22marginLeft%22%3A%225px%22%2C%22offset%22%3Anull%2"
          "C%22opacity%22%3A%221%22%7D%5D" },
        { "6", "%5B%7B%22composite%22%3A%22auto%22%2C%22computedOffset%22%3A0%2C%22easing%22%3A%22linear%22%2C%2"
          "2offset%22%3Anull%2C%22opacity%22%3A%220%22%7D%2C%7B%22composite%22%3A%22auto%22%2C%22computedOf"
          "fset%22%3A0.2%2C%22easing%22%3A%22ease%22%2C%22offset%22%3A0.2%2C%22opacity%22%3A%220.5%22%7D%2C"
          "%7B%22composite%22%3A%22auto%22%2C%22computedOffset%22%3A1%2C%22easing%22%3A%22linear%22%2C%22of"
          "fset%22%3Anull%2C%22opacity%22%3A%221%22%7D%5D" },
        { "7", "%5B%7B%22composite%22%3A%22add%22%2C%22computedOffset%22%3A0%2C%22easing%22%3A%22ease%22%2C%22of"
          "fset%22%3A0%2C%22opacity%22%3A%220%22%7D%2C%7B%22composite%22%3A%22auto%22%2C%22computedOffset%2"
          "2%3A0.8%2C%22easing%22%3A%22linear%22%2C%22offset%22%3A0.8%2C%22opacity%22%3A%220.5%22%7D%2C%7B%"
          "22composite%22%3A%22add%22%2C%22computedOffset%22%3A1%2C%22easing%22%3A%22ease%22%2C%22offset%22"
          "%3Anull%2C%22opacity%22%3A%221%22%7D%5D" },
        { "8", "%5B%7B%22--x%22%3A%225px%22%2C%22composite%22%3A%22auto%22%2C%22computedOffset%22%3A0%2C%22easin"
          "g%22%3A%22linear%22%2C%22margin%22%3A%221px%202px%22%2C%22offset%22%3Anull%7D%2C%7B%22composite%"
          "22%3A%22auto%22%2C%22computedOffset%22%3A1%2C%22cssFloat%22%3A%22left%22%2C%22easing%22%3A%22lin"
          "ear%22%2C%22offset%22%3Anull%7D%5D" },
        { "9", "%5B%5D" },
        { "10", "%5B%5D" },
        { "11", "%5B%5D" },
        { "12", "TypeError" },
        { "13", "TypeError" },
        { "14", "TypeError" },
        { "15", "TypeError" },
        { "16", "TypeError" },
        { "17", "%5B%5D" },
        { "18", "%5B%7B%22color%22%3A%22red%22%2C%22composite%22%3A%22auto%22%2C%22computedOffset%22%3A0%2C%22eas"
          "ing%22%3A%22linear%22%2C%22offset%22%3Anull%2C%22opacity%22%3A%220%22%2C%22transform%22%3A%22tra"
          "nslate(3px)%22%2C%22width%22%3A%221em%22%7D%2C%7B%22composite%22%3A%22auto%22%2C%22computedOffse"
          "t%22%3A1%2C%22easing%22%3A%22linear%22%2C%22offset%22%3Anull%7D%5D" },
        { "19", "%7B%22delay%22%3A0%2C%22direction%22%3A%22normal%22%2C%22duration%22%3A%22auto%22%2C%22easing%22"
          "%3A%22linear%22%2C%22endDelay%22%3A0%2C%22fill%22%3A%22auto%22%2C%22iterationStart%22%3A0%2C%22i"
          "terations%22%3A1%7D" },
        { "20", "%7B%22delay%22%3A0%2C%22direction%22%3A%22normal%22%2C%22duration%22%3A100%2C%22easing%22%3A%22l"
          "inear%22%2C%22endDelay%22%3A0%2C%22fill%22%3A%22auto%22%2C%22iterationStart%22%3A0%2C%22iteratio"
          "ns%22%3A1%7D" },
        { "21", "%7B%22delay%22%3A0%2C%22direction%22%3A%22reverse%22%2C%22duration%22%3A%22auto%22%2C%22easing%2"
          "2%3A%22steps(2)%22%2C%22endDelay%22%3A-5%2C%22fill%22%3A%22both%22%2C%22iterationStart%22%3A0%2C"
          "%22iterations%22%3Anull%7D" },
        { "22", "TypeError" },
        { "23", "TypeError" },
        { "24", "TypeError" },
        { "25", "TypeError" },
        { "26", "TypeError" },
        { "27", "TypeError" },
        { "28", "TypeError" },
        { "29", "TypeError" },
        { "30", "zz%7Crunning%7Ctrue%7C%7B%22delay%22%3A-250%2C%22direction%22%3A%22normal%22%2C%22duration%22%3A"
          "1000%2C%22easing%22%3A%22linear%22%2C%22endDelay%22%3A0%2C%22fill%22%3A%22none%22%2C%22iteration"
          "Start%22%3A0%2C%22iterations%22%3A1%2C%22activeDuration%22%3A1000%2C%22currentIteration%22%3A0%2"
          "C%22endTime%22%3A750%2C%22localTime%22%3A0%2C%22progress%22%3A0.25%7D%7C0.25" },
        { "31", "500" },
        { "32", "%5B%7B%22offset%22%3Anull%2C%22easing%22%3A%22linear%22%2C%22composite%22%3A%22auto%22%2C%22widt"
          "h%22%3A%2210px%22%2C%22computedOffset%22%3A0%7D%2C%7B%22offset%22%3Anull%2C%22easing%22%3A%22lin"
          "ear%22%2C%22composite%22%3A%22auto%22%2C%22width%22%3A%2250px%22%2C%22computedOffset%22%3A1%7D%5"
          "D%7C1%7C30px" },
        { "33", "null%7Ctrue%7Cidle" },
        { "34", "true" },
        { "35", "null%7Ctrue" },
        { "36", "rgb(0%2C%200%2C%20255)" },
        { "37", "color%3A%20rgb(0%2C%200%2C%20255)%3B" },
        { "38", "2%7Ctrue%7C%7B%22delay%22%3A0%2C%22direction%22%3A%22normal%22%2C%22duration%22%3A100%2C%22easin"
          "g%22%3A%22linear%22%2C%22endDelay%22%3A0%2C%22fill%22%3A%22forwards%22%2C%22iterationStart%22%3A"
          "0%2C%22iterations%22%3A1%7D" },
        { "39", "null%7C%3A%3Abefore" },
        { "40", "SyntaxError" },
        { "41", "add" },
        { "42", "%5B%22x%22%2C%22zz%22%2C%22-%22%5D%7C2" },
        { "43", "4000" },
        { "44", "9%7C2000%7Ctrue" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "keyframeeffect-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/kfe/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "an animation effect's object does not answer as Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/kfe/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_keyframeeffect);
