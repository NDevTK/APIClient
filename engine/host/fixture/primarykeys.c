#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "fixture/primarykeys.h"

static size_t g_primary_handed;

static void primarykeys_act(JSContext *ctx) {
    person_keys_hand(ctx, "primary", PRIMARYKEYS_ACTS, COUNTOF(PRIMARYKEYS_ACTS), &g_primary_handed);
}

/* The rows of the `primarykeys` document (fixture/primarykeys.h), one a case of the page's list: what a person selects and pastes with the middle button. */
static void probes_primarykeys(const char *js, Probe *tab, int *n) {
    static const char *const R[] = {
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-0%7Cmousedown%40t%7Cselectionchange%40doc%7Cselectstart%40%23"
        "t_!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-3%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cmouseup%40t_"
        "i!abcdef%20ghi.3-3!one%20two.0-0!rich!h0-0%7Cfocus%40i%7Cmousedown%40i%7Cselectionchange%40i_"
        "i!abchello%20def%20ghi.9-9!one%20two.0-0!rich!h0-0%7Cauxclick%40i%7Cbeforeinput%40i.insertFromPaste%7Cin"
        "put%40i.insertFromPaste%7Cmouseup%40i%7Cpaste%40i%3Dhello%20%7Cselectionchange%40i",
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-0%7Cmousedown%40t%7Cselectionchange%40doc%7Cselectstart%40%23"
        "t_!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-3%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cmouseup%40t_"
        "a!abcdef%20ghi.0-0!one%20two.3-3!rich!h1-1%7Cfocus%40a%7Cmousedown%40a%7Cselectionchange%40a_"
        "a!abcdef%20ghi.0-0!onehello%20%20two.9-9!rich!h1-1%7Cauxclick%40a%7Cbeforeinput%40a.insertFromPaste%7Cin"
        "put%40a.insertFromPaste%7Cmouseup%40a%7Cpaste%40a%3Dhello%20%7Cselectionchange%40a",
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-0%7Cmousedown%40t%7Cselectionchange%40doc%7Cselectstart%40%23"
        "t_!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-3%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cmouseup%40t_"
        "e!abcdef%20ghi.0-0!one%20two.0-0!rich!%23e4-4%7Cfocus%40e%7Cmousedown%40e%7Cselectionchange%40doc%7Csele"
        "ctstart%40e_"
        "e!abcdef%20ghi.0-0!one%20two.0-0!richhello%26nbsp%3B!%23e10-10%7Cauxclick%40e%7Cbeforeinput%40e.insertFr"
        "omPaste%7Cinput%40e.insertFromPaste%7Cmouseup%40e%7Cpaste%40e%3Dhello%20%7Cselectionchange%40doc",
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-0%7Cmousedown%40t%7Cselectionchange%40doc%7Cselectstart%40%23"
        "t_!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-3%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cmouseup%40t_"
        "r!abcdef%20ghi.0-0!one%20two.0-0!rich!h3-3%7Cfocus%40r%7Cmousedown%40r%7Cselectionchange%40r_"
        "r!abcdef%20ghi.0-0!one%20two.0-0!rich!h3-3%7Cauxclick%40r%7Cmouseup%40r%7Cpaste%40r%3Dhello%20",
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-0%7Cmousedown%40t%7Cselectionchange%40doc%7Cselectstart%40%23"
        "t_!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-3%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cmouseup%40t_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t16-16%7Cmousedown%40HTML%7Cselectionchange%40doc%7Cselectstart%"
        "40HTML_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t16-16%7Cauxclick%40HTML%7Cmouseup%40HTML%7Cpaste%40t%3Dhello%20",
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-0%7Cmousedown%40t%7Cselectionchange%40doc%7Cselectstart%40%23"
        "t_!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-3%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cmouseup%40t_"
        "l!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cfocus%40l%7Cmousedown%40l_"
        "l!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cauxclick%40l%7Cmouseup%40l",
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-0%7Cmousedown%40t%7Cselectionchange%40doc%7Cselectstart%40%23"
        "t_!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-3%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cmouseup%40t_"
        "a!abcdef%20ghi.1-3!one%20two.3-3!rich!h1-1%7Cfocus%40a%7Cmousedown%40a%7Cselectionchange%40a_"
        "a!abcdef%20ghi.1-3!onehello%20%20two.9-9!rich!h1-1%7Cauxclick%40a%7Cbeforeinput%40a.insertFromPaste%7Cin"
        "put%40a.insertFromPaste%7Cmouseup%40a%7Cpaste%40a%3Dhello%20%7Cselectionchange%40a",
        "a!abcdef%20ghi.0-0!one%20two.7-7!rich!h1-1%7Cselectionchange%40a_"
        "a!abcdef%20ghi.0-0!one%20two.6-7!rich!h1-1%7Cselect%40a%7Cselectionchange%40a_"
        "a!abcdef%20ghi.0-0!one%20two.5-7!rich!h1-1%7Cselect%40a%7Cselectionchange%40a_"
        "i!abcdef%20ghi.3-3!one%20two.5-7!rich!h0-0%7Cfocus%40i%7Cmousedown%40i%7Cselectionchange%40i_"
        "i!abcwodef%20ghi.5-5!one%20two.5-7!rich!h0-0%7Cauxclick%40i%7Cbeforeinput%40i.insertFromPaste%7Cinput%40"
        "i.insertFromPaste%7Cmouseup%40i%7Cpaste%40i%3Dwo%7Cselectionchange%40i",
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t3-3%7Cmousedown%40t%7Cselectionchange%40doc%7Cselectstart%40%23"
        "t_!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t3-3%7Cmouseup%40t_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-5%7Cmousedown%40t%7Cselectionchange%40doc%7Cselectstart%40%23"
        "t_!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-5%7Cmouseup%40t_"
        "i!abcdef%20ghi.3-3!one%20two.0-0!rich!h0-0%7Cfocus%40i%7Cmousedown%40i%7Cselectionchange%40i_"
        "i!abchellodef%20ghi.8-8!one%20two.0-0!rich!h0-0%7Cauxclick%40i%7Cbeforeinput%40i.insertFromPaste%7Cinput"
        "%40i.insertFromPaste%7Cmouseup%40i%7Cpaste%40i%3Dhello%7Cselectionchange%40i",
        "i!abcdef%20ghi.0-10!one%20two.0-0!rich!h0-0%7Cselect%40i%7Cselectionchange%40i%7Cselectstart%40i_"
        "a!abcdef%20ghi.0-10!one%20two.3-3!rich!h1-1%7Cfocus%40a%7Cmousedown%40a%7Cselectionchange%40a_"
        "a!abcdef%20ghi.0-10!oneabcdef%20ghi%20two.13-13!rich!h1-1%7Cauxclick%40a%7Cbeforeinput%40a.insertFromPas"
        "te%7Cinput%40a.insertFromPaste%7Cmouseup%40a%7Cpaste%40a%3Dabcdef%20ghi%7Cselectionchange%40a",
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-0%7Cmousedown%40t%7Cselectionchange%40doc%7Cselectstart%40%23"
        "t_!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-3%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cmouseup%40t_"
        "p!abcdef%20ghi.0-0!one%20two.0-0!rich!h5-5%7Cselect%40p%7Cselectionchange%40p%7Cselectstart%40p_"
        "i!abcdef%20ghi.3-3!one%20two.0-0!rich!h0-0%7Cfocus%40i%7Cmousedown%40i%7Cselectionchange%40i_"
        "i!abcsecretdef%20ghi.9-9!one%20two.0-0!rich!h0-0%7Cauxclick%40i%7Cbeforeinput%40i.insertFromPaste%7Cinpu"
        "t%40i.insertFromPaste%7Cmouseup%40i%7Cpaste%40i%3Dsecret%7Cselectionchange%40i",
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-0%7Cmousedown%40t%7Cselectionchange%40doc%7Cselectstart%40%23"
        "t_!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-3%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cmouseup%40t_"
        "i!abcdef%20ghi.3-3!one%20two.0-0!rich!h0-0%7Cfocus%40i%7Cmousedown%40i%7Cselectionchange%40i_"
        "i!abcdef%20ghi.3-3!one%20two.0-0!rich!h0-0%7Cauxclick%40i%7Cmouseup%40i",
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-0%7Cmousedown%40t%7Cselectionchange%40doc%7Cselectstart%40%23"
        "t_!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-3%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cmouseup%40t_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cmousedown%40i_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cauxclick%40i%7Cmouseup%40i%7Cpaste%40t%3Dhello%20",
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-0%7Cmousedown%40t%7Cselectionchange%40doc%7Cselectstart%40%23"
        "t_!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-3%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cmouseup%40t_"
        "i!abcdef%20ghi.3-3!one%20two.0-0!rich!h0-0%7Cfocus%40i%7Cmousedown%40i%7Cselectionchange%40i_"
        "i!abchello%20def%20ghi.9-9!one%20two.0-0!rich!h0-0%7Cauxclick%40i%7Cbeforeinput%40i.insertFromPaste%7Cin"
        "put%40i.insertFromPaste%7Cmouseup%40i%7Cpaste%40i%3Dhello%20%7Cselectionchange%40i",
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-0%7Cmousedown%40t%7Cselectionchange%40doc%7Cselectstart%40%23"
        "t_!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-3%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cmouseup%40t_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cmousedown%40t_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!none%7Cauxclick%40t%7Cmouseup%40t%7Cpaste%40BODY%3Dhello%20%7Cselec"
        "tionchange%40doc",
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t7-7%7Ccontextmenu%40t%7Cmousedown%40t%7Cselectionchange%40doc%7"
        "Cselectstart%40%23t_!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t7-7%7Cauxclick%40t%7Cmouseup%40t",
        "i!abcdef%20ghi.3-3!one%20two.0-0!rich!h0-0%7Ccontextmenu%40i%7Cfocus%40i%7Cmousedown%40i%7Cselectionchan"
        "ge%40i_i!abcdef%20ghi.3-3!one%20two.0-0!rich!h0-0%7Cauxclick%40i%7Cmouseup%40i",
        "e!abcdef%20ghi.0-0!one%20two.0-0!rich!%23e4-4%7Ccontextmenu%40e%7Cfocus%40e%7Cmousedown%40e%7Cselectionc"
        "hange%40doc%7Cselectstart%40e_e!abcdef%20ghi.0-0!one%20two.0-0!rich!%23e4-4%7Cauxclick%40e%7Cmouseup%40e",
        "l!abcdef%20ghi.0-0!one%20two.0-0!rich!none%7Ccontextmenu%40l%7Cfocus%40l%7Cmousedown%40l_"
        "l!abcdef%20ghi.0-0!one%20two.0-0!rich!none%7Cauxclick%40l%7Cmouseup%40l",
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-0%7Cmousedown%40t%7Cselectionchange%40doc%7Cselectstart%40%23"
        "t_!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-3%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cselectionchange%40doc_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cmouseup%40t_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Ccontextmenu%40t%7Cmousedown%40t_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t0-6%7Cauxclick%40t%7Cmouseup%40t_"
        "!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t15-15%7Ccontextmenu%40t%7Cmousedown%40t%7Cselectionchange%40doc"
        "%7Cselectstart%40%23t_!abcdef%20ghi.0-0!one%20two.0-0!rich!%23t15-15%7Cauxclick%40t%7Cmouseup%40t",
        "i!abcdef%20ghi.0-10!one%20two.0-0!rich!h0-0%7Ccontextmenu%40i%7Cmousedown%40i_"
        "i!abcdef%20ghi.0-10!one%20two.0-0!rich!h0-0%7Cauxclick%40i%7Cmouseup%40i%7Cselect%40i",
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "primary-%zu", i);
        snprintf(addr[i], sizeof addr[i], "/api/primary/%zu", i);
        fold_row(&t, &w, g_primary_handed > 0, "NOT REACHED: the document never asked for the person's first key");
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i]), "a case's events or values are not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/primary/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_primarykeys);
TF_HOST(primarykeys, .docs = TF_HOST_DOCS("primarykeys"), .person_world = true, .act = primarykeys_act);
