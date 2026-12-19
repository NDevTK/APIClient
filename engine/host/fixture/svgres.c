#include "test_forced_rows.h"
#include "test_forced_host.h"

/* The (address, destination, mode) triples the zone was shown: a request's Fetch §2.2.5 destination and mode are
   on its pending line and not in the result document. */
typedef struct { char *url, *destination, *mode; } TfSeenRequest;
static TfSeenRequest *g_tf_seen_req;
static int g_tf_seen_req_n, g_tf_seen_req_cap;

static void tf_seen_request_note(const char *url, const char *destination, const char *mode) {
    for (int i = 0; i < g_tf_seen_req_n; i++)
        if (!strcmp(g_tf_seen_req[i].url, url) && !strcmp(g_tf_seen_req[i].destination, destination) &&
            !strcmp(g_tf_seen_req[i].mode, mode))
            return;
    if (g_tf_seen_req_n == g_tf_seen_req_cap) {
        g_tf_seen_req_cap = g_tf_seen_req_cap ? 2 * g_tf_seen_req_cap : 64;
        g_tf_seen_req = realloc(g_tf_seen_req, (size_t)g_tf_seen_req_cap * sizeof *g_tf_seen_req);
        CHECK(g_tf_seen_req != NULL, "the fixture could not grow its record of the requests it was shown");
    }
    g_tf_seen_req[g_tf_seen_req_n].url = strdup(url);
    g_tf_seen_req[g_tf_seen_req_n].destination = strdup(destination);
    g_tf_seen_req[g_tf_seen_req_n].mode = strdup(mode);
    CHECK(g_tf_seen_req[g_tf_seen_req_n].url && g_tf_seen_req[g_tf_seen_req_n].destination &&
          g_tf_seen_req[g_tf_seen_req_n].mode, "the fixture could not record a request it was shown");
    g_tf_seen_req_n++;
}

static void svgres_asked(const TfAsk *a) { tf_seen_request_note(a->abs, a->destination, a->mode); }

/* Whether a request whose address begins with `prefix` was shown, and, unless `destination` is NULL, with that
   destination and mode. */
static int tf_seen_request(const char *prefix, const char *destination, const char *mode) {
    for (int i = 0; i < g_tf_seen_req_n; i++)
        if (!strncmp(g_tf_seen_req[i].url, prefix, strlen(prefix)) &&
            (!destination || (!strcmp(g_tf_seen_req[i].destination, destination) &&
                              !strcmp(g_tf_seen_req[i].mode, mode))))
            return 1;
    return 0;
}

/* The rows of the `svgres` document (fixture/svgres.h): a `use` element's resource document is requested as
   Chrome 155 requests it and holds the load event, a paint server's template into another document is not
   requested, and the cells paint as Chrome 155 paints them. */
static void probes_svgres(const char *js, Probe *tab, int *n) {
    static const char *const CELL[][3] = {
        { "a", "0000ff", "the use of the sprite's rect does not paint its #0000ff (§16.1.7.3's parse, then "
                         "§16.1.7.4 in the parsed document)" },
        { "b", "00ff00", "the use of a text/plain reply painted something; Chrome 155 parses none" },
        { "c", "00ff00", "the use of an empty reply painted something; §16.1.7.2 makes it an invalid reference" },
        { "d", "00ff00", "the use of an ID the sprite lacks painted something" },
        { "e", "ff00ff", "the rect filled with the sprite's gradient does not paint its #ff00ff" },
    };
    const char *why = NULL, *cwhy = NULL; int tt = 1, ct = 1;

    fold_row(&tt, &why, tf_seen_request("https://x.test/svgres/sprite.svg?v=1", NULL, NULL),
             "NOT REACHED: the use element's resource document was never requested (SVG 2 §16.1.7's processing "
             "time at its insertion steps, core/svg/svg_uri_reference.c)");
    fold_row(&tt, &why, tf_seen_request("https://x.test/svgres/sprite.svg?v=1", "image", "same-origin"),
             "the use element's resource document is not requested with destination `image` and mode "
             "`same-origin`, which Chrome 155 sends (Sec-Fetch-Dest image, Sec-Fetch-Mode same-origin)");
    fold_row(&tt, &why, param_value_only_undriven(js, "/api/svgres", "s", "loaded"),
             "at `load` the sprite's resource document is not loaded in some world: the use element's fetch "
             "did not delay its document's load event (SVG 2 §16.1.7's unresolved references of a "
             "structurally external element; Chrome 155 waits for it)");
    fold_row(&tt, &why, !tf_seen_request("https://x.test/svgres/template.svg", NULL, NULL),
             "a gradient's href template into another document was requested; Chrome 155 requests none");
    fold_row(&ct, &cwhy, param_undriven_count(js, "/api/svgres", "a", NULL) > 0,
             "NOT REACHED: no undriven /api/svgres record, so no frame painted after `load`");
    for (size_t i = 0; i < COUNTOF(CELL); i++)
        fold_row(&ct, &cwhy, param_value_only_undriven(js, "/api/svgres", CELL[i][0], CELL[i][1]), CELL[i][2]);
    const Probe rows[] = {
        { "svg-use-resource-document", tt, "/api/svgres", SESS_EXPLORE, why },
        { "svg-resource-document-paint", ct, "/api/svgres", SESS_EXPLORE, cwhy },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_svgres);
TF_HOST(svgres, .docs = TF_HOST_DOCS("svgres"), .asked = svgres_asked);
