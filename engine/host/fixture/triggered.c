#include "test_forced_rows.h"

/* Whether every record of `url`, or with `some` one of them, states `part` and, where `also` is not NULL, holds `also`. */
static int part_is(const char *js, const char *url, const char *part, const char *also, int some) {
    char want[96], key[96];
    int n = 0;

    snprintf(want, sizeof want, "\"attackerPart\":{\"part\":\"%s\"", part);
    snprintf(key, sizeof key, "\"url\":\"%s\"", url);
    for (const char *p = js; (p = strstr(p, key)) != NULL; p++, n++) {
        const char *next = strstr(p + 1, "\"addressSpans\":"), *end = next ? strstr(next + 1, "\"addressSpans\":") : NULL;
        const char *at = strstr(p, want), *with = also ? strstr(p, also) : at;

        const int holds = at && with && !(end && (at > end || with > end));

        if (holds == some) return some;
    }
    return !some && n > 0;
}

/* The rows of the `triggered` document (fixture/triggered.h). */
static void probes_triggered(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *url, *part, *also, *why; int some; } ROW[] = {
        { "tr-message", "/api/tr-message", "triggered", "\"delivery\":\"cross-document-message\"",
          "NOT REACHED, or a request only a message sends does not read triggered by it" },
        { "tr-address", "/api/tr-address", "triggered", "\"delivery\":\"address\"",
          "NOT REACHED, or a request a parameter gates does not read triggered by it" },
        { "tr-load", "/api/tr-load", "opened", "\"victimAct\":false,\"triggers\":[]",
          "NOT REACHED, or a request the page's load sends too reads triggered" },
        { "tr-click", "/api/tr-click", "opened", "\"victimAct\":true,\"triggers\":[]",
          "NOT REACHED, or a request a person's click sends does not say so" },
        { "tr-both", "/api/tr-both", "triggered", "\"triggers\":[{\"victimAct\":true,",
          "NOT REACHED, or a request a click and a message send does not state both" },
        { "tr-message-proven", "/api/tr-message", "triggered", "{\"step\":\"post\",",
          "no run handed only the attacker's message sent the request", 1 },
        { "tr-address-proven", "/api/tr-address", "triggered", "\"verification\":\"verified\"",
          "no run handed only the attacker's address sent the request", 1 },
        { "tr-both-proven", "/api/tr-both", "triggered", "\"verification\":\"verified\"",
          "no run handed the message after the person's click sent the request", 1 },
        { "tr-never", "/api/tr-never", "unproven", "\"verification\":\"",
          "NOT REACHED, or a request no address of an attacker's sends reads triggered" },
    };
    Probe rows[COUNTOF(ROW)];

    for (size_t i = 0; i < COUNTOF(ROW); i++) {
        const int ok = part_is(js, ROW[i].url, ROW[i].part, ROW[i].also, ROW[i].some);

        rows[i] = (Probe){ ROW[i].row, ok, ROW[i].url, SESS_EXPLORE, ok ? NULL : ROW[i].why };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_triggered);
