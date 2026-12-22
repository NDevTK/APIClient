#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "quickjs-step.h"
#include "solver/decide.h"
#include "core/wasm/module_decoder.h"
#include "core/frame/location_source.h"
#include "solver/solve.h"
#include "solver/recipe.h"
#include "fixture/person_click.h"

/* The re-fire document's asks (fixture_ask_refire): each answer of solve_refire, -1 before the ask; and whether
   the finding's recipe read back and re-wrote to its own bytes and digest with no analysis marker in it. */
static int g_rf_a = -1, g_rf_b = -1, g_rf_filtered = -1, g_rf_again = -1, g_rf_analysis = -1, g_rf_unknown = -1;
static int g_rf_canon = -1;

/* Whether the recipe in `js` reads back and re-writes to its own bytes, its digest is the one the finding states,
   and it holds the witness as a slot rather than the analysis marker. */
static int rf_recipe_canonical(const char *js) {
    size_t n, m;
    char *text = rf_recipe_of(js, &n), *again, digest[65], stated[80];
    const char *why = NULL, *d = strstr(js, "\"recipeDigest\":\"");
    Recipe *r;
    int ok;

    if (!text || !d) { free(text); return 0; }
    r = recipe_read(text, n, &why);
    if (!r) { free(text); return 0; }
    again = recipe_write(r, &m);
    recipe_digest_hex(text, n, digest);
    snprintf(stated, sizeof stated, "\"recipeDigest\":\"%s\"", digest);
    ok = m == n && !memcmp(again, text, n) && !strncmp(d, stated, strlen(stated)) &&
         !memmem(text, n, TF_WITNESS_MARKER, sizeof TF_WITNESS_MARKER - 1) && memmem(text, n, "@w", 2);
    recipe_free(r);
    free(again);
    free(text);
    return ok;
}

/* The re-fire document's host act, asked at rest once its search fired in `js` (the result document), as live
   verify asks one: the two session markers, the filtered one, and three that must be refused. */
static void fixture_ask_refire(const char *js) {
    char hs[1024] = "";

    if (g_rf_a >= 0 || !s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, hs, sizeof hs) ||
        s_stage(js, "innerHTML", hs) != S_FIRED)
        return;
    g_rf_canon = rf_recipe_canonical(js);
    g_rf_a = solve_refire(hs, "innerHTML", TF_REFIRE_A);
    g_rf_b = solve_refire(hs, "innerHTML", TF_REFIRE_B);
    g_rf_filtered = solve_refire(hs, "innerHTML", TF_REFIRE_FILTERED);
    g_rf_again = solve_refire(hs, "innerHTML", TF_REFIRE_A);
    g_rf_analysis = solve_refire(hs, "innerHTML", TF_WITNESS_MARKER);
    g_rf_unknown = solve_refire("{invented}", "innerHTML", TF_REFIRE_B);
}

/* The document's host act, at each consultation of its exploring session: asked at the first one after its search
   fired. */
static void refire_consult(JSContext *ctx) {
    if (!tf_exploring()) return;
    if (g_rf_a < 0) {
        char *rj = tf_result_text(ctx);

        CHECK(rj, "the fixture could not render the result document the re-fire act reads");
        fixture_ask_refire(rj);
        free(rj);
    }
}

/* Whether recipe.h's `A` grammar holds both ways: a recipe stating a person's press at a parsed element, due after a
   reply, and the tool's activation of a child document, due after that press, writes, reads back and re-writes to
   its own bytes; and the reader refuses a target named by an author's id, an act due after itself, a detail holding
   a member its kind does not name, and a traversal by 0. */
static int rf_act_grammar(void) {
    static const char *const refused[] = {
        "A6:person5:press0:6:#rfOut2:{}0:8:complete\n",
        "A4:tool10:activation0:8:document2:{}3:A 08:complete\n",
        "A6:person5:press0:7:parse#755:{\"clientX\":1,\"clientY\":1,\"screenX\":1,\"screenY\":1,\"x\":1}0:8:complete\n",
        "A6:person8:traverse0:6:window11:{\"delta\":0}0:8:complete\n",
    };
    RecipeAct press = { "person", "press", "", "parse#7", TF_PERSON_POINTER_DETAIL("3", "4", "3", "4", "1", "1"),
                        "R 0 GET https://x.test/data/a.json", "interactive" };
    RecipeAct act = { "tool", "activation", ".1-00000000000000ab", "document", "{}", "A 0", "complete" };
    Recipe *r = recipe_new(), *back;
    char *text, *again = NULL;
    const char *why = NULL;
    size_t n, m = 0;
    int ok;

    r->sink = strdup("innerHTML"); r->src = strdup(LOCATION_HASH_SRC); r->root = strdup(LOCATION_HASH_SRC);
    CHECK(r->sink && r->src && r->root, "the fixture could not build a recipe");
    recipe_pieced_of(&r->payload, "<b>");
    recipe_add_act(r, &press);
    recipe_add_act(r, &act);
    text = recipe_write(r, &n);
    back = recipe_read(text, n, &why);
    if (back) again = recipe_write(back, &m);
    ok = back && back->nact == 2 && !strcmp(back->act[0].target, "parse#7") && !strcmp(back->act[1].after, "A 0") &&
         m == n && !memcmp(again, text, n);
    for (size_t i = 0; ok && i < COUNTOF(refused); i++) {
        size_t head = strlen(text) - strlen(strstr(text, "A6:person"));
        char *bad = malloc(head + strlen(refused[i]) + 1);
        Recipe *no;

        CHECK(bad, "the fixture could not build a refused recipe");
        memcpy(bad, text, head);
        strcpy(bad + head, refused[i]);
        why = NULL;
        no = recipe_read(bad, strlen(bad), &why);
        ok = no == NULL && why != NULL && !strncmp(why, "an act", 6);
        recipe_free(no);
        free(bad);
    }
    recipe_free(back);
    recipe_free(r);
    free(again);
    free(text);
    return ok;
}

/* The rows of the `refire` document (fixture/refire.h): a fired finding re-fired under two session markers states
   each session's bytes beside the finding's, and a session marker its filter refuses states none. */
static void probes_refire(const char *js, Probe *tab, int *n) {
    char hs[1024] = "";
    int hh = s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, hs, sizeof hs);
    const char *f_why = NULL, *k_why = NULL, *a_why = NULL, *b_why = NULL, *x_why = NULL, *o_why = NULL;
    int f_tt = 1, k_tt = 1, a_tt = 1, b_tt = 1, x_tt = 1, o_tt = 1;
    const char *wa = "postMessage(" TF_REFIRE_A ",", *wb = "postMessage(" TF_REFIRE_B ",";

    fold_row(&f_tt, &f_why, hh && s_stage(js, "innerHTML", hs) == S_FIRED,
             "NOT REACHED: no fired innerHTML PoC is rooted in location.hash, so rfOut's write never fired");
    fold_row(&k_tt, &k_why, g_rf_a == 1 && g_rf_b == 1 && g_rf_filtered == 1,
             "a re-fire of the fired finding under a session marker was not queued");
    fold_row(&k_tt, &k_why, g_rf_again == 0 && g_rf_analysis == 0 && g_rf_unknown == 0,
             "a re-fire was queued under a marker already asked, under the analysis marker, or for a finding this "
             "instance does not hold");
    fold_row(&a_tt, &a_why, rf_record_has(js, TF_REFIRE_A, 0, wa) == 1 && rf_record_has(js, TF_REFIRE_A, 1, wa) == 1,
             "the first session's re-fire states no poc and attack carrying its own marker's witness");
    fold_row(&a_tt, &a_why, rf_record_has(js, TF_REFIRE_A, 1, TF_WITNESS_MARKER) == 0,
             "the first session's attack carries the analysis marker");
    fold_row(&b_tt, &b_why, rf_record_has(js, TF_REFIRE_B, 0, wb) == 1 && rf_record_has(js, TF_REFIRE_B, 1, wb) == 1,
             "the second session's re-fire states no poc and attack carrying its own marker's witness");
    fold_row(&x_tt, &x_why, a_tt && g_rf_filtered == 1,
             "NOT REACHED: the first session's re-fire has not fired, or the filtered one was not asked");
    fold_row(&x_tt, &x_why, rf_record_has(js, TF_REFIRE_FILTERED, 0, "postMessage(") == -1,
             "the re-fire under a marker holding `88` fired through a filter refusing `88`");
    fold_row(&o_tt, &o_why, hh && s_field(js, "innerHTML", hs, "\"poc\":\"") &&
                            s_field(js, "innerHTML", hs, TF_WITNESS),
             "the finding's own record no longer carries the analysis marker's witness");
    int c_tt = 1;
    const char *c_why = NULL;

    fold_row(&c_tt, &c_why, g_rf_canon == 1,
             "the finding's recipe does not read back and re-write to its own bytes and stated digest, or it "
             "carries the analysis marker rather than a witness slot");
    int g_tt = 1;
    const char *g_why = NULL;

    fold_row(&g_tt, &g_why, rf_act_grammar(),
             "a recipe's `A` entries do not write and read back to their own bytes, or an act targeting an author's "
             "id, due after itself, or with a detail other than its kind's fields was read");
    {
        int n_tt = 1, l_tt = 1;
        const char *n_why = NULL, *l_why = NULL, *wn = "postMessage(" TF_REFIRE_FRESH ",";

        fold_row(&n_tt, &n_why, rf_record_has(js, TF_REFIRE_FRESH, 0, wn) == 1 &&
                                rf_record_has(js, TF_REFIRE_FRESH, 1, wn) == 1,
                 "the fresh instance's re-fire of the recipe states no poc and attack carrying its own marker");
        fold_row(&n_tt, &n_why, !strstr(js, "\"diverged\":"),
                 "the fresh instance's re-fire states that it diverged from its recipe");
        fold_row(&l_tt, &l_why, !strstr(js, "\"recipe\":\""),
                 "the fresh instance fired a finding of its own beside the recipe's re-fire");
        const Probe fresh[] = {
            { "rf-fresh", n_tt, "rfOut", SESS_REFIRE, n_why },
            { "rf-fresh-alone", l_tt, "rfOut", SESS_REFIRE, l_why },
        };
        probes_append(tab, n, fresh, (int)COUNTOF(fresh));
    }
    const Probe rows[] = {
        { "rf-fired", f_tt, "rfOut", SESS_EXPLORE, f_why },
        { "rf-asked", k_tt, "rfOut", SESS_EXPLORE, k_why, .gate = "rf-fired" },
        { "rf-session-a", a_tt, "rfOut", SESS_EXPLORE, a_why, .gate = "rf-fired" },
        { "rf-session-b", b_tt, "rfOut", SESS_EXPLORE, b_why, .gate = "rf-fired" },
        { "rf-filtered", x_tt, "rfOut", SESS_EXPLORE, x_why, .gate = "rf-session-a" },
        { "rf-own", o_tt, "rfOut", SESS_EXPLORE, o_why, .gate = "rf-fired" },
        { "rf-recipe", c_tt, "rfOut", SESS_EXPLORE, c_why, .gate = "rf-fired" },
        { "rf-act-grammar", g_tt, "rfOut", SESS_EXPLORE, g_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_refire);
TF_HOST(refire, .docs = TF_HOST_DOCS("refire"), .consult = refire_consult);
