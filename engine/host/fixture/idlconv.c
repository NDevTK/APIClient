#include "test_forced_rows.h"

/* The rows of the `idlconv` document (fixture/idlconv.h). */
static void probes_idlconv(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *at, *want, *why; } R[] = {
        { "idlconv-callback", "/api/ic-callback", "TypeError%2CTypeError%2CTypeError%2CTypeError%2CTypeError",
          "Web IDL §3.2.19: a required callback did not refuse a value that is not callable" },
        { "idlconv-forin", "/api/ic-forin", "11111110",
          "Web IDL §3.7.5 to §3.7.7: for-in over a MouseEvent does not list its attributes, operations and constants" },
        { "idlconv-desc", "/api/ic-desc", "aec%2Cvwec%2Cve%2Cnone%2Cae%2Caec%2Cvwec%2Caec%2Cvwec%2Caec%2Cve%2Cve",
          "Web IDL §3.7.5 to §3.7.7: a member's property attributes are not Web IDL's" },
        { "idlconv-trusted", "/api/ic-trusted",
          "%7B%22isTrusted%22%3Afalse%7D%7Ctrue%7CTypeError%7CisTrusted%7Ctype%2Ctarget%2CcurrentTarget%2C"
          "eventPhase%2Cbubbles%2Ccancelable%2CdefaultPrevented%2Ccomposed%2CtimeStamp%2CsrcElement%2C"
          "returnValue%2CcancelBubble%2CNONE%2CCAPTURING_PHASE%2CAT_TARGET%2CBUBBLING_PHASE%2CcomposedPath%2C"
          "initEvent%2CpreventDefault%2CstopImmediatePropagation%2CstopPropagation",
          "Web IDL §3.4.10: isTrusted is not each event's own accessor, or Event.prototype's members are not "
          "Chrome 159's" },
        { "idlconv-msgev", "/api/ic-msgev",
          "1%7CTypeError%7CTypeError%7CTypeError%7CTypeError%7C1%7C%5Bnull%2C%22%22%2C%22%22%2Cnull%2C1%5D",
          "HTML §9.1: MessageEvent's `ports` or `source` did not convert by its type" },
        { "idlconv-legacy", "/api/ic-legacy", "true%2Ctrue%2Cfalse%2Cy%2CTypeError",
          "DOM §2.2: returnValue, cancelBubble or initEvent did not do what Chrome 159's does" },
        { "idlconv-iter", "/api/ic-iter", "TypeError%7CTypeError%7C%5Bobject%20Headers%20Iterator%5D%2C%5Bobject%20URLSearchParams%20"
          "Iterator%5D%2C%5Bobject%20CustomStateSet%20Iterator%5D%2C%5Bobject%20CSSFontFeatureValuesM"
          "ap%20Iterator%5D%7Ctrue%2Ctrue%7Cabd%7Cabcdea%7C3%7Cbcdea%7CTypeError%7Ca%3Db1",
          "Web IDL §3.7.9 to §3.7.12: a platform object's iterator is not Chrome 159's" },
        { "idlconv-named", "/api/ic-named",
          "0%2C1%2C2%2Cid%2Ctitle%2Ca%7C0%2C1%2C2%7Cvcvecvcvec%7Cfalse%7CTypeError%7Ctrue%7CTypeError"
          "%7Ctrue%7Ctrue%7CTypeError%7C5",
          "Web IDL §3.9: a named property of NamedNodeMap or HTMLCollection is not Chrome 159's" },
        { "idlconv-window", "/api/ic-window", "111111111TypeErrortrue",
          "Web IDL §3.7.6: a Window attribute's getter did not answer about its receiver" },
        { "idlconv-pagex", "/api/ic-pagex", "5",
          "CSSOM View §10: pageX read through another realm's getter is not the event's own" },
    };

    for (int i = 0; i < (int)COUNTOF(R); i++) {
        const char *why = NULL; int tt = 1;
        fold_row(&tt, &why, strstr(js, R[i].at) != NULL, "NOT REACHED: the request that states this row's value was not made");
        fold_row(&tt, &why, param_value_only_undriven(js, R[i].at, "v", R[i].want), R[i].why);
        const Probe row[] = { { R[i].row, tt, R[i].at, SESS_EXPLORE, why } };
        probes_append(tab, n, row, 1);
    }
}

TF_ROWS(probes_idlconv);
