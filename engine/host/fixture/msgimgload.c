#include "test_forced_rows.h"

/* The rows of one image of the `msgimgload` document (fixture/msgimgload.h): `load` is its witness address,
   `member` the message member its binding keeps, `onload` its load listener's name. */
static void msgimgload_rows(const char *js, const char *load, const char *member, const char *onload,
                            const char *const names[5], Probe *tab, int *n) {
    char src[1024] = "", h[64];
    int has = s_rooted_source(js, "innerHTML", member, src, sizeof src);
    const char *why[5] = { NULL, NULL, NULL, NULL, NULL };
    int tt[5] = { 1, 1, 1, 1, 1 };

    snprintf(h, sizeof h, "\"handler\":\"%s\"", onload);
    fold_row(&tt[0], &why[0], param_value_is(js, load, "v", "initial"),
             "NOT REACHED: no witness of the load handler states `initial`, so no world ran the image's load before "
             "a message: the control is missing");
    fold_row(&tt[1], &why[1], cl_witness_without(js, load, "\"acts\":[]", "\"acts\":[{"),
             "no witness of the load handler states an empty act list: it ran only under a drive, so the image's "
             "own load task never fired it");
    fold_row(&tt[2], &why[2], param_value_is(js, load, "v", "stashed"),
             "NOT REACHED: no witness of the load handler states `stashed`, so no world delivered the attacker's "
             "message before the image's load task ran");
    fold_row(&tt[3], &why[3], has,
             "NOT REACHED: no innerHTML @S record's source is the kept message member, so the load handler never "
             "wrote attacker data");
    fold_row(&tt[4], &why[4], has && s_stage(js, "innerHTML", src) == S_FIRED,
             "the load handler's write of the kept message member fired no PoC");
    fold_row(&tt[4], &why[4], has && s_field(js, "innerHTML", src, "\"delivery\":\"cross-document-message\"") &&
             s_field(js, "innerHTML", src, "\"handler\":\"miMessage\""),
             "the PoC does not state the message delivery to miMessage");
    fold_row(&tt[4], &why[4], has && !s_field(js, "innerHTML", src, h),
             "the PoC states an act for the load listener, but the image's load is the page's own networking "
             "task, which no user act performs");
    const Probe rows[] = {
        { names[0], tt[0], "miMessage", SESS_EXPLORE, why[0] },
        { names[1], tt[1], "miMessage", SESS_EXPLORE, why[1] },
        { names[2], tt[2], "miMessage", SESS_EXPLORE, why[2] },
        { names[3], tt[3], "miMessage", SESS_EXPLORE, why[3] },
        { names[4], tt[4], "miMessage", SESS_EXPLORE, why[4], .gate = names[3] },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

/* The rows of the `msgimgload` document: each image's load writes a binding a message listener keeps, and the
   sink is tainted only in a world where the message is delivered before the image's load task. */
static void probes_msgimgload(const char *js, Probe *tab, int *n) {
    static const char *const script_img[5] = { "mi-load-first", "mi-load-own-task", "mi-msg-first", "mi-sink",
                                               "mi-poc" };
    static const char *const markup_img[5] = { "mi2-load-first", "mi2-load-own-task", "mi2-msg-first", "mi2-sink",
                                               "mi2-poc" };

    static const char *const preview_img[5] = { "mi3-load-first", "mi3-load-own-task", "mi3-msg-first",
                                                "mi3-sink", "mi3-poc" };
    /* One entry of the PoC's pinned sources (solve.c's gate_json writes each): the address base the key is read
       from is delivered too, as the head its path's facets compose (`url.query` beside it). */
    static const char *const pin[] = { "{\"source\":\"{location.search}[preview]\","
                                       "\"equals\":\"1\",\"delivery\":\"address\",\"deliveryPrefix\":\"?\","
                                       "\"deliveryKey\":\"preview\"}",
                                       "\"handler\":\"miMessage\"" };

    msgimgload_rows(js, "/api/mi-load", "}.v", "miOnLoad", script_img, tab, n);
    msgimgload_rows(js, "/api/mi-load2", "}.w", "miMarkupLoad", markup_img, tab, n);
    msgimgload_rows(js, "/api/mi-load3", "}.x", "miPreviewLoad", preview_img, tab, n);
    const char *pa_why = NULL, *pp_why = NULL;
    int pa_tt = 1, pp_tt = 1;
    fold_row(&pa_tt, &pa_why, !!strstr(js, "\"/api/mi-preview\""),
             "NOT REACHED: there is no /api/mi-preview record, so no flow took the arm where the query's `preview` "
             "is '1' and the third Image was never created");
    fold_row(&pp_tt, &pp_why, s_fired_stating(js, "innerHTML", pin, 2, NULL, NULL),
             "no fired innerHTML PoC states `{location.search}[preview]` equal to '1' with its address delivery "
             "beside the message to miMessage, so the third Image's sink states no route");
    const Probe rows[] = {
        { "mi3-preview-arm", pa_tt, "miMessage", SESS_EXPLORE, pa_why },
        { "mi3-poc-pinned", pp_tt, "miMessage", SESS_EXPLORE, pp_why, .gate = "mi3-sink" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_msgimgload);
