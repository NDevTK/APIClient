#include "test_forced_rows.h"

/* The rows of the `tablehints` document (fixture/tablehints.h): each list's values, a case after another. */
static void probes_tablehints(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *path, *v; } WANT[] = {
        { "tablehints-t1", "/api/hint/t1",
          "rgb(255%2C%20102%2C%200)~rgb(255%2C%20102%2C%200)~rgb(255%2C%200%2C%200)~rgba(0%2C%200%2C%200%2C%200)~rg"
          "ba(0%2C%200%2C%200%2C%200)~rgb(192%2C%200%2C%200)~rgb(255%2C%20102%2C%200)~rgb(15%2C%206%2C%200)~rgb(13%"
          "2C%2014%2C%200)~rgb(0%2C%2016%2C%2048)~rgb(1%2C%202%2C%203)~rgb(0%2C%20255%2C%200)~rgb(1%2C%202%2C%203)~"
          "rgb(1%2C%202%2C%203)~2px%7Cseparate%7Cborder-box~0px~7px~2px~2px~0px%7C0px~6px%7C6px~1px%7C1px~0px%7C0px"
          "~0px%7C0px~9px%7C9px~1px%7C1px~340px~300px~13.1094px~90px~294px~51px~-webkit-center~-webkit-center~cente"
          "r~-webkit-left~-webkit-right" },
        { "tablehints-t2", "/api/hint/t2",
          "justify~start~-webkit-center~-webkit-center~-webkit-right~center~right~-webkit-left~-webkit-left~left%7C"
          "0px%7C0px%7C0px%7C0px~right~none%7C0px%7C150px%7C0px%7C150px~top~middle~bottom~baseline~middle~top~top~m"
          "iddle~nowrap~nowrap~nowrap~1px%7C1px%7C1px%7C1px%7Coutset%7Coutset%7Coutset%7Coutset%7Crgb(18%2C%2052%2C"
          "%2086)%7Crgb(18%2C%2052%2C%2086)~1px%7C1px%7C1px%7C1px%7Coutset%7Coutset%7Coutset%7Coutset~0px%7C0px%7C0"
          "px%7C0px%7Cnone%7Cnone%7Cnone%7Cnone~1px%7C1px%7C1px%7C1px%7Coutset%7Coutset%7Coutset%7Coutset~5px%7C5px"
          "%7C5px%7C5px%7Csolid%7Csolid%7Csolid%7Csolid%7Crgb(255%2C%200%2C%200)%7Crgb(255%2C%200%2C%200)~0px%7C0px"
          "%7C0px%7C0px%7Cnone%7Cnone%7Cnone%7Cnone%7Crgb(255%2C%200%2C%200)%7Crgb(255%2C%200%2C%200)~1px%7C1px%7C1"
          "px%7C1px%7Cinset%7Cinset%7Cinset%7Cinset%7Crgb(18%2C%2052%2C%2086)%7Crgb(18%2C%2052%2C%2086)~0px%7C0px%7"
          "C0px%7C0px%7Cnone%7Cnone%7Cnone%7Cnone~1px%7C1px%7C1px%7C1px%7Csolid%7Csolid%7Csolid%7Csolid%7Crgb(255%2"
          "C%200%2C%200)%7Crgb(255%2C%200%2C%200)~hidden%7Chidden%7Chidden%7Chidden%7C0px%7C0px%7C0px%7C0px%7Crgb(1"
          "8%2C%2052%2C%2086)%7Crgb(18%2C%2052%2C%2086)%7Ccollapse~none%7Cnone%7Cnone%7Cnone%7C0px%7C0px%7C0px%7C0p"
          "x%7Crgb(18%2C%2052%2C%2086)%7Crgb(18%2C%2052%2C%2086)~none%7Cnone%7Cnone%7Cnone%7C0px%7C0px%7C0px%7C0px~"
          "none%7Cnone%7Cnone%7Cnone%7C0px%7C0px%7C0px%7C0px~none%7Cnone%7Cnone%7Cnone%7C0px%7C0px%7C0px%7C0px" },
        { "tablehints-t3", "/api/hint/t3",
          "none%7Cnone%7Cnone%7Cnone%7C0px%7C0px%7C0px%7C0px~hidden%7Chidden%7Chidden%7Chidden%7C0px%7C0px%7C0px%7C"
          "0px%7Crgb(18%2C%2052%2C%2086)%7Crgb(18%2C%2052%2C%2086)%7Ccollapse~none%7Cnone%7Cnone%7Cnone%7C0px%7C0px"
          "%7C0px%7C0px%7Crgb(18%2C%2052%2C%2086)%7Crgb(18%2C%2052%2C%2086)~none%7Cnone%7Cnone%7Cnone%7C0px%7C0px%7"
          "C0px%7C0px~solid%7Cnone%7Csolid%7Cnone%7C1px%7C0px%7C1px%7C0px~none%7Cnone%7Cnone%7Cnone%7C0px%7C0px%7C0"
          "px%7C0px~none%7Csolid%7Cnone%7Csolid%7C0px%7C1px%7C0px%7C1px~hidden%7Chidden%7Chidden%7Chidden%7C0px%7C0"
          "px%7C0px%7C0px%7Crgb(18%2C%2052%2C%2086)%7Crgb(18%2C%2052%2C%2086)%7Ccollapse~solid%7Cnone%7Csolid%7Cnon"
          "e%7C1px%7C0px%7C1px%7C0px%7Crgb(18%2C%2052%2C%2086)%7Crgb(18%2C%2052%2C%2086)~solid%7Cnone%7Csolid%7Cnon"
          "e%7C1px%7C0px%7C1px%7C0px~none%7Cnone%7Cnone%7Cnone%7C0px%7C0px%7C0px%7C0px~none%7Cnone%7Cnone%7Cnone%7C"
          "0px%7C0px%7C0px%7C0px~none%7Cnone%7Cnone%7Cnone%7C0px%7C0px%7C0px%7C0px~hidden%7Chidden%7Chidden%7Chidde"
          "n%7C0px%7C0px%7C0px%7C0px%7Crgb(18%2C%2052%2C%2086)%7Crgb(18%2C%2052%2C%2086)%7Ccollapse~none%7Csolid%7C"
          "none%7Csolid%7C0px%7C1px%7C0px%7C1px%7Crgb(18%2C%2052%2C%2086)%7Crgb(18%2C%2052%2C%2086)~none%7Csolid%7C"
          "none%7Csolid%7C0px%7C1px%7C0px%7C1px~none%7Cnone%7Cnone%7Cnone%7C0px%7C0px%7C0px%7C0px~none%7Cnone%7Cnon"
          "e%7Cnone%7C0px%7C0px%7C0px%7C0px~none%7Cnone%7Cnone%7Cnone%7C0px%7C0px%7C0px%7C0px~hidden%7Chidden%7Chid"
          "den%7Chidden%7C0px%7C0px%7C0px%7C0px%7Crgb(18%2C%2052%2C%2086)%7Crgb(18%2C%2052%2C%2086)%7Ccollapse~soli"
          "d%7Csolid%7Csolid%7Csolid%7C1px%7C1px%7C1px%7C1px%7Crgb(18%2C%2052%2C%2086)%7Crgb(18%2C%2052%2C%2086)~so"
          "lid%7Csolid%7Csolid%7Csolid%7C1px%7C1px%7C1px%7C1px~none%7Cnone%7Cnone%7Cnone%7C0px%7C0px%7C0px%7C0px~no"
          "ne%7Cnone%7Cnone%7Cnone%7C0px%7C0px%7C0px%7C0px~none%7Cnone%7Cnone%7Cnone%7C0px%7C0px%7C0px%7C0px~hidden"
          "%7Chidden%7Chidden%7Chidden%7C0px%7C0px%7C0px%7C0px%7Crgb(18%2C%2052%2C%2086)%7Crgb(18%2C%2052%2C%2086)~"
          "solid%7Chidden%7Chidden%7Chidden%7C1px%7C0px%7C0px%7C0px%7Crgb(18%2C%2052%2C%2086)%7Crgb(18%2C%2052%2C%2"
          "086)~hidden%7Chidden%7Csolid%7Chidden%7C0px%7C0px%7C1px%7C0px%7Crgb(18%2C%2052%2C%2086)%7Crgb(18%2C%2052"
          "%2C%2086)~solid%7Chidden%7Csolid%7Chidden%7C1px%7C0px%7C1px%7C0px%7Crgb(18%2C%2052%2C%2086)%7Crgb(18%2C%"
          "2052%2C%2086)~hidden%7Chidden%7Chidden%7Csolid%7C0px%7C0px%7C0px%7C1px%7Crgb(18%2C%2052%2C%2086)%7Crgb(1"
          "8%2C%2052%2C%2086)~hidden%7Csolid%7Chidden%7Chidden%7C0px%7C1px%7C0px%7C0px%7Crgb(18%2C%2052%2C%2086)%7C"
          "rgb(18%2C%2052%2C%2086)~hidden%7Csolid%7Chidden%7Csolid%7C0px%7C1px%7C0px%7C1px%7Crgb(18%2C%2052%2C%2086"
          ")%7Crgb(18%2C%2052%2C%2086)~solid%7Csolid%7Csolid%7Csolid%7C1px%7C1px%7C1px%7C1px%7Crgb(18%2C%2052%2C%20"
          "86)%7Crgb(18%2C%2052%2C%2086)~solid%7Csolid%7Csolid%7Csolid%7C1px%7C1px%7C1px%7C1px%7Crgb(18%2C%2052%2C%"
          "2086)%7Crgb(18%2C%2052%2C%2086)~hidden%7Chidden%7Chidden%7Chidden%7C0px%7C0px%7C0px%7C0px~bottom%7C-webk"
          "it-center~top%7C-webkit-center" },
        { "tablehints-t4", "/api/hint/t4",
          "top%7C-webkit-center~solid%7Chidden%7Chidden%7Chidden%7C1px%7C0px%7C0px%7C0px~solid%7Csolid%7Csolid%7Cso"
          "lid%7C1px%7C1px%7C1px%7C1px~outset%7Coutset%7Coutset%7Coutset%7C5px%7C5px%7C5px%7C5px%7Ccollapse~hidden%"
          "7Chidden%7Chidden%7Csolid%7C0px%7C0px%7C0px%7C1px%7Crgb(255%2C%200%2C%200)%7Crgb(255%2C%200%2C%200)~hidd"
          "en%7Chidden%7Chidden%7Chidden%7C0px%7C0px%7C0px%7C0px%7Crgb(255%2C%200%2C%200)%7Crgb(255%2C%200%2C%200)~"
          "solid%7Chidden%7Chidden%7Chidden%7C1px%7C0px%7C0px%7C0px~outset%7Coutset%7Coutset%7Coutset%7C1px%7C1px%7"
          "C1px%7C1px~none%7Cnone%7Cnone%7Cnone%7Cseparate~solid%7Csolid%7Csolid%7Csolid%7Crgb(255%2C%200%2C%200)%7"
          "Crgb(255%2C%200%2C%200)~solid%7Cnone%7Csolid%7Cnone%7Crgb(255%2C%200%2C%200)%7Crgb(255%2C%200%2C%200)~no"
          "ne%7Cnone%7Cnone%7Cnone%7C0px%7C0px%7C0px%7C0px~1px%7C1px~5px%7C5px~5px%7C5px~2px%7C2px~5.5px~5px~200px~"
          "3px%7C3px%7C3px%7C3px~1px%7C1px%7C1px%7C1px%7Coutset%7Coutset%7Coutset%7Coutset~2px%7C2px%7C2px%7C2px~1p"
          "x%7C1px%7C1px%7C1px%7Coutset%7Coutset%7Coutset%7Coutset~bottom%7C-webkit-center~top%7C-webkit-right~star"
          "t~start~top%7C-webkit-center~top~-webkit-center~justify~start~start~center~start~rgb(255%2C%200%2C%200)%"
          "7C30px~rgb(18%2C%2052%2C%2086)%7C30px%7C700%7Citalic%7C40px%7Cpre%7Csmall-caps%7Cstart" },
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

TF_ROWS(probes_tablehints);
