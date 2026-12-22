#include "test_forced_rows.h"
#include "core/frame/location_source.h"

/* The rows of the `pieceslice` document (fixture/pieceslice.h): a slice inside the fragment's piece of a
   concatenation is the fragment's own value, and a slice across both pieces is not. */
static void probes_pieceslice(const char *js, Probe *tab, int *n) {
    const char *pp_why = NULL, *pc_why = NULL;
    int pp_tt = 1, pc_tt = 1;
    char src[1024] = "", csrc[1024] = "";
    int has = s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, src, sizeof src);
    int chas = s_rooted_source(js, "innerHTML", "document.cookie", csrc, sizeof csrc);

    fold_row(&pp_tt, &pp_why, has,
             "NOT REACHED: no innerHTML @S record's source is rooted in the fragment, so the slice inside its "
             "piece answered a derivation over the whole concatenation");
    fold_row(&pp_tt, &pp_why, has && s_stage(js, "innerHTML", src) == S_FIRED, "the fragment's slice fired no PoC");
    fold_row(&pp_tt, &pp_why, has && s_field(js, "innerHTML", src, "\"deliveryPrefix\":\"#\""),
             "the fragment's slice does not state its delivery through `#`");
    fold_row(&pp_tt, &pp_why, has && !s_field(js, "innerHTML", src, "\"precondition\""),
             "the fragment's slice is labelled with a precondition, so the cookie's piece reached its root");
    /* `psSplit`: the split element inside the fragment's piece is the fragment's own derivation, `.slice(2)`. */
    char ssrc[1024];
    const char *sp_why = NULL;
    int sp_tt = 1;
    int shas = s_rooted_source(js, "innerHTML", "slice(2)", ssrc, sizeof ssrc);

    fold_row(&sp_tt, &sp_why, shas,
             "NOT REACHED: no innerHTML @S record's source is the second fragment read, so the split element "
             "inside its piece was not answered by that piece");
    fold_row(&sp_tt, &sp_why, shas && !strstr(ssrc, "split") && !strstr(ssrc, "document.cookie"),
             "the split element's source is a derivation over the whole jar string rather than the fragment's");
    fold_row(&sp_tt, &sp_why, shas && s_stage(js, "innerHTML", ssrc) == S_FIRED, "the split element fired no PoC");
    fold_row(&sp_tt, &sp_why, shas && !s_field(js, "innerHTML", ssrc, "\"precondition\""),
             "the split element is labelled with a precondition, so the cookie's piece reached its root");
    fold_row(&pc_tt, &pc_why, chas, "NOT REACHED: no innerHTML @S record's source is rooted in the cookie string");
    fold_row(&pc_tt, &pc_why, chas && s_field(js, "innerHTML", csrc, "\"precondition\""),
             "the slice across both pieces is not labelled with the cookie's precondition");
    /* `cookieconst`: a constant-set cookie read back is the page's own bytes, so its write makes no @S record. */
    const char *cr_why = NULL, *cn_why = NULL;
    int cr_tt = 1, cn_tt = 1;

    fold_row(&cr_tt, &cr_why, !!strstr(js, "\"/api/cc-read\""),
             "NOT REACHED: there is no /api/cc-read record, so the constant-set cookie was not read back");
    fold_row(&cn_tt, &cn_why, !!strstr(js, "\"/api/cc-read\""),
             "NOT REACHED: there is no /api/cc-read record, so the constant-set cookie was not read back");
    const char *cn_key;
    fold_row(&cn_tt, &cn_why, !s_entry(js, NULL, "innerHTML", "", 0, &cn_key),
             "a constant-set cookie read back reached innerHTML as an unknown, so the page's own bytes carried a "
             "provenance");
    /* RFC 6265bis-22 §5.6/§5.7 over cookieStore.getAll()'s concrete names; each row reads the other value
       absent too, so a forked flag cannot pass. */
    const char *bis_why[4] = { NULL, NULL, NULL, NULL };
    int bis_tt[4] = { 1, 1, 1, 1 };
    static const char *const bis_param[4] = { "bare", "hostok", "hostbad", "ctl" };
    static const int bis_want[4] = { 1, 1, 0, 0 };
    for (int b = 0; b < 4; b++) {
        fold_row(&bis_tt[b], &bis_why[b], !!strstr(js, "\"/api/cc-bis\""),
                 "NOT REACHED: there is no /api/cc-bis record, so cookieStore.getAll() never settled");
        fold_row(&bis_tt[b], &bis_why[b],
                 param_value_is(js, "/api/cc-bis", bis_param[b], bis_want[b] ? "true" : "false") &&
                 param_value_count_of(js, "/api/cc-bis", bis_param[b], bis_want[b] ? "false" : "true") == 0,
                 "the jar stored or ignored this cookie against RFC 6265bis-22 §5.6/§5.7");
    }
    const Probe rows[] = {
        { "cc-read", cr_tt, "/api/cc-read", SESS_EXPLORE, cr_why },
        { "cc-no-attacker-root", cn_tt, "'ccView'", SESS_EXPLORE, cn_why },
        { "cc-bis-nameless", bis_tt[0], "/api/cc-bis", SESS_EXPLORE, bis_why[0] },
        { "cc-bis-host-ok", bis_tt[1], "/api/cc-bis", SESS_EXPLORE, bis_why[1] },
        { "cc-bis-host-refused", bis_tt[2], "/api/cc-bis", SESS_EXPLORE, bis_why[2] },
        { "cc-bis-ctl-refused", bis_tt[3], "/api/cc-bis", SESS_EXPLORE, bis_why[3] },
        { "ps-piece-poc", pp_tt, "'psView'", SESS_EXPLORE, pp_why },
        { "ps-cross-precondition", pc_tt, "'psCross'", SESS_EXPLORE, pc_why },
        { "ps-split-poc", sp_tt, "'psSplit'", SESS_EXPLORE, sp_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_pieceslice);
