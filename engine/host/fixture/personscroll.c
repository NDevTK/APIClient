#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/dom/document.h"
#include "solver/engine.h"
#include "fixture/personscroll.h"

static int g_psc_handed;

/* Hands the page's world the person's acts once its document has loaded. */
static void personscroll_act(JSContext *ctx) {
    if (g_psc_handed || !tf_seen_line("https://x.test/api/psc-loaded", PENDING_PINNED_NO, NULL)) return;
    for (size_t i = 0; i < COUNTOF(PERSONSCROLL_ACTS); i++) engine_person_pointer(document_doc(ctx), &PERSONSCROLL_ACTS[i]);
    g_psc_handed = 1;
}

/* The rows of the `personscroll` document (fixture/personscroll.h), one a press. */
static void probes_personscroll(const char *js, Probe *tab, int *n) {
    static const char *const R[][2] = {
        { "1", "mousedown%3Ai%20pointerup%3Ai%20mouseup%3Ai%20click%3Ai%20pointermove%3As%20mousemove%3As%20pointerd"
          "own%3As%200%2C0%200%2C0%200%2C0%200%2C0%20i%20%5B%5D" },
        { "2", "mousedown%3As%20pointerup%3As%20mouseup%3As%20pointermove%3As%20mousemove%3As%20pointerdown%3As%2019"
          "5%2C0%200%2C0%200%2C0%200%2C0%20i%20%5B%5D" },
        { "3", "mousedown%3As%20pointerup%3As%20mouseup%3As%20pointermove%3As%20mousemove%3As%20pointerdown%3As%2015"
          "5%2C0%200%2C0%200%2C0%200%2C0%20i%20%5B%5D" },
        { "4", "mousedown%3As%20pointerup%3As%20mouseup%3As%20pointermove%3As%20mousemove%3As%20pointerdown%3As%200%"
          "2C0%200%2C0%200%2C0%200%2C0%20i%20%5B%5D" },
        { "5", "mousedown%3As%20pointerup%3As%20mouseup%3As%20pointermove%3As%20mousemove%3As%20pointerdown%3As%2010"
          "1%2C0%200%2C0%200%2C0%200%2C0%20i%20%5B%5D" },
        { "6", "mousedown%3As%20pointerup%3As%20mouseup%3As%20pointermove%3As%20mousemove%3As%20pointerdown%3As%2014"
          "1%2C0%200%2C0%200%2C0%200%2C0%20i%20%5B%5D" },
        { "7", "mousedown%3As%20pointerup%3As%20mouseup%3As%20pointermove%3As%20mousemove%3As%20pointerdown%3As%2067"
          "%2C0%200%2C0%200%2C0%200%2C0%20i%20%5B%5D" },
        { "8", "mousedown%3As%20contextmenu%3As%20pointerup%3As%20mouseup%3As%20pointermove%3As%20mousemove%3As%20po"
          "interdown%3As%2067%2C0%200%2C0%200%2C0%200%2C0%20i%20%5B%5D" },
        { "9", "mousedown%3As%20pointerup%3As%20mouseup%3As%20pointermove%3As%20mousemove%3As%20pointerdown%3As%2067"
          "%2C58%200%2C0%200%2C0%200%2C0%20i%20%5B%5D" },
        { "10", "mousedown%3As%20pointerup%3As%20mouseup%3As%20pointermove%3As%20mousemove%3As%20pointerdown%3As%2067"
          "%2C29%200%2C0%200%2C0%200%2C0%20i%20%5B%5D" },
        { "11", "mousedown%3As%20pointerup%3As%20mouseup%3As%20pointermove%3As%20mousemove%3As%20pointerdown%3As%2067"
          "%2C69%200%2C0%200%2C0%200%2C0%20i%20%5B%5D" },
        { "12", "mousedown%3As%20pointerup%3As%20mouseup%3As%20pointermove%3Ar%20mousemove%3Ar%20pointerdown%3Ar%2067"
          "%2C29%200%2C0%200%2C0%200%2C0%20i%20%5B%5D" },
        { "13", "mousedown%3Ar%20pointerup%3Ar%20mouseup%3Ar%20pointermove%3Ar%20mousemove%3Ar%20pointerdown%3Ar%2067"
          "%2C29%200%2C-51%200%2C0%200%2C0%20i%20%5B%5D" },
        { "14", "mousedown%3Ar%20pointerup%3Ar%20mouseup%3Ar%20pointermove%3Ar%20mousemove%3Ar%20pointerdown%3Ar%2067"
          "%2C29%2078%2C-51%200%2C0%200%2C0%20i%20%5B%5D" },
        { "15", "mousedown%3Ar%20pointerup%3Ar%20mouseup%3Ar%20pointermove%3Ar%20mousemove%3Ar%20pointerdown%3Ar%2067"
          "%2C29%200%2C-51%200%2C0%200%2C0%20i%20%5B%5D" },
        { "16", "mousedown%3Ar%20pointerup%3Ar%20mouseup%3Ar%20pointermove%3Ap%20mousemove%3Ap%20pointerdown%3Ap%2067"
          "%2C29%20128%2C-51%200%2C0%200%2C0%20i%20%5B%5D" },
        { "17", "mousedown%3Ap%20pointerup%3Ap%20mouseup%3Ap%20pointermove%3Ahtml%20mousemove%3Ahtml%20pointerdown%3A"
          "html%2067%2C29%20128%2C-51%20101%2C0%200%2C0%20i%20%5B%5D" },
        { "18", "pointerup%3Ahtml%20pointermove%3Ahtml%20mousemove%3Ahtml%20pointerdown%3Ahtml%2067%2C29%20128%2C-51%"
          "20101%2C0%200%2C292%20i%20%5B%5D" },
        { "19", "mousedown%3Ahtml%20pointerup%3Ahtml%20mouseup%3Ahtml%20pointermove%3Ahtml%20mousemove%3Ahtml%20point"
          "erdown%3Ahtml%2067%2C29%20128%2C-51%20101%2C0%200%2C332%20i%20%5B%5D" },
        { "20", "mousedown%3Ahtml%20pointerup%3Ahtml%20mouseup%3Ahtml%20pointermove%3Ahtml%20mousemove%3Ahtml%20point"
          "erdown%3Ahtml%2067%2C29%20128%2C-51%20101%2C0%200%2C962%20i%20%5B%5D" },
        { "21", "pointerup%3Ahtml%20pointermove%3Ahtml%20mousemove%3Ahtml%20pointerdown%3Ahtml%2067%2C29%20128%2C-51%"
          "20101%2C0%200%2C922%20i%20%5B%5D" },
        { "22", "mousedown%3Ahtml%20pointerup%3Ahtml%20mouseup%3Ahtml%20pointermove%3Abody%20mousemove%3Abody%20point"
          "erdown%3Abody%2067%2C29%20128%2C-51%20101%2C0%200%2C292%20i%20%5B%5D" },
        { "23", "mousedown%3Abody%20blur%3Ai%20pointerup%3Abody%20mouseup%3Abody%20click%3Abody%20pointermove%3Abody%"
          "20mousemove%3Abody%20pointerdown%3Abody%2067%2C29%20128%2C-51%20101%2C0%200%2C292%20body%20%5B%5D" },
    };
    static char name[COUNTOF(R)][32], addr[COUNTOF(R)][32];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "personscroll-%s", R[i][0]);
        snprintf(addr[i], sizeof addr[i], "/api/psc/%s", R[i][0]);
        fold_row(&t, &w, g_psc_handed, "NOT REACHED: the document never loaded, so the person's acts were never handed");
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i][1]),
                 "what the acts before this press did is not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/psc/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_personscroll);
TF_HOST(personscroll, .docs = TF_HOST_DOCS("personscroll"), .person_world = true, .act = personscroll_act);
