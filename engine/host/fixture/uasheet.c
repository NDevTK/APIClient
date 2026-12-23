#include "test_forced_rows.h"

/* The rows of the `uasheet` document (fixture/uasheet.h): each list's values, a case after another. */
static void probes_uasheet(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *path, *v; } WANT[] = {
        { "uasheet-tags", "/api/ua/tags",
          "a~abbr~acronym~address%20display%3Ablock%20fontStyle%3Aitalic%20unicodeBidi%3Aisolate~article%20display%"
          "3Ablock%20unicodeBidi%3Aisolate~aside%20display%3Ablock%20unicodeBidi%3Aisolate~b%20fontWeight%3A700~bdi"
          "%20unicodeBidi%3Aisolate~bdo%20unicodeBidi%3Aisolate-override~big%20fontSize%3A19.2px~blink~blockquote%2"
          "0display%3Ablock%20unicodeBidi%3Aisolate%20marginTop%3A16px%20marginLeft%3A40px~br~button%20display%3Ain"
          "line-block%20fontSize%3A13.3333px%20fontFamily%3AArial%20backgroundColor%3Argb(239%2C%20239%2C%20239)%20"
          "textAlign%3Acenter%20cursor%3Adefault%20boxSizing%3Aborder-box%20paddingTop%3A1px%20paddingLeft%3A6px~ca"
          "ption%20display%3Atable-caption%20unicodeBidi%3Aisolate%20textAlign%3A-webkit-center~center%20display%3A"
          "block%20unicodeBidi%3Aisolate%20textAlign%3A-webkit-center~cite%20fontStyle%3Aitalic~code%20fontSize%3A1"
          "3px%20fontFamily%3Amonospace~col%20display%3Atable-column%20unicodeBidi%3Aisolate~colgroup%20display%3At"
          "able-column-group%20unicodeBidi%3Aisolate~data~datalist%20display%3Anone~dd%20display%3Ablock%20unicodeB"
          "idi%3Aisolate%20marginLeft%3A40px~del%20textDecorationLine%3Aline-through~details%20display%3Ablock~dfn%"
          "20fontStyle%3Aitalic~dialog%20display%3Anone%20backgroundColor%3Argb(255%2C%20255%2C%20255)%20marginTop%"
          "3Aauto%20marginLeft%3Aauto%20paddingTop%3A16px%20paddingLeft%3A16px~dir%20display%3Ablock%20unicodeBidi%"
          "3Aisolate%20marginTop%3A16px%20paddingLeft%3A40px~div%20display%3Ablock%20unicodeBidi%3Aisolate~dl%20dis"
          "play%3Ablock%20unicodeBidi%3Aisolate%20marginTop%3A16px~dt%20display%3Ablock%20unicodeBidi%3Aisolate~em%"
          "20fontStyle%3Aitalic~figcaption%20display%3Ablock%20unicodeBidi%3Aisolate~figure%20display%3Ablock%20uni"
          "codeBidi%3Aisolate%20marginTop%3A16px%20marginLeft%3A40px~font~footer%20display%3Ablock%20unicodeBidi%3A"
          "isolate~form%20display%3Ablock%20unicodeBidi%3Aisolate~h1%20display%3Ablock%20fontWeight%3A700%20fontSiz"
          "e%3A32px%20unicodeBidi%3Aisolate%20marginTop%3A21.44px~h2%20display%3Ablock%20fontWeight%3A700%20fontSiz"
          "e%3A24px%20unicodeBidi%3Aisolate%20marginTop%3A19.92px~h3%20display%3Ablock%20fontWeight%3A700%20fontSiz"
          "e%3A18.72px%20unicodeBidi%3Aisolate%20marginTop%3A18.72px~h4%20display%3Ablock%20fontWeight%3A700%20unic"
          "odeBidi%3Aisolate%20marginTop%3A21.28px~h5%20display%3Ablock%20fontWeight%3A700%20fontSize%3A13.28px%20u"
          "nicodeBidi%3Aisolate%20marginTop%3A22.1776px~h6%20display%3Ablock%20fontWeight%3A700%20fontSize%3A10.72p"
          "x%20unicodeBidi%3Aisolate%20marginTop%3A24.9776px~header%20display%3Ablock%20unicodeBidi%3Aisolate~hgrou"
          "p%20display%3Ablock%20unicodeBidi%3Aisolate~hr%20display%3Ablock%20color%3Argb(128%2C%20128%2C%20128)%20"
          "unicodeBidi%3Aisolate%20marginTop%3A8px~i%20fontStyle%3Aitalic~input%20display%3Ainline-block%20fontSize"
          "%3A13.3333px%20fontFamily%3AArial%20backgroundColor%3Argb(255%2C%20255%2C%20255)%20cursor%3Atext%20paddi"
          "ngTop%3A1px%20paddingLeft%3A2px~ins%20textDecorationLine%3Aunderline~kbd%20fontSize%3A13px%20fontFamily%"
          "3Amonospace~label%20cursor%3Adefault~legend%20display%3Ablock%20unicodeBidi%3Aisolate%20paddingLeft%3A2p"
          "x~li%20display%3Alist-item%20unicodeBidi%3Aisolate~listing%20display%3Ablock%20fontSize%3A13px%20fontFam"
          "ily%3Amonospace%20whiteSpace%3Apre%20unicodeBidi%3Aisolate%20marginTop%3A13px~main%20display%3Ablock%20u"
          "nicodeBidi%3Aisolate~map~mark%20backgroundColor%3Argb(255%2C%20255%2C%200)~menu%20display%3Ablock%20unic"
          "odeBidi%3Aisolate%20marginTop%3A16px%20paddingLeft%3A40px~meter%20display%3Ainline-block%20verticalAlign"
          "%3A-3.2px%20boxSizing%3Aborder-box~nav%20display%3Ablock%20unicodeBidi%3Aisolate~nobr%20whiteSpace%3Anow"
          "rap~noframes%20display%3Anone~ol%20display%3Ablock%20unicodeBidi%3Aisolate%20listStyleType%3Adecimal%20m"
          "arginTop%3A16px%20paddingLeft%3A40px~optgroup%20display%3Ablock%20fontWeight%3A700~option%20display%3Abl"
          "ock%20whiteSpace%3Anowrap%20paddingLeft%3A2px~output%20unicodeBidi%3Aisolate~p%20display%3Ablock%20unico"
          "deBidi%3Aisolate%20marginTop%3A16px~param%20display%3Anone~picture~plaintext%20display%3Ablock%20fontSiz"
          "e%3A13px%20fontFamily%3Amonospace%20whiteSpace%3Apre%20unicodeBidi%3Aisolate%20marginTop%3A13px~pre%20di"
          "splay%3Ablock%20fontSize%3A13px%20fontFamily%3Amonospace%20whiteSpace%3Apre%20unicodeBidi%3Aisolate%20ma"
          "rginTop%3A13px~progress%20display%3Ainline-block%20verticalAlign%3A-3.2px%20boxSizing%3Aborder-box~q~rb~"
          "rp%20display%3Anone~rt~rtc~s%20textDecorationLine%3Aline-through~samp%20fontSize%3A13px%20fontFamily%3Am"
          "onospace~search%20display%3Ablock%20unicodeBidi%3Aisolate~section%20display%3Ablock%20unicodeBidi%3Aisol"
          "ate~select%20display%3Ainline-block%20fontSize%3A13.3333px%20fontFamily%3AArial%20whiteSpace%3Apre%20bac"
          "kgroundColor%3Argb(239%2C%20239%2C%20239)%20cursor%3Adefault%20boxSizing%3Aborder-box~slot%20display%3Ac"
          "ontents~small%20fontSize%3A13.3333px~source~span~strike%20textDecorationLine%3Aline-through~strong%20fon"
          "tWeight%3A700~sub%20fontSize%3A13.3333px%20verticalAlign%3Asub~summary%20display%3Ablock%20unicodeBidi%3"
          "Aisolate~sup%20fontSize%3A13.3333px%20verticalAlign%3Asuper~table%20display%3Atable%20unicodeBidi%3Aisol"
          "ate%20boxSizing%3Aborder-box~tbody%20display%3Atable-row-group%20verticalAlign%3Amiddle%20unicodeBidi%3A"
          "isolate~td%20display%3Atable-cell%20unicodeBidi%3Aisolate%20paddingTop%3A1px%20paddingLeft%3A1px~textare"
          "a%20display%3Ainline-block%20fontSize%3A13.3333px%20fontFamily%3Amonospace%20whiteSpace%3Apre-wrap%20bac"
          "kgroundColor%3Argb(255%2C%20255%2C%20255)%20cursor%3Atext%20paddingTop%3A2px%20paddingLeft%3A2px~tfoot%2"
          "0display%3Atable-footer-group%20verticalAlign%3Amiddle%20unicodeBidi%3Aisolate~th%20display%3Atable-cell"
          "%20fontWeight%3A700%20unicodeBidi%3Aisolate%20textAlign%3Acenter%20paddingTop%3A1px%20paddingLeft%3A1px~"
          "thead%20display%3Atable-header-group%20verticalAlign%3Amiddle%20unicodeBidi%3Aisolate~time~tr%20display%"
          "3Atable-row%20unicodeBidi%3Aisolate~track~tt%20fontSize%3A13px%20fontFamily%3Amonospace~u%20textDecorati"
          "onLine%3Aunderline~ul%20display%3Ablock%20unicodeBidi%3Aisolate%20marginTop%3A16px%20paddingLeft%3A40px~"
          "var%20fontStyle%3Aitalic~wbr~xmp%20display%3Ablock%20fontSize%3A13px%20fontFamily%3Amonospace%20whiteSpa"
          "ce%3Apre%20unicodeBidi%3Aisolate%20marginTop%3A13px~foo" },
        { "uasheet-titled", "/api/ua/titled",
          "abbr%20textDecorationLine%3Aunderline%20textDecorationStyle%3Adotted~acronym%20textDecorationLine%3Aunde"
          "rline%20textDecorationStyle%3Adotted" },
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

TF_ROWS(probes_uasheet);
