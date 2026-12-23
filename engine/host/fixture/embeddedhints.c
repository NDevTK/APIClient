#include "test_forced_rows.h"

/* The rows of the `embeddedhints` document (fixture/embeddedhints.h): each list's values, a case after another. */
static void probes_embeddedhints(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *path, *v; } WANT[] = {
        { "embeddedhints-e1", "/api/hint/e1",
          "left%7Ctop~left%7Ctop~left%7Ctop~left%7Ctop~right%7Ctop~right%7Ctop~right%7Ctop~right%7Ctop~none%7Ctop~n"
          "one%7Ctop~none%7Ctop~none%7Ctop~none%7Cbaseline~none%7Cbaseline~none%7Cbaseline~none%7Cbaseline~none%7Cb"
          "aseline~none%7Cbaseline~none%7Cbaseline~none%7Cbaseline~none%7Ctext-top~none%7Ctext-top~none%7Ctext-top~"
          "none%7Ctext-top~none%7Cmiddle~none%7Cmiddle~none%7Cmiddle~none%7Cmiddle~none%7Cmiddle~none%7Cmiddle~none"
          "%7Cmiddle~none%7Cmiddle~none%7Cbottom~none%7Cbottom~none%7Cbottom~none%7Cbottom~left%7C5px%7C4px%7C5px%7"
          "C4px%7C3px%7C3px%7C3px%7C3px%7Csolid%7Csolid%7Csolid%7Csolid~none%7C0px%7C4px%7C0px%7C4px~20px%7C4px%7C2"
          "0px%7C4px~3px%7C3px%7C3px%7C3px%7Csolid%7Csolid%7Csolid%7Csolid%7Crgb(18%2C%2052%2C%2086)%7Crgb(18%2C%20"
          "52%2C%2086)~0px%7C0px%7C0px%7C0px%7Csolid%7Csolid%7Csolid%7Csolid~2px%7C2px%7C2px%7C2px%7Csolid%7Csolid%"
          "7Csolid%7Csolid%7C0px%7C3px%7C0px%7C3px~0px%7C4px%7C0px%7C4px%7C0px%7C0px%7C0px%7C0px%7Cnone%7Cnone%7Cno"
          "ne%7Cnone" },
        { "embeddedhints-e2", "/api/hint/e2",
          "0px%7C0px%7C0px%7C0px~auto%2040%20%2F%2020%7C40px%7C20px~auto%2040%20%2F%2020~auto%2040%20%2F%2020~auto%"
          "2040%20%2F%2020%7C40px%7C20px~auto~none~left~0px%7C0px%7C0px%7C0px%7Csolid%7Csolid%7Csolid%7Csolid~3px%7"
          "C3px%7C3px%7C3px~0px%7C0px%7C0px%7C0px~0px%7C0px%7C0px%7C0px%7Csolid%7Csolid%7Csolid%7Csolid~none%7C0px%"
          "7C0px%7C0px%7C0px%7C0px%7C0px%7C0px%7C0px~rgb(18%2C%2052%2C%2086)%7Crgb(18%2C%2052%2C%2086)~none%7Cleft~"
          "auto%2040%20%2F%200~auto%2040.5%20%2F%2020~auto~auto~auto~auto~auto~auto%2040%20%2F%2020~0px%7C0px%7C0px"
          "%7C0px%7Cinset%7Cinset%7Cinset%7Cinset~2px%7C2px%7C2px%7C2px~0px%7C0px%7C0px%7C0px~0px%7C0px%7C0px%7C0px"
          "~2px%7C2px%7C2px%7C2px~start~start~center~auto~auto%204%20%2F%2020~auto%2040.5%20%2F%2020~auto%2040%20%2"
          "F%2020%7C40px~0px~30px%7C10px%7Cauto%2030%20%2F%2010~5px%7C6px%7Cauto%205%20%2F%206~5px%7C6px%7Cauto%205"
          "%20%2F%206~5px%7C6px%7Cauto%205%20%2F%206~5px%7C6px%7Cauto%205%20%2F%206~30px%7Cauto" },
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

TF_ROWS(probes_embeddedhints);
