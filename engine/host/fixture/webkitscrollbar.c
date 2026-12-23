#include "test_forced_rows.h"
#include "solver/engine.h"

/* Whether the zone was shown a request for the image of a bar's part: it is a pending line and no record of the page's. */
static int webkitscrollbar_asked(const char *name)
{
    char url[64];
    const int n = snprintf(url, sizeof url, "https://x.test/api/wk/%s?v=1", name);

    CHECK(n > 0 && (size_t)n < sizeof url, "a scroll bar image row's address did not fit its buffer");
    return tf_seen_line(url, PENDING_PINNED_NO, NULL) || tf_seen_line(url, PENDING_PINNED_YES, NULL);
}

/* The rows of the `webkitscrollbar` document (fixture/webkitscrollbar.h), one a statement of the page's. */
static void probes_webkitscrollbar(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "r0", "100%2C80%2C92%2C74%2C0%2C150%2C210%2C92px%2C74px%200%2C0%2C92%2C200%200%2C200%2C150%2C10%2085%2C"
          "65%2C7%2C9" },
        { "r1", "100%2C80%2C85%2C65%2C0%2C150%2C210%2C85px%2C65px%200%2C0%2C85%2C200%200%2C200%2C150%2C10%2078%2C"
          "56%2C7%2C9" },
        { "r2", "100%2C80%2C85%2C65%2C0%2C150%2C210%2C85px%2C65px%200%2C0%2C85%2C200%200%2C200%2C150%2C10%2078%2C"
          "56%2C7%2C9" },
        { "r3", "100%2C80%2C85%2C65%2C0%2C150%2C210%2C85px%2C65px%200%2C0%2C85%2C200%200%2C200%2C150%2C10%2078%2C"
          "56%2C7%2C9" },
        { "r4", "100%2C80%2C100%2C80%2C0%2C150%2C210%2C100px%2C80px%200%2C0%2C100%2C200%200%2C200%2C150%2C10%2093"
          "%2C71%2C7%2C9" },
        { "r5", "100%2C80%2C100%2C80%2C0%2C150%2C210%2C100px%2C80px%200%2C0%2C100%2C200%200%2C200%2C150%2C10%2093"
          "%2C71%2C7%2C9" },
        { "r6", "100%2C80%2C92%2C65%2C0%2C150%2C210%2C92px%2C65px%200%2C0%2C92%2C200%200%2C200%2C150%2C10%2085%2C"
          "56%2C7%2C9" },
        { "r7", "100%2C80%2C85%2C74%2C0%2C150%2C210%2C85px%2C74px%200%2C0%2C85%2C200%200%2C200%2C150%2C10%2078%2C"
          "65%2C7%2C9" },
        { "r8", "100%2C80%2C80%2C80%2C0%2C150%2C210%2C80px%2C80px%200%2C0%2C80%2C200%200%2C200%2C150%2C10%2073%2C"
          "71%2C7%2C9" },
        { "r9", "100%2C80%2C85%2C65%2C0%2C150%2C210%2C85px%2C65px%200%2C0%2C85%2C200%200%2C200%2C150%2C10%2078%2C"
          "56%2C7%2C9" },
        { "r10", "100%2C80%2C100%2C65%2C0%2C150%2C210%2C100px%2C65px%200%2C0%2C100%2C200%200%2C200%2C150%2C10%2093"
          "%2C56%2C7%2C9" },
        { "r11", "100%2C80%2C93%2C75%2C0%2C150%2C210%2C93px%2C75px%200%2C0%2C93%2C200%200%2C200%2C150%2C10%2086%2C"
          "66%2C7%2C9" },
        { "r12", "100%2C80%2C88%2C77%2C0%2C150%2C210%2C88px%2C77px%200%2C0%2C88%2C200%200%2C200%2C150%2C10%2081%2C"
          "68%2C7%2C9" },
        { "r13", "100%2C80%2C92%2C65%2C0%2C150%2C210%2C92px%2C65px%200%2C0%2C92%2C200%200%2C200%2C150%2C10%2085%2C"
          "56%2C7%2C9" },
        { "r14", "100%2C80%2C85%2C65%2C0%2C150%2C210%2C85px%2C65px%200%2C0%2C85%2C200%200%2C200%2C150%2C10%2078%2C"
          "56%2C7%2C9" },
        { "r15", "100%2C80%2C92%2C65%2C0%2C150%2C210%2C92px%2C65px%200%2C0%2C92%2C200%200%2C200%2C150%2C10%2085%2C"
          "56%2C7%2C9" },
        { "r16", "100%2C80%2C85%2C65%2C0%2C150%2C210%2C85px%2C65px%200%2C0%2C85%2C200%200%2C200%2C150%2C10%2078%2C"
          "56%2C7%2C9" },
        { "r17", "100%2C80%2C96%2C65%2C0%2C150%2C210%2C96px%2C65px%200%2C0%2C96%2C200%200%2C200%2C150%2C10%2089%2C"
          "56%2C7%2C9" },
        { "r18", "100%2C80%2C90%2C70%2C0%2C150%2C210%2C90px%2C70px%200%2C0%2C90%2C200%200%2C200%2C150%2C10%2083%2C"
          "61%2C7%2C9" },
        { "r19", "100%2C80%2C92%2C74%2C0%2C150%2C210%2C92px%2C74px%200%2C0%2C92%2C200%200%2C200%2C150%2C10%2085%2C"
          "65%2C7%2C9" },
        { "r20", "100%2C80%2C85%2C65%2C0%2C150%2C210%2C85px%2C65px%200%2C0%2C85%2C200%200%2C200%2C150%2C10%2078%2C"
          "56%2C7%2C9" },
        { "r21", "100%2C80%2C90%2C70%2C0%2C150%2C210%2C90px%2C70px%200%2C0%2C90%2C200%200%2C200%2C150%2C10%2083%2C"
          "61%2C7%2C9" },
        { "r22", "100%2C80%2C84%2C74%2C8%2C150%2C210%2C84px%2C74px%208%2C0%2C84%2C200%208%2C200%2C150%2C10%2085%2C"
          "65%2C7%2C9" },
        { "r23", "100%2C80%2C92%2C74%2C8%2C150%2C210%2C92px%2C74px%208%2C0%2C92%2C200%20-50%2C200%2C150%2C10%2093%"
          "2C65%2C7%2C9" },
        { "r24", "100%2C80%2C100%2C80%2C0%2C150%2C210%2C100px%2C80px%200%2C0%2C100%2C200%200%2C200%2C150%2C10%2093"
          "%2C71%2C7%2C9" },
        { "r25", "100%2C80%2C92%2C74%2C0%2C150%2C210%2C92px%2C74px%200%2C0%2C92%2C200%200%2C200%2C150%2C10%2085%2C"
          "65%2C7%2C9" },
        { "r26", "100%2C80%2C85%2C65%2C0%2C150%2C210%2C85px%2C65px%200%2C0%2C85%2C200%200%2C200%2C150%2C10%2078%2C"
          "56%2C7%2C9" },
        { "r27", "100%2C80%2C85%2C65%2C0%2C150%2C210%2C85px%2C65px%200%2C0%2C85%2C200%200%2C200%2C150%2C10%2078%2C"
          "56%2C7%2C9" },
        { "r28", "100%2C80%2C96%2C65%2C0%2C150%2C210%2C96px%2C65px%200%2C0%2C96%2C200%200%2C200%2C150%2C10%2089%2C"
          "56%2C7%2C9" },
        { "r29", "100%2C80%2C96%2C76%2C0%2C150%2C210%2C96px%2C76px%200%2C0%2C96%2C200%200%2C200%2C150%2C10%2089%2C"
          "67%2C7%2C9" },
        { "r30", "100%2C80%2C85%2C65%2C0%2C150%2C210%2C85px%2C65px%200%2C0%2C85%2C200%200%2C200%2C150%2C10%2078%2C"
          "56%2C7%2C9" },
        { "r31", "100%2C80%2C85%2C65%2C0%2C150%2C210%2C85px%2C65px%200%2C0%2C85%2C200%200%2C200%2C150%2C10%2078%2C"
          "56%2C7%2C9" },
        { "r32", "100%2C80%2C0%2C65%2C0%2C150%2C210%2C0px%2C65px%200%2C0%2C0%2C200%200%2C200%2C150%2C10%20-7%2C56%"
          "2C7%2C9" },
        { "r33", "100%2C80%2C92%2C65%2C0%2C150%2C210%2C92px%2C65px%200%2C0%2C92%2C200%200%2C200%2C150%2C10%2085%2C"
          "56%2C7%2C9" },
        { "r34", "100%2C80%2C92%2C65%2C0%2C150%2C210%2C92px%2C65px%200%2C0%2C92%2C200%200%2C200%2C150%2C10%2085%2C"
          "56%2C7%2C9" },
        { "r35", "100%2C80%2C92%2C65%2C0%2C150%2C210%2C92px%2C65px%200%2C0%2C92%2C200%200%2C200%2C150%2C10%2085%2C"
          "56%2C7%2C9" },
        { "r36", "100%2C80%2C85%2C65%2C0%2C150%2C210%2C85px%2C65px%200%2C0%2C85%2C200%200%2C200%2C150%2C10%2078%2C"
          "56%2C7%2C9" },
        { "r37", "100%2C80%2C85%2C65%2C0%2C150%2C210%2C85px%2C65px%200%2C0%2C85%2C200%200%2C200%2C150%2C10%2078%2C"
          "56%2C7%2C9" },
        { "r38", "100%2C80%2C97%2C65%2C0%2C150%2C210%2C97px%2C65px%200%2C0%2C97%2C200%200%2C200%2C150%2C10%2090%2C"
          "56%2C7%2C9" },
        { "r39", "100%2C80%2C85%2C65%2C0%2C150%2C210%2C85px%2C65px%200%2C0%2C85%2C200%200%2C200%2C150%2C10%2078%2C"
          "56%2C7%2C9" },
        { "r40", "153%2C50%2C150%2C50%2C0%2C150%2C210%2C150px%2C50px%200%2C0%2C150%2C200%200%2C200%2C150%2C10%2014"
          "3%2C41%2C7%2C9" },
        { "w", "1280%2C1272%2C714%2C1272%2C2000%2C1272%2C1272%201263%2C705%2C9%2C9%200%2C0%2C2000%2C5%7C1280%2C1"
          "272%2C714%2C1272%2C2000%2C1272%2C1272%201263%2C705%2C9%2C9%200%2C0%2C2000%2C5%7C1280%2C1272%2C71"
          "4%2C1272%2C2000%2C1272%2C1272%201263%2C705%2C9%2C9%200%2C0%2C2000%2C5%7C1280%2C1272%2C714%2C1272"
          "%2C2000%2C1272%2C1272%201263%2C705%2C9%2C9%200%2C0%2C2000%2C5%7C1280%2C1280%2C720%2C1280%2C2000%"
          "2C1280%2C1280%201271%2C711%2C9%2C9%200%2C0%2C2000%2C5%7C1280%2C1280%2C720%2C1280%2C2000%2C1280%2"
          "C1280%201271%2C711%2C9%2C9%200%2C0%2C2000%2C5%7C1280%2C1275%2C705%2C1275%2C2000%2C1275%2C1275%20"
          "1266%2C696%2C9%2C9%200%2C0%2C2000%2C5%7C1280%2C1275%2C705%2C1275%2C2000%2C1275%2C1275%201266%2C6"
          "96%2C9%2C9%200%2C0%2C2000%2C5%7C1280%2C1270%2C710%2C1270%2C2000%2C1270%2C1270%201261%2C701%2C9%2"
          "C9%200%2C0%2C2000%2C5%7C1280%2C1270%2C710%2C1270%2C2000%2C1270%2C1270%201261%2C701%2C9%2C9%200%2"
          "C0%2C2000%2C5%7C1280%2C1265%2C705%2C1265%2C2000%2C1265%2C1265%201256%2C696%2C9%2C9%200%2C0%2C200"
          "0%2C5%7C1280%2C1275%2C705%2C1275%2C2000%2C1275%2C1275%201266%2C696%2C9%2C9%200%2C0%2C2000%2C5%7C"
          "1280%2C1280%2C705%2C1280%2C2000%2C1280%2C1280%201271%2C696%2C9%2C9%200%2C0%2C2000%2C5" },
        { "g", "8px%2Crgb(255%2C%200%2C%200)%2Crgba(0%2C%200%2C%200%2C%200)%2Cinline%7Cauto%2Crgb(0%2C%200%2C%20"
          "0)%2Crgb(255%2C%200%2C%200)%2Cinline%7Cauto%2Crgb(0%2C%200%2C%200)%2Crgba(0%2C%200%2C%200%2C%200"
          ")%2Cinline" },
        { "s", "true%2Ctrue%2Ctrue%2Ctrue%2Ctrue%2Ctrue%2Ctrue%2Cfalse%2Cfalse" },
    };
    static char name[COUNTOF(R)][64], addr[COUNTOF(R)][64], msg[COUNTOF(R)][800], got[700];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "webkitscrollbar-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/wk/%s", R[i][0]);
        if (!param_value_only_undriven(js, addr[i], "v", R[i][1])) {
            param_undriven_values(js, addr[i], "v", got, sizeof got);
            snprintf(msg[i], sizeof msg[i], "is not Chrome's: `%s`", got);
            fold_row(&t, &w, 0, msg[i]);
        }
        rows[i] = (Probe){ name[i], t, "/api/wk/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
    {
        const char *why = NULL;
        int fetched = 1;

        fold_row(&fetched, &why, webkitscrollbar_asked("button") && webkitscrollbar_asked("thumb") && webkitscrollbar_asked("corner"),
                 "an image of a bar's part Chrome asks for was not asked for");
        fold_row(&fetched, &why, !webkitscrollbar_asked("none") && !webkitscrollbar_asked("hover"),
                 "an image of a bar's part Chrome does not ask for was asked for");
        {
            const Probe image[] = { { "webkitscrollbar-images", fetched, "/api/wk/button", SESS_EXPLORE, why } };

            probes_append(tab, n, image, (int)COUNTOF(image));
        }
    }
}

TF_ROWS(probes_webkitscrollbar);
