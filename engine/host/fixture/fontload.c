#include "test_forced_rows.h"
#include "solver/engine.h"

/* Whether the fixture was shown a pending line for the font at `path`: under any provenance, or with
   `unforced` only on the page's own run (unpinned, and observed or derived), where the load is the page's act.
   A forced world that lays the text out asks again on its own register, and that line is graded forced. */
static int fontload_asked(const char *path, int unforced) {
    char url[96];
    int k = snprintf(url, sizeof url, "https://x.test/fonts/%s", path);

    CHECK(k > 0 && (size_t)k < sizeof url, "a font row's address did not fit its buffer");
    if (unforced)
        return tf_seen_line(url, PENDING_PINNED_NO, PENDING_PROVENANCE_OBSERVED) ||
               tf_seen_line(url, PENDING_PINNED_NO, PENDING_PROVENANCE_DERIVED);
    return tf_seen_line(url, PENDING_PINNED_NO, NULL) || tf_seen_line(url, PENDING_PINNED_YES, NULL);
}

/* The rows of the `fontload` document (fixture/fontload.h): which `@font-face` resources text layout
   requests, each against Chrome 153's requests for the same markup. A request is read off the pending lines
   the fixture's zone was shown: a load row on the page's unforced run, a never row under every provenance. */
static void probes_fontload(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *path, *why; } LOADS[] = {
        { "font-load-composite", "fl-comp-latin.woff2",
          "css-fonts-4 §5.2: the face whose unicode-range includes the text's characters was not requested" },
        { "font-load-format", "fl-fmt.ttf",
          "css-fonts-4 §4.3.3: the src item after one with an unknown format hint was not requested" },
        { "font-load-sheet-relative", "fl-ext.woff2",
          "css-values-4 §4.5.4: a linked sheet's relative font address was not requested resolved against the "
          "sheet's location" },
        { "font-load-painted", "fl-paint.woff2",
          "css-fonts-4 §5.2: a face used by text no script measures was not requested, so update the "
          "rendering's layout did not start the load" },
        { "font-load-data", "fl-data.woff2",
          "css-fonts-4 §5.2: a face whose range holds only the character a timer wrote into a text was not requested at "
          "the next frame" },
        { "font-weight-normal", "fl-w-400.woff2",
          "css-fonts-4 §5.2: of a family's 400 and 700 faces, the 400 one was not requested for normal text" },
        { "font-weight-600", "fl-b-700.woff2",
          "css-fonts-4 §5.2: a desired weight over 500 checks heavier weights first, and the 700 face was not "
          "requested for weight 600" },
        { "font-style-italic", "fl-i-italic.woff2",
          "css-fonts-4 §5.2: the italic face was not requested for italic text" },
        { "font-same-style-later", "fl-o-second.woff2",
          "css-fonts-4 §5.2: of two rules of one style, the later one was not requested (reverse order of "
          "rule definition)" },
        { "font-same-style-earlier", "fl-o-first.woff2",
          "css-fonts-4 §5.2: a face whose resource is no font is treated as not present, and the earlier rule of its style was "
          "not requested" },
        { "font-weight-range", "fl-v-range.woff2",
          "css-fonts-4 §4.4: a face whose font-weight descriptor is the range `100 900` was not requested for "
          "weight 700" },
        { "font-width-condensed", "fl-s-condensed.woff2",
          "css-fonts-4 §5.2: the 75% face was not requested for `font-stretch: condensed` text" },
        { "font-weight-auto-bold", "fl-a-700.woff2",
          "css-fonts-4 §5.2: the 700 face was not requested for bold text beside a face with no weight "
          "descriptor" },
    };
    static const struct { const char *row, *path, *why; } NEVER[] = {
        { "font-unused", "fl-unused.woff2",
          "css-fonts-4 §4.8.1: a face no element's font-family names was requested" },
        { "font-display-none", "fl-none.woff2",
          "css-fonts-4 §4.8.1: a face named only by an element that generates no box was requested" },
        { "font-out-of-range", "fl-range.woff2",
          "css-fonts-4 §4.5: a face was requested for text outside its unicode-range" },
        { "font-composite-other", "fl-comp-cjk.woff2",
          "css-fonts-4 §4.5: the composite's face whose range holds none of the text was requested" },
        { "font-installed-first", "fl-inst.woff2",
          "css-fonts-4 §5.2: a face was requested behind an installed family that has the text's characters" },
        { "font-format-unknown", "fl-zebra.zeb",
          "css-fonts-4 §4.3.3: a src item whose format hint is unknown was requested" },
        { "font-space-only", "fl-space.woff2",
          "a face was requested for an element whose text is white space only, which Chrome 153 does not load" },
        { "font-weight-normal-other", "fl-w-700.woff2",
          "css-fonts-4 §5.2: the 700 face was requested for normal text whose family has a 400 face" },
        { "font-weight-600-other", "fl-b-400.woff2",
          "css-fonts-4 §5.2: the 400 face was requested for weight 600 text whose family has a 700 face" },
        { "font-style-italic-other", "fl-i-normal.woff2",
          "css-fonts-4 §5.2: the normal face was requested for italic text whose family has an italic face" },
        { "font-width-condensed-other", "fl-s-normal.woff2",
          "css-fonts-4 §5.2: the normal-width face was requested for condensed text whose family has a 75% "
          "face" },
        { "font-weight-auto-other", "fl-a-auto.woff2",
          "css-fonts-4 §5.2: the face with no weight descriptor was requested for bold text whose family "
          "has a 700 face" },
    };
    enum { NL = COUNTOF(LOADS), NN = COUNTOF(NEVER) };
    Probe rows[1 + NL + NN];
    const char *why[1 + NL + NN] = { NULL };
    int tt[1 + NL + NN], reached = !!strstr(js, "\"/api/fontload\""), i;

    /* The used face: requested on the unforced run, and the script that measured its text ran on. */
    tt[0] = 1;
    fold_row(&tt[0], &why[0], reached,
             "NOT REACHED: there is no /api/fontload record, so the document aborted before its fetch");
    fold_row(&tt[0], &why[0], fontload_asked("fl-used.woff2", 1),
             "css-fonts-4 §5.2: the face visible text uses was not requested on the page's unforced run");
    rows[0] = (Probe){ "font-load-used", tt[0], "/api/fontload", SESS_EXPLORE, why[0] };
    for (i = 0; i < NL; i++) {
        tt[1 + i] = 1;
        fold_row(&tt[1 + i], &why[1 + i], reached,
                 "NOT REACHED: there is no /api/fontload record, so the document aborted before its fetch");
        fold_row(&tt[1 + i], &why[1 + i], fontload_asked(LOADS[i].path, 1), LOADS[i].why);
        rows[1 + i] = (Probe){ LOADS[i].row, tt[1 + i], "/api/fontload", SESS_EXPLORE, why[1 + i] };
    }
    /* A never row holds only once the used face was requested: with no load at all it would be vacuous. */
    for (i = 0; i < NN; i++) {
        int k = 1 + NL + i;

        tt[k] = 1;
        fold_row(&tt[k], &why[k], reached && fontload_asked("fl-used.woff2", 1),
                 "NOT REACHED: the used face was never requested, so nothing shows this document's fonts load");
        fold_row(&tt[k], &why[k], !fontload_asked(NEVER[i].path, 0), NEVER[i].why);
        rows[k] = (Probe){ NEVER[i].row, tt[k], "/api/fontload", SESS_EXPLORE, why[k] };
    }
    probes_append(tab, n, rows, 1 + NL + NN);
}

TF_ROWS(probes_fontload);
