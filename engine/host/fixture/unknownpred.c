#include <string.h>

#include "test_forced_rows.h"

/* The rows of the `unknownpred` document (fixture/unknownpred.h). */
static void probes_unknownpred(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *addr, *key, *want, *why; } R[] = {
        { "upred-integer", "/api/up/number", "i", "true", "Number.isInteger answered an unknown integer false" },
        { "upred-safe", "/api/up/number", "s", "true", "Number.isSafeInteger answered an unknown integer false" },
        { "upred-finite", "/api/up/number", "f", "true", "Number.isFinite answered an unknown number false" },
        { "upred-nan", "/api/up/number", "n", "false", "Number.isNaN over an unknown number lost its example" },
        { "upred-string", "/api/up/type", "i", "false", "a String's type did not decide Number.isInteger" },
        { "upred-view", "/api/up/type", "v", "false", "ArrayBuffer.isView over an unknown number lost its example" },
        { "upred-array", "/api/up/type", "a", "false", "a String's type did not decide Array.isArray" },
        { "upred-same", "/api/up/same", "w", "true", "Object.is answered an unknown and its example false" },
        { "upred-zero", "/api/up/same", "z", "false", "Object.is over an unknown and zero lost its example" },
        { "upred-self", "/api/up/same", "o", "true", "Object.is answered one unknown twice false" },
        { "upred-get", "/api/up/map", "g", "wide", "Map.prototype.get missed the record its key's example names" },
        { "upred-has", "/api/up/map", "h", "true", "Set.prototype.has missed the value its operand's example names" },
        { "upred-miss", "/api/up/map", "m", "false", "Set.prototype.has took a Number for a String" },
        { "upred-key", "/api/up/keys", "k", "true", "an unknown key was not found by its own example" },
        { "upred-delete", "/api/up/keys", "d", "true", "Set.prototype.delete missed the unknown it holds" },
        { "upred-size", "/api/up/keys", "n", "0", "Set.prototype.delete left the record it answered for" },
        { "upred-check", "/api/up/uuid", "ok", "1", "the page's own run threw where its value passes the check" },
    };
    Probe rows[COUNTOF(R) + 2];
    unsigned i;

    for (i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        fold_row(&t, &w, param_unforced_is(js, R[i].addr, R[i].key, R[i].want), R[i].why);
        rows[i] = (Probe){ R[i].row, t, "/api/up/", SESS_EXPLORE, w };
    }
    {
        const char *w = NULL;
        int t = 1;

        fold_row(&t, &w, param_value_is(js, "/api/up/uuid", "ok", "RangeError"),
                 "NOT REACHED: no world took the check's failing arm");
        rows[i] = (Probe){ "upred-fails", t, "/api/up/", SESS_EXPLORE, w };
    }
    {
        const char *w = NULL;
        int t = 1;

        fold_row(&t, &w, strstr(js, "\"/api/up/about\"") != NULL && strstr(js, "\"/api/up/admin\"") != NULL &&
                             strstr(js, "\"/api/up/home\"") != NULL,
                 "NOT REACHED: a route of a Map read by the fragment has no world that takes it");
        rows[i + 1] = (Probe){ "upred-routes", t, "/api/up/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_unknownpred);
