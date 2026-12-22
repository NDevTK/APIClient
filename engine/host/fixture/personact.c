#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/dom/document.h"
#include "solver/engine.h"
#include "fixture/personact.h"

/* The acts, in the order the zone hands them, numbered from ACT_BASE: a number no default yields. */
#define ACT_BASE 41
static const struct { EnginePointerKind kind; const char *word; } ACTS[] = {
    { ENGINE_POINTER_MOVE, "move" }, { ENGINE_POINTER_PRESS, "press" }, { ENGINE_POINTER_RELEASE, "release" }
};
static int g_pa_handed;
static bool g_pa_stated[COUNTOF(ACTS)];

/* Hands the page's world the person's three acts at (50, 40) once its `load` listener has asked for /api/pa-loaded: the host
   stands between steps here, where no flow's own state is read. */
static void personact_act(JSContext *ctx) {
    if (g_pa_handed || !tf_seen_line("https://x.test/api/pa-loaded", PENDING_PINNED_NO, NULL)) return;
    for (size_t i = 0; i < COUNTOF(ACTS); i++) {
        bool press = ACTS[i].kind == ENGINE_POINTER_PRESS, release = ACTS[i].kind == ENGINE_POINTER_RELEASE;
        const EnginePointer p = { .kind = ACTS[i].kind, .client_x = 50, .client_y = 40, .screen_x = 50, .screen_y = 115,
                                  .buttons = press ? 1 : 0, .clicks = press || release ? 1 : 0, .act = ACT_BASE + (uint32_t)i };

        engine_person_pointer(document_doc(ctx), &p);
    }
    g_pa_handed = 1;
}

/* A `person.act <kind> <document> <target> <detail> <after> <readiness>` notice (solver/act_record.h). */
static void personact_notice(const char *nz, size_t len) {
    for (size_t i = 0; i < COUNTOF(ACTS); i++) {
        char head[64], number[32], line[1024];
        int n = snprintf(head, sizeof head, "person.act\t%s\t\tparse#4\t", ACTS[i].word);

        snprintf(number, sizeof number, "\"act\":%d}", ACT_BASE + (int)i);
        if (len >= sizeof line || strncmp(nz, head, (size_t)n)) continue;
        memcpy(line, nz, len);
        line[len] = '\0';
        g_pa_stated[i] |= strstr(line, number) != NULL;
    }
}

/* The rows of the `personact` document (fixture/personact.h). */
static void probes_personact(const char *js, Probe *tab, int *n) {
    const char *st_why = NULL, *ck_why = NULL;
    int st_tt = 1, ck_tt = 1;

    fold_row(&st_tt, &st_why, g_pa_handed, "NOT REACHED: the document never loaded, so the person's acts were never handed");
    for (size_t i = 0; i < COUNTOF(ACTS); i++)
        fold_row(&st_tt, &st_why, g_pa_stated[i],
                 "an act the person's world performed was not stated at the button under the number the zone gave it");
    fold_row(&ck_tt, &ck_why, param_unforced_is(js, "/api/pa-click", "v", "50_40_1_f-_fv_f-_fv"),
             "the press and the release on the button made no click there, or a focus move is not indicated as in Chrome");
    fold_row(&ck_tt, &ck_why, param_unforced_is(js, "/api/pa-loaded", "v", "fv--"),
             "a script's focus before any press is not indicated");
    const Probe rows[] = {
        { "pa-acts-numbered", st_tt, "paB", SESS_EXPLORE, st_why },
        { "pa-click", ck_tt, "/api/pa-click", SESS_EXPLORE, ck_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_personact);
TF_HOST(personact, .docs = TF_HOST_DOCS("personact"), .person_world = true, .act = personact_act,
        .notice = personact_notice);
