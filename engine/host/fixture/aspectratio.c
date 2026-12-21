#include "test_forced_rows.h"
#include "fixture/aspectratio.h"

/* The first few of `want`'s elements whose border box `url` did not report, or whose reported one differs, into `buf`:
   the row's diagnostic. True where there are none. */
static bool ar_section_ok(const char *js, const char *url, const AspectRatioWant *want, size_t n, char *buf,
                          size_t size)
{
    size_t i, at = 0;
    bool ok = true;

    buf[0] = '\0';
    for (i = 0; i < n; i++) {
        EmittedRec r[EMITTED_REC_MAX];
        const char *v = NULL, *b = "";
        size_t len = 0;

        if (param_value_is(js, url, want[i].key, want[i].want)) continue;
        ok = false;
        if (at + 1 >= size) continue;
        if (emitted_records(js, url, r, EMITTED_REC_MAX) > 0) v = param_values_in(&r[0], want[i].key);
        if (v != NULL) (void)param_value_next(v, &b, &len);
        at += (size_t)snprintf(buf + at, size - at, "%s%s is %.*s in place of %s", at != 0 ? "; " : "", want[i].key,
                               (int)len, b, want[i].want);
        if (at >= size) at = size - 1;
    }
    return ok;
}

/* The rows of the `aspectratio` document (fixture/aspectratio.h). aspect-ratio-layout: the grammar, the computed
   value and every built layout arm, as Chrome 155 reads them. aspect-ratio-flex: flex items sized through their
   ratio on both axes of both container directions. aspect-ratio-grid: grid items sized through theirs under each
   self-alignment. aspect-ratio-replaced: replaced elements whose `aspect-ratio` replaces their natural ratio, or gives
   them one. aspect-ratio-abs, aspect-ratio-contribution and aspect-ratio-table: absolutely positioned boxes, a
   containing block's intrinsic sizes over children with a ratio, and table boxes. aspect-ratio-fork: after a fork,
   each world lays out its own arm. */
static void probes_aspectratio(const char *js, Probe *tab, int *n) {
    const char *fk_why = NULL;
    int fk_tt = 1;

    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/aspectratiofork", "r", "W"),
             "no world where the storage read pinned `w` laid out its own `2` as 200x100");
    fold_row(&fk_tt, &fk_why, param_value_is(js, "/api/aspectratiofork", "r", "A"),
             "no world on the other arm laid out its own `4 / 1` as 200x50");
    fold_row(&fk_tt, &fk_why, param_value_count(js, "/api/aspectratiofork", "r") == 2,
             "the fork did not end in exactly two worlds: a BAD world laid out another world's ratio or a stale "
             "size, or a world forked before the fork paragraph reached it");
    {
        static const struct { const char *name, *key; const AspectRatioWant *want; size_t n; } SECTIONS[] = {
            { "aspect-ratio-flex", "/api/aspectratioflex", ASPECTRATIO_FLEX, COUNTOF(ASPECTRATIO_FLEX) },
            { "aspect-ratio-grid", "/api/aspectratiogrid", ASPECTRATIO_GRID, COUNTOF(ASPECTRATIO_GRID) },
            { "aspect-ratio-replaced", "/api/aspectratioreplaced", ASPECTRATIO_REPLACED,
              COUNTOF(ASPECTRATIO_REPLACED) },
            { "aspect-ratio-abs", "/api/aspectratioabs", ASPECTRATIO_ABS, COUNTOF(ASPECTRATIO_ABS) },
            { "aspect-ratio-contribution", "/api/aspectratiocontrib", ASPECTRATIO_CONTRIB,
              COUNTOF(ASPECTRATIO_CONTRIB) },
            { "aspect-ratio-table", "/api/aspectratiotable", ASPECTRATIO_TABLE, COUNTOF(ASPECTRATIO_TABLE) },
        };
        static char why[COUNTOF(SECTIONS)][512];
        Probe rows[COUNTOF(SECTIONS) + 2] = {
            { "aspect-ratio-layout", page_verdict(js, "/api/aspectratio", "ASPECTRATIO"), "/api/aspectratio", SESS_EXPLORE },
            { "aspect-ratio-fork", fk_tt, "/api/aspectratiofork", SESS_EXPLORE, fk_why },
        };
        size_t i;

        for (i = 0; i < COUNTOF(SECTIONS); i++) {
            Probe *p = &rows[i + 2];

            p->name = SECTIONS[i].name;
            p->key = SECTIONS[i].key;
            p->sess = SESS_EXPLORE;
            p->ok = ar_section_ok(js, SECTIONS[i].key, SECTIONS[i].want, SECTIONS[i].n, why[i], sizeof why[i]);
            p->why = p->ok ? NULL : why[i];
        }
        probes_append(tab, n, rows, (int)COUNTOF(rows));
    }
}

TF_ROWS(probes_aspectratio);
