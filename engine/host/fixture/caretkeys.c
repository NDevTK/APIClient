#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "fixture/caretkeys.h"

static size_t g_ck_handed;

static void caretkeys_act(JSContext *ctx) {
    person_keys_hand(ctx, "ck", CARETKEYS_KEYS, COUNTOF(CARETKEYS_KEYS), &g_ck_handed);
}

/* The rows of the `caretkeys` document (fixture/caretkeys.h), one a case of the page's list: the control's value, selection and events after each key. */
static void probes_caretkeys(const char *js, Probe *tab, int *n) {
    static const char *const R[] = {
        "hello.4-4f_.3-3f_.4-4f_.0-0f_.1-1f_.5-5f_.5-5f_.0-0f_.0-0f",
        "hello.2-3f.select_.2-4f.select_.2-3f.select_.2-2f_.1-2b.select_.1-1f_.1-5f.select_.5-5f_.0-5b.select_"
        ".5-5f",
        "hello.2-3f.select_.2-4f.select_.2-2f_.2-3f.select_.2-4f.select_.4-4f",
        "foo%2520bar_baz%252C%2520(qux)%25203.14%2520don%25E2%2580%2599t%2520%2520end..3-3f_.11-11f_.12-12f_"
        ".14-14f_.17-17f_.18-18f_.23-23f_.29-29f_.34-34f",
        "foo%2520bar_baz%252C%2520(qux)%25203.14%2520don%25E2%2580%2599t%2520%2520end..31-31f_.24-24f_.19-19f_"
        ".17-17f_.14-14f_.13-13f_.11-11f_.4-4f_.0-0f",
        "foo%2520bar_baz%252C%2520(qux)%25203.14%2520don%25E2%2580%2599t%2520%2520end..5-11f.select_"
        ".5-12f.select_.5-11f.select_.4-5b.select_.0-5b.select",
        "foo%2520bar_"
        "baz%252C%2520qux)%25203.14%2520don%25E2%2580%2599t%2520%2520end..13-13f.beforeinput.deleteWordBackward.i"
        "nput.deleteWordBackward_foo%2520bar_"
        "bazqux)%25203.14%2520don%25E2%2580%2599t%2520%2520end..11-11f.beforeinput.deleteWordBackward.input.delet"
        "eWordBackward_foo%2520bar_"
        "baz)%25203.14%2520don%25E2%2580%2599t%2520%2520end..11-11f.beforeinput.deleteWordForward.input.deleteWor"
        "dForward_foo%2520bar_"
        "baz%25203.14%2520don%25E2%2580%2599t%2520%2520end..11-11f.beforeinput.deleteWordForward.input.deleteWord"
        "Forward_"
        "%25203.14%2520don%25E2%2580%2599t%2520%2520end..0-0f.beforeinput.deleteSoftLineBackward.input.deleteSoft"
        "LineBackward",
        "e%25CC%2581%25F0%259F%2591%25A9%25E2%2580%258D%25F0%259F%2592%25BBx%25F0%259F%2587%25AB%25F0%259F%2587%2"
        "5B7%25E0%25A4%25A8%25E0%25A4%25BF1%25EF%25B8%258F%25E2%2583%25A3.2-2f_.7-7f_.8-8f_.12-12f_.14-14f_"
        ".17-17f",
        "e%25CC%2581%25F0%259F%2591%25A9%25E2%2580%258D%25F0%259F%2592%25BBx%25F0%259F%2587%25AB%25F0%259F%2587%2"
        "5B7%25E0%25A4%25A8%25E0%25A4%25BF1%25EF%25B8%258F%25E2%2583%25A3.14-14f_.12-12f_.8-8f_.7-7f_.2-2f_.0-0f",
        "e%25CC%2581%25F0%259F%2591%25A9%25E2%2580%258D%25F0%259F%2592%25BBx%25F0%259F%2587%25AB%25F0%259F%2587%2"
        "5B7%25E0%25A4%25A8%25E0%25A4%25BF.14-14f.beforeinput.deleteContentBackward.input.deleteContentBackward_"
        "e%25CC%2581%25F0%259F%2591%25A9%25E2%2580%258D%25F0%259F%2592%25BBx%25F0%259F%2587%25AB%25F0%259F%2587%2"
        "5B7%25E0%25A4%25A8.13-13f.beforeinput.deleteContentBackward.input.deleteContentBackward_"
        "e%25CC%2581%25F0%259F%2591%25A9%25E2%2580%258D%25F0%259F%2592%25BBx%25F0%259F%2587%25AB%25F0%259F%2587%2"
        "5B7.12-12f.beforeinput.deleteContentBackward.input.deleteContentBackward_"
        "e%25CC%2581%25F0%259F%2591%25A9%25E2%2580%258D%25F0%259F%2592%25BBx.8-8f.beforeinput.deleteContentBackwa"
        "rd.input.deleteContentBackward_"
        "e%25CC%2581%25F0%259F%2591%25A9%25E2%2580%258D%25F0%259F%2592%25BB.7-7f.beforeinput.deleteContentBackwar"
        "d.input.deleteContentBackward_"
        "e%25CC%2581.2-2f.beforeinput.deleteContentBackward.input.deleteContentBackward_"
        "e.1-1f.beforeinput.deleteContentBackward.input.deleteContentBackward_"
        ".0-0f.beforeinput.deleteContentBackward.input.deleteContentBackward",
        "%25F0%259F%2591%25A9%25E2%2580%258D%25F0%259F%2592%25BBx%25F0%259F%2587%25AB%25F0%259F%2587%25B7%25E0%25"
        "A4%25A8%25E0%25A4%25BF1%25EF%25B8%258F%25E2%2583%25A3.0-0f.beforeinput.deleteContentForward.input.delete"
        "ContentForward_"
        "x%25F0%259F%2587%25AB%25F0%259F%2587%25B7%25E0%25A4%25A8%25E0%25A4%25BF1%25EF%25B8%258F%25E2%2583%25A3.0"
        "-0f.beforeinput.deleteContentForward.input.deleteContentForward_"
        "%25F0%259F%2587%25AB%25F0%259F%2587%25B7%25E0%25A4%25A8%25E0%25A4%25BF1%25EF%25B8%258F%25E2%2583%25A3.0-"
        "0f.beforeinput.deleteContentForward.input.deleteContentForward_"
        "%25E0%25A4%25A8%25E0%25A4%25BF1%25EF%25B8%258F%25E2%2583%25A3.0-0f.beforeinput.deleteContentForward.inpu"
        "t.deleteContentForward_"
        "1%25EF%25B8%258F%25E2%2583%25A3.0-0f.beforeinput.deleteContentForward.input.deleteContentForward_"
        ".0-0f.beforeinput.deleteContentForward.input.deleteContentForward",
        "hello.0-0f_.5-5f_.0-5b.select_.5-5f_.0-0f",
        "hello.0-5f.select_.0-0f_.0-5f.select_.5-5f_.0-5f.select_x.1-1f.beforeinput.insertText.input.insertText_"
        ".0-1f.select_.0-0f.beforeinput.deleteContentBackward.input.deleteContentBackward",
        "hello.0-0f_.5-5f_.0-5b.select_.5-5f",
        "one%2520two%250Athree%250A%250Afour%2520five.9-9f_.14-14f_.16-16f_.24-24f_.14-14f_.9-9f_.1-1f_.0-0f_"
        ".0-0f",
        "one%2520two%250Athree%250A%250Afour%2520five.8-8f_.13-13f_.8-13b.select_.0-13b.select_.8-13b.select_"
        ".13-14f.select_.13-15f.select_.13-24f.select",
        "one%2520two%250Athree%250A%250Afour%2520five.7-7f_.8-8f_.7-7f_.6-6f_.7-7f_.8-8f_.13-13f_.14-14f_.15-15f",
        "one%2520two%250Athree%250A%250Afour%2520five.0-0f_.24-24f_.0-24b.select",
        "aaaa%2520bbbb%2520cccc%2520dddd%2520eeee%2520ffff%2520gggg%2520hhhh%250Aii.31-31f_.42-42f_.42-42f_"
        ".31-31f_.3-3f_.0-0f",
        "aaaa%2520bbbb%2520cccc%2520dddd%2520eeee%2520ffff%2520gggg%2520hhhh%250Aii.25-25f_.0-0f_.25-25f_.39-39f_"
        ".25-39b.select_.0-0f",
        "one%2520two%250Athree%250A%250Afive.15-15f.beforeinput.deleteWordBackward.input.deleteWordBackward_"
        ".15-15f_.15-15f_.15-15f_.15-15f_"
        "one%2520two%250Athree%250Afive.14-14f.beforeinput.deleteContentBackward.input.deleteContentBackward_"
        "one%2520two%250Athree%250Aive.14-14f.beforeinput.deleteContentForward.input.deleteContentForward_"
        "one%2520two%250Athree%250A%250Aive.15-15f.beforeinput.insertLineBreak.input.insertLineBreak",
        "one%2520two%250Athree%250A%250Afour%2520five.12-12f_.14-14f_.19-19f_.14-14f_.12-12f",
        "foo%2520bar.2-2f_.3-3f_.0-0f_.7-7f_.0-0f.beforeinput.deleteWordBackward.input.deleteWordBackward",
        "123._1235..beforeinput.insertText.input.insertText_._..select_"
        "..beforeinput.deleteContentBackward.input.deleteContentBackward",
        "foo%2520bar.1-1f_.1-7f.select_.4-4f_.0-7f.select_.0-7f_.0-7f",
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "ck-%zu", i);
        snprintf(addr[i], sizeof addr[i], "/api/ck/%zu", i);
        fold_row(&t, &w, g_ck_handed > 0, "NOT REACHED: the document never asked for the person's first key");
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i]), "a case's events or values are not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/ck/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_caretkeys);
TF_HOST(caretkeys, .docs = TF_HOST_DOCS("caretkeys"), .person_world = true, .act = caretkeys_act);
