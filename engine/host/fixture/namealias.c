#include "test_forced_rows.h"

/* The rows of the `namealias` document (fixture/namealias.h), one a statement of the page's. */
static void probes_namealias(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "computed", "break-word%7Ccenter%7Ccenter%7Cspace-between%7Ccenter%7C2%203%207px%7Ccolumn%7Ccolumn%20wrap%7C2"
          "%7Cwrap%7C3%7C3px%7C4px%7Cborder-box%7Crgb(255%2C%200%2C%200)%201px%202px%203px%200px%7C3px%7C4p"
          "x%7C0px%7C6px%7C0.5%7C50px%7C40px%7C2%7C9px%7C20px%203%7C10px%2020px%7Cpadding-box%7C%22liga%22%"
          "200%7Cmatrix(2%2C%200%2C%200%2C%202%2C%200%2C%200)%7C1px%202px%7C30px%7Copacity%202s%7C3s%7Cnone"
          "%7C1px%202px%7C5px%7Call%7C100%25" },
        { "text", "overflow-wrap%3A%20break-word%3B%7Calign-items%3A%20center%3B%7Calign-self%3A%20center%3B%7Calig"
          "n-content%3A%20space-between%3B%7Cjustify-content%3A%20center%3B%7Cflex%3A%202%203%207px%3B%7Cfl"
          "ex-direction%3A%20column%3B%7Cflex-flow%3A%20column%20wrap%3B%7Cflex-grow%3A%202%3B%7Cflex-wrap%"
          "3A%20wrap%3B%7Corder%3A%203%3B%7Cborder-radius%3A%203px%3B%7Cborder-top-left-radius%3A%204px%3B%"
          "7Cbox-sizing%3A%20border-box%3B%7Cbox-shadow%3A%20red%201px%202px%203px%3B%7Cmargin-inline-start"
          "%3A%203px%3B%7Cmargin-block-start%3A%204px%3B%7Cpadding-inline-start%3A%200px%3B%7Cpadding-block"
          "-end%3A%206px%3B%7Copacity%3A%200.5%3B%7Cinline-size%3A%2050px%3B%7Cmax-block-size%3A%2040px%3B%"
          "7Ccolumn-count%3A%202%3B%7Ccolumn-gap%3A%209px%3B%7Ccolumns%3A%2020px%203%3B%7Cbackground-size%3"
          "A%2010px%2020px%3B%7Cbackground-clip%3A%20padding-box%3B%7Cfont-feature-settings%3A%20%22liga%22"
          "%200%3B%7Ctransform%3A%20scale(2)%3B%7Ctransform-origin%3A%201px%202px%3B%7Cperspective%3A%2030p"
          "x%3B%7Ctransition%3A%20opacity%202s%3B%7Canimation-duration%3A%203s%3B%7Cappearance%3A%20none%3B"
          "%7Cgap%3A%201px%202px%3B%7Crow-gap%3A%205px%3B%7Cuser-select%3A%20all%3B%7Ctext-size-adjust%3A%2"
          "0none%3B" },
        { "script", "trueoverflow-wrap%3A%20break-word%3B%7Ctruealign-items%3A%20center%3B%7Ctruealign-self%3A%20cent"
          "er%3B%7Ctruealign-content%3A%20space-between%3B%7Ctruejustify-content%3A%20center%3B%7Ctrueflex%"
          "3A%202%203%207px%3B%7Ctrueflex-direction%3A%20column%3B%7Ctrueflex-flow%3A%20column%20wrap%3B%7C"
          "trueflex-grow%3A%202%3B%7Ctrueflex-wrap%3A%20wrap%3B%7Ctrueorder%3A%203%3B%7Ctrueborder-radius%3"
          "A%203px%3B%7Ctrueborder-top-left-radius%3A%204px%3B%7Ctruebox-sizing%3A%20border-box%3B%7Ctruebo"
          "x-shadow%3A%20red%201px%202px%203px%3B%7Ctruemargin-inline-start%3A%203px%3B%7Ctruemargin-block-"
          "start%3A%204px%3B%7Ctruepadding-inline-start%3A%200px%3B%7Ctruepadding-block-end%3A%206px%3B%7Ct"
          "rueopacity%3A%200.5%3B%7Ctrueinline-size%3A%2050px%3B%7Ctruemax-block-size%3A%2040px%3B%7Ctrueco"
          "lumn-count%3A%202%3B%7Ctruecolumn-gap%3A%209px%3B%7Ctruecolumns%3A%2020px%203%3B%7Ctruebackgroun"
          "d-size%3A%2010px%2020px%3B%7Ctruebackground-clip%3A%20padding-box%3B%7Ctruefont-feature-settings"
          "%3A%20%22liga%22%200%3B%7Ctruetransform%3A%20scale(2)%3B%7Ctruetransform-origin%3A%201px%202px%3"
          "B%7Ctrueperspective%3A%2030px%3B%7Ctruetransition%3A%20opacity%202s%3B%7Ctrueanimation-duration%"
          "3A%203s%3B%7Ctrueappearance%3A%20none%3B%7Ctruegap%3A%201px%202px%3B%7Ctruerow-gap%3A%205px%3B%7"
          "Ctrueuser-select%3A%20all%3B%7Ctruetext-size-adjust%3A%20none%3B" },
        { "supports", "11111111111111111111111111111111111111false" },
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "nal-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/nal/%s", R[i][0]);
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]), "a legacy property name does not answer as its property does in Chrome");
        rows[i] = (Probe){ name[i], t, "/api/nal/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_namealias);
