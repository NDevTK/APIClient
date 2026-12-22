#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "solver/engine.h"
#include "fixture/personpointer.h"

/* Whether the person's acts were relayed to the exploring session of the `personpointer` document. */
static int g_pp_relayed;

/* The document's host acts, at each consultation of its exploring session: the person's world states its acts at once
   and ends, so no timeline waits on the person after them. */
static void personpointer_consult(JSContext *ctx) {
    (void)ctx;
    if (!tf_exploring() || g_pp_relayed) return;
    for (size_t i = 0; i < COUNTOF(TF_PERSONPOINTER_ACTS); i++) {
        const char *why = engine_person_act_relayed(TF_PERSONPOINTER_ACTS[i]);

        DCHECKF(why == NULL, "the fixture's relayed act was refused: %s", why ? why : "");
    }
    engine_person_world_ended();
    g_pp_relayed = 1;
}

/* Its exploring session re-executes a person's presented world. */
static void personpointer_begin(void) {
    if (tf_exploring()) engine_replays_person();
}

/* The rows of the `personpointer` document (fixture/personpointer.h), one an act, each event its type, target, related
   target, button and buttons, detail, movement, pressure, isPrimary, and the innermost `:hover` and `:active` elements.
   An undriven record is one the person's act made, where the tool's listener acts read driven. The leave's row is Blink's
   algorithm (EventHandler::HandleMouseLeaveEvent), which no DevTools input performs. */
static void probes_personpointer(const char *js, Probe *tab, int *n) {
    static const struct { const char *row, *url, *want, *why; } R[] = {
        { "pp-1-move", "/api/pp/50",
          "pout.html.b.-1/0.0.0/0.0.true.b.-_pover.b.html.-1/0.0.0/0.0.true.b.-_penter.body.html.-1/0.0.0/0.0.true.b.-_penter.a.html.-1/0.0.0/0.0.true.b.-_penter.b.html.-1/0.0.0/0.0.true.b.-_mout.html.b.0/0.0.0/0...b.-_mover.b.html.0/0.0.0/0...b.-_menter.body.html.0/0.0.0/0...b.-_menter.a.html.0/0.0.0/0...b.-_menter.b.html.0/0.0.0/0...b.-_pmove.b.-.-1/0.0.-550/-550.0.true.b.-_mmove.b.-.0/0.0.-550/-550...b.-",
          "the events of a move are not Chrome's" },
        { "pp-2-move", "/api/pp/55",
          "pmove.b.-.-1/0.0.5/2.0.true.b.-_mmove.b.-.0/0.0.5/2...b.-",
          "the events of a move are not Chrome's" },
        { "pp-3-move", "/api/pp/150",
          "pout.b.a.-1/0.0.0/0.0.true.a.-_pleave.b.a.-1/0.0.0/0.0.true.a.-_pover.a.b.-1/0.0.0/0.0.true.a.-_mout.b.a.0/0.0.0/0...a.-_mleave.b.a.0/0.0.0/0...a.-_mover.a.b.0/0.0.0/0...a.-_pmove.a.-.-1/0.0.95/98.0.true.a.-_mmove.a.-.0/0.0.95/98...a.-",
          "the events of a move are not Chrome's" },
        { "pp-4-move", "/api/pp/350",
          "pout.a.c.-1/0.0.0/0.0.true.c.-_pleave.a.c.-1/0.0.0/0.0.true.c.-_pover.c.a.-1/0.0.0/0.0.true.c.-_penter.c.a.-1/0.0.0/0.0.true.c.-_mout.a.c.0/0.0.0/0...c.-_mleave.a.c.0/0.0.0/0...c.-_mover.c.a.0/0.0.0/0...c.-_menter.c.a.0/0.0.0/0...c.-_pmove.c.-.-1/0.0.200/-100.0.true.c.-_mmove.c.-.0/0.0.200/-100...c.-",
          "the events of a move are not Chrome's" },
        { "pp-5-press", "/api/pp/351",
          "pdown.c.-.0/1.0.0/0.0.true.c.c_mdown.c.-.0/1.1.0/0...c.c",
          "the events of a press are not Chrome's" },
        { "pp-6-move", "/api/pp/151",
          "pout.c.a.-1/1.0.0/0.0.true.a.c_pleave.c.a.-1/1.0.0/0.0.true.a.c_pover.a.c.-1/1.0.0/0.0.true.a.c_penter.a.c.-1/1.0.0/0.0.true.a.c_mout.c.a.0/1.0.0/0...a.c_mleave.c.a.0/1.0.0/0...a.c_mover.a.c.0/1.0.0/0...a.c_menter.a.c.0/1.0.0/0...a.c_pmove.a.-.-1/1.0.-200/101.0.true.a.c_mmove.a.-.0/1.0.-200/101...a.c",
          "the events of a move are not Chrome's" },
        { "pp-7-release", "/api/pp/152",
          "pup.a.-.0/0.0.0/0.0.true.a.-_mup.a.-.0/0.1.0/0...a.-_click.body.-.0/0.1.0/0.0.false.a.-",
          "the events of a release are not Chrome's" },
        { "pp-8-move", "/api/pp/352",
          "pout.a.c.-1/0.0.0/0.0.true.c.-_pleave.a.c.-1/0.0.0/0.0.true.c.-_pover.c.a.-1/0.0.0/0.0.true.c.-_penter.c.a.-1/0.0.0/0.0.true.c.-_mout.a.c.0/0.0.0/0...c.-_mleave.a.c.0/0.0.0/0...c.-_mover.c.a.0/0.0.0/0...c.-_menter.c.a.0/0.0.0/0...c.-_pmove.c.-.-1/0.0.200/-101.0.true.c.-_mmove.c.-.0/0.0.200/-101...c.-",
          "the events of a move are not Chrome's" },
        { "pp-9-press", "/api/pp/353",
          "pdown.c.-.0/1.0.0/0.0.true.c.c_mdown.c.-.0/1.1.0/0...c.c",
          "the events of a press are not Chrome's" },
        { "pp-10-move", "/api/pp/153",
          "gotpcapture.c.-.-1/1.0.0/0.0.true.c.c_pmove.c.-.-1/1.0.-200/103.0.true.c.c_mmove.c.-.0/1.0.-200/103...c.c",
          "the events of a move are not Chrome's" },
        { "pp-11-release", "/api/pp/154",
          "pup.c.-.0/0.0.0/0.0.true.c.-_mup.c.-.0/0.1.0/0...c.-_lostpcapture.c.-.0/0.0.0/0.0.true.a.-_click.c.-.0/0.1.0/0.0.false.a.-_pout.c.a.0/0.0.0/0.0.true.a.-_pleave.c.a.0/0.0.0/0.0.true.a.-_pover.a.c.0/0.0.0/0.0.true.a.-_penter.a.c.0/0.0.0/0.0.true.a.-_mout.c.a.0/0.0.0/0...a.-_mleave.c.a.0/0.0.0/0...a.-_mover.a.c.0/0.0.0/0...a.-_menter.a.c.0/0.0.0/0...a.-",
          "the events of a release are not Chrome's" },
        { "pp-12-move", "/api/pp/354",
          "pout.a.c.-1/0.0.0/0.0.true.c.-_pleave.a.c.-1/0.0.0/0.0.true.c.-_pover.c.a.-1/0.0.0/0.0.true.c.-_penter.c.a.-1/0.0.0/0.0.true.c.-_mout.a.c.0/0.0.0/0...c.-_mleave.a.c.0/0.0.0/0...c.-_mover.c.a.0/0.0.0/0...c.-_menter.c.a.0/0.0.0/0...c.-_pmove.c.-.-1/0.0.200/-103.0.true.c.-_mmove.c.-.0/0.0.200/-103...c.-",
          "the events of a move are not Chrome's" },
        { "pp-13-press", "/api/pp/355",
          "pdown.c.-.0/1.0.0/0.0.true.c.c",
          "the events of a press are not Chrome's" },
        { "pp-14-move", "/api/pp/356",
          "pmove.c.-.-1/1.0.1/0.0.true.c.c",
          "the events of a move are not Chrome's" },
        { "pp-15-release", "/api/pp/357",
          "pup.c.-.0/0.0.0/0.0.true.c.-_click.c.-.0/0.1.0/0.0.false.c.-",
          "the events of a release are not Chrome's" },
        { "pp-16-press", "/api/pp/358",
          "pdown.c.-.0/1.0.0/0.0.true.c.c_mdown.c.-.0/1.2.0/0...c.c",
          "the events of a press are not Chrome's" },
        { "pp-17-release", "/api/pp/359",
          "pup.c.-.0/0.0.0/0.0.true.c.-_mup.c.-.0/0.2.0/0...c.-_click.c.-.0/0.2.0/0.0.false.c.-_dblclick.c.-.0/0.2.0/0...c.-",
          "the events of a release are not Chrome's" },
        { "pp-18-press", "/api/pp/360",
          "pdown.c.-.2/2.0.0/0.0.true.c.c_mdown.c.-.2/2.1.0/0...c.c_contextmenu.c.-.2/2.0.0/0.0.false.c.c",
          "the events of a press are not Chrome's" },
        { "pp-19-release", "/api/pp/361",
          "pup.c.-.2/0.0.0/0.0.true.c.-_mup.c.-.2/0.1.0/0...c.-_auxclick.c.-.2/0.1.0/0.0.false.c.-",
          "the events of a release are not Chrome's" },
        { "pp-20-press", "/api/pp/362",
          "pdown.c.-.0/1.0.0/0.0.true.c.c_mdown.c.-.0/1.1.0/0...c.c",
          "the events of a press are not Chrome's" },
        { "pp-21-press", "/api/pp/363",
          "pmove.c.-.2/3.0.0/0.0.true.c.c_mdown.c.-.2/3.1.0/0...c.c_contextmenu.c.-.2/3.0.0/0.0.false.c.c",
          "the events of a press are not Chrome's" },
        { "pp-22-release", "/api/pp/364",
          "pmove.c.-.2/1.0.0/0.0.true.c.-_mup.c.-.2/1.1.0/0...c.-_auxclick.c.-.2/1.1.0/0.0.false.c.-",
          "the events of a release are not Chrome's" },
        { "pp-23-release", "/api/pp/365",
          "pup.c.-.0/0.0.0/0.0.true.c.-_mup.c.-.0/0.0.0/0...c.-",
          "the events of a release are not Chrome's" },
        { "pp-24-move", "/api/pp/330",
          "pout.c.q.-1/0.0.0/0.0.true.q.-_pleave.c.q.-1/0.0.0/0.0.true.q.-_pover.q.c.-1/0.0.0/0.0.true.q.-_penter.q.c.-1/0.0.0/0.0.true.q.-_mout.c.q.0/0.0.0/0...q.-_mleave.c.q.0/0.0.0/0...q.-_mover.q.c.0/0.0.0/0...q.-_menter.q.c.0/0.0.0/0...q.-_pmove.q.-.-1/0.0.-35/80.0.true.q.-_mmove.q.-.0/0.0.-35/80...q.-",
          "the events of a move are not Chrome's" },
        { "pp-25-press", "/api/pp/331",
          "pdown.q.-.0/1.0.0/0.0.true.q.q",
          "the events of a press are not Chrome's" },
        { "pp-26-release", "/api/pp/332",
          "pup.q.-.0/0.0.0/0.0.true.q.-",
          "the events of a release are not Chrome's" },
        { "pp-27-move", "/api/pp/310",
          "pout.q.l.-1/0.0.0/0.0.true.i.-_pleave.q.l.-1/0.0.0/0.0.true.i.-_pover.l.q.-1/0.0.0/0.0.true.i.-_penter.l.q.-1/0.0.0/0.0.true.i.-_mout.q.l.0/0.0.0/0...i.-_mleave.q.l.0/0.0.0/0...i.-_mover.l.q.0/0.0.0/0...i.-_menter.l.q.0/0.0.0/0...i.-_pmove.l.-.-1/0.0.-22/75.0.true.i.-_mmove.l.-.0/0.0.-22/75...i.-",
          "the events of a move are not Chrome's" },
        { "pp-28-press", "/api/pp/311",
          "pdown.l.-.0/1.0.0/0.0.true.i.i_mdown.l.-.0/1.1.0/0...i.i",
          "the events of a press are not Chrome's" },
        { "pp-29-release", "/api/pp/312",
          "pup.l.-.0/0.0.0/0.0.true.i.-_mup.l.-.0/0.1.0/0...i.-_click.l.-.0/0.1.0/0.0.false.i.-_click.i.-.0/0.1.0/0.0.false.i.-",
          "the events of a release are not Chrome's" },
        { "pp-30-move", "/api/pp/510",
          "pout.l.z.-1/0.0.0/0.0.true.z.-_pleave.l.z.-1/0.0.0/0.0.true.z.-_pover.z.l.-1/0.0.0/0.0.true.z.-_penter.z.l.-1/0.0.0/0.0.true.z.-_mout.l.z.0/0.0.0/0...z.-_mleave.l.z.0/0.0.0/0...z.-_mover.z.l.0/0.0.0/0...z.-_menter.z.l.0/0.0.0/0...z.-_pmove.z.-.-1/0.0.198/105.0.true.z.-_mmove.z.-.0/0.0.198/105...z.-",
          "the events of a move are not Chrome's" },
        { "pp-leave", "/api/pp-leave", "-.-", "a pointer that left the document is still over an element" },
    };
    Probe rows[COUNTOF(R)];
    size_t i;

    for (i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL; int t = 1;

        fold_row(&t, &w, g_pp_relayed, "the person's acts were never relayed to the exploring session");
        fold_row(&t, &w, param_value_only_undriven(js, R[i].url, "v", R[i].want), R[i].why);
        rows[i] = (Probe){ R[i].row, t, i + 1 < COUNTOF(R) ? "/api/pp/" : R[i].url, SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_personpointer);
TF_HOST(personpointer, .docs = TF_HOST_DOCS("personpointer"), .begin = personpointer_begin, .consult = personpointer_consult);
