#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "core/frame/location_source.h"
#include "solver/state_chain.h"

/* The zone's part, and what the instance stated of its own writes (state_chain_take). */
static char g_writes[4096];
static void chainwrite_begin(void) {
    state_chain_set_readers("R\tlocalStorage[\"chNote\"]\thttps://x.test/chainread\n"
                            "H\tReferer\thttps://x.test/p\t\t\n"
                            "R\tsessionStorage[\"chTab\"]\thttps://x.test/chainread?tab\n"
                            "R\tlocalStorage[\"chFixed\"]\thttps://x.test/chainread?fixed\n");
}
static void chainwrite_consult(JSContext *ctx) {
    const char *page = state_chain_take();
    size_t n = strlen(g_writes);

    (void)ctx;
    CHECK(n + strlen(page) < sizeof g_writes, "the document stated more writes than its host keeps");
    strcat(g_writes, page);
}

/* The rows of the `chainwrite` documents (fixture/chainwrite.h). */
static void probes_chainwrite(const char *js, Probe *tab, int *n) {
    static const char OPENS[] = "\"address\":\"https://x.test/chainread\",\"window\":\"new\",\"activation\":"
                               "\"attacker-page\",\"notAsked\":[{\"what\":\"headers\"";
    static const char MOVES[] = "\"address\":\"https://x.test/chainread?tab\",\"window\":\"same\"}";
    char src[1024] = "", esrc[1024] = "";
    const char *w_why = NULL, *l_why = NULL, *s_why = NULL, *a_why = NULL, *f_why = NULL;
    int w = 1, l = 1, s = 1, a = 1, fixed = 1;

    fold_row(&w, &w_why, strstr(g_writes, "{\"name\":\"localStorage[\\\"chNote\\\"]\",\"source\":\"location.hash\"}") &&
                             strstr(g_writes, "{\"name\":\"sessionStorage[\\\"chTab\\\"]\",\"source\":\"location.hash\"}"),
             "NOT REACHED: the two writes of the fragment were not both stated to the zone");
    fold_row(&w, &w_why, !strstr(g_writes, "chFixed"), "a write of the page's own constant was stated as an attacker's");
    fold_row(&l, &l_why, s_rooted_source(js, "innerHTML", LOCATION_HASH_SRC, src, sizeof src) &&
                             s_stage(js, "innerHTML", src) == S_FIRED && s_field(js, "innerHTML", src, OPENS),
             "the fragment one page stored did not fire in the other, opened in a new window");
    fold_row(&s, &s_why, s_rooted_source(js, "eval", LOCATION_HASH_SRC, esrc, sizeof esrc) &&
                             s_stage(js, "eval", esrc) == S_FIRED && s_field(js, "eval", esrc, MOVES),
             "the fragment one page stored in its window did not fire in the other, opened in the same window");
    fold_row(&a, &a_why, param_value_only_all(js, "/api/ch-read", "h", "0") && param_value_only_all(js, "/api/ch-read", "r", "0"),
             "NOT REACHED, or the reader's own address or referrer was taken for the attack's");
    fold_row(&fixed, &f_why, l && !strstr(js, "chainread?fixed"), "a page was opened for an item no attacker's input is in");
    const Probe rows[] = { { "chain-writes", w, "/api/ch-wrote", SESS_EXPLORE, w_why },
                           { "chain-local", l, "chNote", SESS_EXPLORE, l_why, .gate = "chain-writes" },
                           { "chain-session", s, "chTab", SESS_EXPLORE, s_why, .gate = "chain-writes" },
                           { "chain-reader-own", a, "/api/ch-wrote", SESS_EXPLORE, a_why, .gate = "chain-writes" },
                           { "chain-no-other", fixed, "chFixed", SESS_EXPLORE, f_why, .gate = "chain-local" } };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_chainwrite);
TF_HOST(chainwrite, .docs = TF_HOST_DOCS("chainwrite"), .begin = chainwrite_begin, .consult = chainwrite_consult);
