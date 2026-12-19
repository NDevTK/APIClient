#include "test_forced_rows.h"
#include "core/frame/window_message.h"

/* The rows of the `framemsg` document (fixture/framemsg.h). */
static void probes_framemsg(const char *js, Probe *tab, int *n) {
    char src[1024] = "";
    int has = s_rooted_source(js, "innerHTML", MESSAGE_DATA_SRC, src, sizeof src);
    size_t span = 0;
    const char *rec = has ? s_record(js, "innerHTML", src, &span) : NULL;
    const char *fr_why = NULL; int fr_tt = 1;
    fold_row(&fr_tt, &fr_why, !!strstr(js, "\"/api/fm-render\""),
             "NOT REACHED: there is no /api/fm-render record, so the listener's render arm never ran");
    const char *fs_why = NULL; int fs_tt = 1;
    fold_row(&fs_tt, &fs_why, has,
             "NOT REACHED: no innerHTML @S record carries a source rooted in message.data, so the listener was "
             "not reached as a cross-document message");
    const char *fp_why = NULL; int fp_tt = 1;
    fold_row(&fp_tt, &fp_why, has && s_stage(js, "innerHTML", src) == S_FIRED,
             "the innerHTML <- message.data search did not fire a PoC");
    fold_row(&fp_tt, &fp_why, has && s_field(js, "innerHTML", src, "\"delivery\":\"cross-document-message\""),
             "the PoC does not state a cross-document message delivery");
    /* The fire is verified under the message a sender posts: its act carries the composed data, whose `kind`
       the handler's gate demanded. */
    const char *fd_why = NULL; int fd_tt = 1;
    fold_row(&fd_tt, &fd_why, has && s_stage(js, "innerHTML", src) == S_FIRED,
             "NOT REACHED: the innerHTML <- message.data search fired no PoC to read a message act from");
    fold_row(&fd_tt, &fd_why, has && s_field(js, "innerHTML", src, "\"kind\":\"message\"") &&
                              s_field(js, "innerHTML", src, "\"kind\":\"render\""),
             "the PoC's message act carries no data whose `kind` is 'render' — the fire was not verified under the "
             "message its handler's gate demands");
    /* The negative half needs the record to state its route at all, or its silence would pass it. */
    const char *fc_why = NULL; int fc_tt = 1;
    fold_row(&fc_tt, &fc_why, has, "NOT REACHED: there is no message.data record to read a route from");
    fold_row(&fc_tt, &fc_why, rec && memmem(rec, span, "frame", 5) != NULL,
             "the PoC does not state that its message is posted through a frame embedding this page");
    fold_row(&fc_tt, &fc_why, !(rec && memmem(rec, span, "opener", 6) != NULL),
             "the PoC routes its message through an opener, but the page's opener policy is same-origin, so a "
             "cross-origin opener's handle to it is severed");
    /* The attack posts that message itself: a post step on the frame route, before any act of the person's,
       carrying the data the act states. */
    const char *fa_why = NULL; int fa_tt = 1;
    fold_row(&fa_tt, &fa_why, has && s_stage(js, "innerHTML", src) == S_FIRED,
             "NOT REACHED: the innerHTML <- message.data search fired no PoC to read an attack from");
    fold_row(&fa_tt, &fa_why, rec && memmem(rec, span, "{\"step\":\"post\",\"route\":\"frame\",\"origin\":", 40) &&
                              memmem(rec, span, "\"after\":0}", 10) != NULL,
             "the PoC's attack holds no post step on the frame route before the person's acts");
    const Probe rows[] = {
        { "fm-render", fr_tt, "/api/fm-render", SESS_EXPLORE, fr_why },
        { "fm-sink", fs_tt, "'fmOut'", SESS_EXPLORE, fs_why },
        { "fm-poc", fp_tt, "e.data.html", SESS_EXPLORE, fp_why },
        { "fm-poc-message", fd_tt, "e.data.kind === 'render'", SESS_EXPLORE, fd_why, .gate = "fm-poc" },
        { "fm-coop-route", fc_tt, "function fmOnMessage", SESS_EXPLORE, fc_why },
        { "fm-attack-post", fa_tt, "function fmOnMessage", SESS_EXPLORE, fa_why, .gate = "fm-poc" },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_framemsg);
