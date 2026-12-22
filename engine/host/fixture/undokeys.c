#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "fixture/undokeys.h"

static size_t g_uk_handed;

static void undokeys_act(JSContext *ctx) {
    person_keys_hand(ctx, "uk", UNDOKEYS_KEYS, COUNTOF(UNDOKEYS_KEYS), &g_uk_handed);
}

/* The rows of the `undokeys` document (fixture/undokeys.h), one a case of the page's list: the active element,
   the value, the selection and the events after each key. */
static void probes_undokeys(const char *js, Probe *tab, int *n) {
    static const char *const R[] = {
        "i%3Aaxb.2-2f.beforeinput%40i.insertText.input%40i.insertText_"
        "axyb.3-3f.beforeinput%40i.insertText.input%40i.insertText_"
        "ab.1-1f.beforeinput%40i.historyUndo.input%40i.historyUndo_"
        "axyb.3-3f.beforeinput%40i.historyRedo.input%40i.historyRedo_.3-3f_"
        "ab.1-1f.beforeinput%40i.historyUndo.input%40i.historyUndo_.1-1f_"
        "axyb.3-3f.beforeinput%40i.historyRedo.input%40i.historyRedo",
        "i%3Ahxlo.2-2f.beforeinput%40i.insertText.input%40i.insertText_"
        "hxylo.3-3f.beforeinput%40i.insertText.input%40i.insertText_"
        "hello.1-3f.beforeinput%40i.historyUndo.input%40i.historyUndo_"
        "hxylo.3-3f.beforeinput%40i.historyRedo.input%40i.historyRedo",
        "i%3Aa.1-1f.beforeinput%40i.insertText.input%40i.insertText_"
        "ab.2-2f.beforeinput%40i.insertText.input%40i.insertText_.1-1f_"
        "acb.2-2f.beforeinput%40i.insertText.input%40i.insertText_"
        "ab.1-1f.beforeinput%40i.historyUndo.input%40i.historyUndo_"
        ".0-0f.beforeinput%40i.historyUndo.input%40i.historyUndo_.0-0f_"
        "ab.2-2f.beforeinput%40i.historyRedo.input%40i.historyRedo_"
        "acb.2-2f.beforeinput%40i.historyRedo.input%40i.historyRedo",
        "i%3Aa.1-1f.beforeinput%40i.insertText.input%40i.insertText_"
        "ab.2-2f.beforeinput%40i.insertText.input%40i.insertText_"
        "abc.3-3f.beforeinput%40i.insertText.input%40i.insertText_"
        "ab.2-2f.beforeinput%40i.deleteContentBackward.input%40i.deleteContentBackward_"
        "a.1-1f.beforeinput%40i.deleteContentBackward.input%40i.deleteContentBackward_"
        "abc.3-3f.beforeinput%40i.historyUndo.input%40i.historyUndo_"
        ".0-0f.beforeinput%40i.historyUndo.input%40i.historyUndo_"
        "abc.3-3f.beforeinput%40i.historyRedo.input%40i.historyRedo_"
        "a.1-1f.beforeinput%40i.historyRedo.input%40i.historyRedo",
        "i%3Aabc.3-3f.beforeinput%40i.deleteContentBackward.input%40i.deleteContentBackward_"
        "ab.2-2f.beforeinput%40i.deleteContentBackward.input%40i.deleteContentBackward_"
        ".2-2f.beforeinput%40i.deleteContentForward_abcd.4-4f.beforeinput%40i.historyUndo.input%40i.historyUndo_"
        ".4-4f_ab.2-2f.beforeinput%40i.historyRedo.input%40i.historyRedo",
        "i%3Abcd.0-0f.beforeinput%40i.deleteContentForward.input%40i.deleteContentForward_"
        "cd.0-0f.beforeinput%40i.deleteContentForward.input%40i.deleteContentForward_"
        "abcd.0-0f.beforeinput%40i.historyUndo.input%40i.historyUndo_"
        "cd.0-0f.beforeinput%40i.historyRedo.input%40i.historyRedo",
        "i%3Aad.1-1f.beforeinput%40i.deleteContentForward.input%40i.deleteContentForward_"
        "abcd.1-3f.beforeinput%40i.historyUndo.input%40i.historyUndo_"
        "ad.1-1f.beforeinput%40i.historyRedo.input%40i.historyRedo",
        "i%3Aa.1-1f.beforeinput%40i.insertText.input%40i.insertText_"
        "ab.2-2f.beforeinput%40i.insertText.input%40i.insertText_"
        "a.1-1f.beforeinput%40i.deleteContentBackward.input%40i.deleteContentBackward_"
        "ac.2-2f.beforeinput%40i.insertText.input%40i.insertText_"
        "ab.2-2f.beforeinput%40i.historyUndo.input%40i.historyUndo_"
        ".0-0f.beforeinput%40i.historyUndo.input%40i.historyUndo_.0-0f_"
        "ab.2-2f.beforeinput%40i.historyRedo.input%40i.historyRedo_"
        "ac.2-2f.beforeinput%40i.historyRedo.input%40i.historyRedo",
        "i%3Aone%2520two%2520.8-8f.beforeinput%40i.deleteWordBackward.input%40i.deleteWordBackward_"
        "one%2520.4-4f.beforeinput%40i.deleteWordBackward.input%40i.deleteWordBackward_"
        "one%2520two%2520.8-8f.beforeinput%40i.historyUndo.input%40i.historyUndo_"
        "one%2520two%2520three.13-13f.beforeinput%40i.historyUndo.input%40i.historyUndo_"
        "one%2520two%2520.8-8f.beforeinput%40i.historyRedo.input%40i.historyRedo",
        "t%3Aa.1-1f.beforeinput%40t.insertText.input%40t.insertText_"
        "a%250A.2-2f.beforeinput%40t.insertLineBreak.input%40t.insertLineBreak_"
        "a%250Ac.3-3f.beforeinput%40t.insertText.input%40t.insertText_"
        "a%250Acd.4-4f.beforeinput%40t.insertText.input%40t.insertText_"
        "a%250Ac.3-3f.beforeinput%40t.historyUndo.input%40t.historyUndo_"
        ".0-0f.beforeinput%40t.historyUndo.input%40t.historyUndo_"
        "a%250Ac.3-3f.beforeinput%40t.historyRedo.input%40t.historyRedo_"
        "a%250Acd.4-4f.beforeinput%40t.historyRedo.input%40t.historyRedo",
        "t%3Aabxcd.3-3f.beforeinput%40t.insertText.input%40t.insertText_"
        "abx%250Acd.4-4f.beforeinput%40t.insertLineBreak.input%40t.insertLineBreak_"
        "abx%250Accd.5-5f.beforeinput%40t.insertText.input%40t.insertText_"
        "abx%250Acdcd.6-6f.beforeinput%40t.insertText.input%40t.insertText_"
        "abcd.2-2f.beforeinput%40t.historyUndo.input%40t.historyUndo",
        "i%3Aone%2520.4-4f.beforeinput%40i.deleteWordBackward.input%40i.deleteWordBackward_"
        "one%2520a.5-5f.beforeinput%40i.insertText.input%40i.insertText_"
        "one%2520two.7-7f.beforeinput%40i.historyUndo.input%40i.historyUndo",
        "i%3Ahlo.1-1f.beforeinput%40i.deleteByCut.input%40i.deleteByCut_.3-3f_"
        "hloel.5-5f.beforeinput%40i.insertFromPaste.input%40i.insertFromPaste_"
        "hloelq.6-6f.beforeinput%40i.insertText.input%40i.insertText_"
        "hloel.5-5f.beforeinput%40i.historyUndo.input%40i.historyUndo_"
        "hlo.3-3f.beforeinput%40i.historyUndo.input%40i.historyUndo_"
        "hello.1-3f.beforeinput%40i.historyUndo.input%40i.historyUndo_.1-3f_"
        "hlo.1-1f.beforeinput%40i.historyRedo.input%40i.historyRedo_"
        "hloel.5-5f.beforeinput%40i.historyRedo.input%40i.historyRedo_"
        "hloelq.6-6f.beforeinput%40i.historyRedo.input%40i.historyRedo",
        "i%3Aa.1-1f.beforeinput%40i.insertText.input%40i.insertText_"
        "ab.2-2f.beforeinput%40i.insertText.input%40i.insertText_"
        "zz.0-0f.beforeinput%40i.historyUndo.input%40i.historyUndo",
        "i%3Aa.1-1f.beforeinput%40i.insertText.input%40i.insertText_"
        "ab.2-2f.beforeinput%40i.insertText.input%40i.insertText_"
        ".0-0f.beforeinput%40i.historyUndo.input%40i.historyUndo",
        "i%3Aa.1-1f.beforeinput%40i.insertText.input%40i.insertText_"
        "ab.2-2f.beforeinput%40i.insertText.input%40i.insertText_"
        "azb.2-2f.select%40i.beforeinput%40i.insertText.input%40i.insertText_"
        "ab.1-1f.beforeinput%40i.historyUndo.input%40i.historyUndo_"
        ".0-0f.beforeinput%40i.historyUndo.input%40i.historyUndo",
        "i%3Aa.1-1f.beforeinput%40i.insertText.input%40i.insertText_"
        "ab.2-2f.beforeinput%40i.insertText.input%40i.insertText_"
        "t%3Ad.1-1f.beforeinput%40t.insertText.input%40t.insertText_"
        ".0-0f.beforeinput%40t.historyUndo.input%40t.historyUndo_"
        "i%3A.0-0f.beforeinput%40i.historyUndo.blur%40t.focus%40i.input%40i.historyUndo_.0-0f_"
        "ab.2-2f.beforeinput%40i.historyRedo.input%40i.historyRedo_"
        "t%3Ad.1-1f.beforeinput%40t.historyRedo.blur%40i.focus%40t.input%40t.historyRedo",
        "i%3Aa.1-1f.beforeinput%40i.insertText.input%40i.insertText_"
        "ab.2-2f.beforeinput%40i.insertText.input%40i.insertText_"
        "a.1-1f.beforeinput%40i.historyUndo.input%40i.historyUndo_"
        ".0-0f.beforeinput%40i.historyUndo.input%40i.historyUndo",
        "i%3Aa.1-1f.beforeinput%40i.insertText.input%40i.insertText_"
        ".0-0f.beforeinput%40i.historyUndo.input%40i.historyUndo_"
        "d.1-1f.beforeinput%40i.insertText.input%40i.insertText_.1-1f_"
        ".0-0f.beforeinput%40i.historyUndo.input%40i.historyUndo",
        "n%3A1..beforeinput%40n.insertText.input%40n.insertText_..beforeinput%40n.insertText_"
        "12..beforeinput%40n.insertText.input%40n.insertText_..beforeinput%40n.historyUndo.input%40n.historyUndo_"
        "12..beforeinput%40n.historyRedo.input%40n.historyRedo",
        "m%3Aa.1-1f.beforeinput%40m.insertText.input%40m.insertText_"
        "ab.2-2f.beforeinput%40m.insertText.input%40m.insertText_.2-2f.beforeinput%40m.insertText_"
        ".0-0f.beforeinput%40m.historyUndo.input%40m.historyUndo_"
        "ab.2-2f.beforeinput%40m.historyRedo.input%40m.historyRedo",
        "p%3Aa.1-1f.beforeinput%40p.insertText.input%40p.insertText_"
        "ab.2-2f.beforeinput%40p.insertText.input%40p.insertText_"
        ".0-0f.beforeinput%40p.historyUndo.input%40p.historyUndo",
        "x%3Aa.1-1f.beforeinput%40x.insertText.input%40x.insertText_t%3A.0-0f",
        "i%3Aa.1-1f.beforeinput%40i.insertText.input%40i.insertText_"
        ".0-0f.beforeinput%40i.historyUndo.input%40i.historyUndo",
        "i%3Aa.1-1f.beforeinput%40i.insertText.input%40i.insertText_.1-1f.beforeinput%40i.historyUndo_"
        ".0-0f.beforeinput%40i.historyUndo.input%40i.historyUndo",
        "y%3Aa.1-1f.beforeinput%40y.insertText.input%40y.insertText_.",
        "i%3Aabdef.2-2f.beforeinput%40i.deleteContentBackward.input%40i.deleteContentBackward_"
        "abef.2-2f.beforeinput%40i.deleteContentForward.input%40i.deleteContentForward_"
        "abcdef.3-3f.beforeinput%40i.historyUndo.input%40i.historyUndo",
        "i%3Aabcef.3-3f.beforeinput%40i.deleteContentForward.input%40i.deleteContentForward_"
        "abef.2-2f.beforeinput%40i.deleteContentBackward.input%40i.deleteContentBackward_"
        "abcef.3-3f.beforeinput%40i.historyUndo.input%40i.historyUndo_"
        "abcdef.3-3f.beforeinput%40i.historyUndo.input%40i.historyUndo",
        "i%3Aaxdef.2-2f.beforeinput%40i.insertText.input%40i.insertText_.1-2b.select%40i_"
        "aydef.2-2f.beforeinput%40i.insertText.input%40i.insertText_"
        "axdef.1-2b.beforeinput%40i.historyUndo.input%40i.historyUndo_"
        "abcdef.1-3f.beforeinput%40i.historyUndo.input%40i.historyUndo",
        "i%3Aa.1-1f.beforeinput%40i.insertText.input%40i.insertText_.1-1f_"
        "ab.2-2f.beforeinput%40i.insertText.input%40i.insertText_"
        "a.1-1f.beforeinput%40i.historyUndo.input%40i.historyUndo_"
        ".0-0f.beforeinput%40i.historyUndo.input%40i.historyUndo",
        "i%3Aa.1-1f.beforeinput%40i.insertText.input%40i.insertText_"
        "ab.2-2f.beforeinput%40i.insertText.input%40i.insertText_"
        "%3Aundefined..beforeinput%40i.historyUndo.input%40i.historyUndo_"
        "i%3Aab.2-2f.beforeinput%40i.historyRedo.focus%40i.input%40i.historyRedo",
        "i%3Aab.2-2f.beforeinput%40i.deleteContentBackward.input%40i.deleteContentBackward_"
        "abc.3-3f.beforeinput%40i.historyUndo.focus%40i.input%40i.historyUndo_"
        "ab.2-2f.beforeinput%40i.historyRedo.input%40i.historyRedo",
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "uk-%zu", i);
        snprintf(addr[i], sizeof addr[i], "/api/uk/%zu", i);
        fold_row(&t, &w, g_uk_handed > 0, "NOT REACHED: the document never asked for the person's first key");
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i]), "a case's events or values are not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/uk/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_undokeys);
TF_HOST(undokeys, .docs = TF_HOST_DOCS("undokeys"), .person_world = true, .act = undokeys_act);
