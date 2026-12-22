#include "test_forced_rows.h"
#include "test_forced_host.h"
#include "fixture/clipboardkeys.h"

static size_t g_cb_handed;

static void clipboardkeys_act(JSContext *ctx) {
    person_keys_hand(ctx, "cb", CLIPBOARDKEYS_KEYS, COUNTOF(CLIPBOARDKEYS_KEYS), &g_cb_handed);
}

/* The rows of the `clipboardkeys` document (fixture/clipboardkeys.h), one a case of the page's list:
   the value, the selection and the events after each key. */
static void probes_clipboardkeys(const char *js, Probe *tab, int *n) {
    static const char *const R[] = {
        "hello.1-3.beforecopy%2540i.%253D.truetruetruetrueuninitialized0.copy%2540i.%253D.truetruetruetrueuniniti"
        "alized0",
        "hello.2-2.beforecopy%2540i.%253D.truetruetruetrueuninitialized0.copy%2540i.%253D.truetruetruetrueuniniti"
        "alized0",
        "hlo.1-1.beforecut%2540i.%253D.truetruetruetrueuninitialized0.cut%2540i.%253D.truetruetruetrueuninitializ"
        "ed0.beforeinput%2540i.deleteByCut.null.input%2540i.deleteByCut.null",
        "hello.2-2.beforecut%2540i.%253D.truetruetruetrueuninitialized0.cut%2540i.%253D.truetruetruetrueuninitial"
        "ized0",
        "hello.1-3.beforecopy%2540i.%253D.truetruetruetrueuninitialized0.copy%2540i.%253D.truetruetruetrueuniniti"
        "alized0_"
        "hello.3-3.paste%2540i.text%252Fplain%253Del.truetruetruetrueuninitialized1.beforeinput%2540i.insertFromP"
        "aste.el.input%2540i.insertFromPaste.el",
        "helloel.7-7.paste%2540i.text%252Fplain%253Del.truetruetruetrueuninitialized1.beforeinput%2540i.insertFro"
        "mPaste.el.input%2540i.insertFromPaste.el",
        "a%250Ab%250A.0-4.beforecopy%2540t.%253D.truetruetruetrueuninitialized0.copy%2540t.%253D.truetruetruetrue"
        "uninitialized0",
        "xa%2520b.4-4.paste%2540i.text%252Fplain%253Da%250Ab%250A.truetruetruetrueuninitialized1.beforeinput%2540"
        "i.insertFromPaste.a%250Ab%250A.input%2540i.insertFromPaste.a%2520b",
        "xa%250Ab%250A.5-5.paste%2540t.text%252Fplain%253Da%250Ab%250A.truetruetruetrueuninitialized1.beforeinput"
        "%2540t.insertFromPaste.a%250Ab%250A.input%2540t.insertFromPaste.a%250Ab%250A_"
        "xa%250Ab%250Aa%250Ab%250A.9-9.paste%2540t.text%252Fplain%253Da%250Ab%250A.truetruetruetrueuninitialized1"
        ".beforeinput%2540t.insertFromPaste.a%250Ab%250A.input%2540t.insertFromPaste.a%250Ab%250A",
        "hello.1-3.beforecopy%2540i.%253D.truetruetruetrueuninitialized0.copy%2540i.%253D.truetruetruetrueuniniti"
        "alized0_"
        "hS1lo.3-3.paste%2540i.text%252Fplain%253DS1.truetruetruetrueuninitialized1.beforeinput%2540i.insertFromP"
        "aste.S1.input%2540i.insertFromPaste.S1",
        "hello.1-3.beforecopy%2540i.%253D.truetruetruetrueuninitialized0.copy%2540i.%253D.truetruetruetrueuniniti"
        "alized0_"
        "hello.3-3.paste%2540i.text%252Fplain%253Del.truetruetruetrueuninitialized1.beforeinput%2540i.insertFromP"
        "aste.el.input%2540i.insertFromPaste.el",
        "hello.1-3.beforecopy%2540i.%253D.truetruetruetrueuninitialized0.copy%2540i.%253D.truetruetruetrueuniniti"
        "alized0_"
        "hello.3-3.paste%2540i.text%252Fplain%253Del.truetruetruetrueuninitialized1.beforeinput%2540i.insertFromP"
        "aste.el.input%2540i.insertFromPaste.el",
        "hello.2-2.beforecopy%2540i.%253D.truetruetruetrueuninitialized0.copy%2540i.%253D.truetruetruetrueuniniti"
        "alized0_"
        "heS3llo.4-4.paste%2540i.text%252Fplain%253DS3.truetruetruetrueuninitialized1.beforeinput%2540i.insertFro"
        "mPaste.S3.input%2540i.insertFromPaste.S3",
        "hello.1-3.beforecut%2540i.%253D.truetruetruetrueuninitialized0.cut%2540i.%253D.truetruetruetrueuninitial"
        "ized0_"
        "hS4lo.3-3.paste%2540i.text%252Fplain%253DS4.truetruetruetrueuninitialized1.beforeinput%2540i.insertFromP"
        "aste.S4.input%2540i.insertFromPaste.S4",
        "hello.1-3.paste%2540i.text%252Fplain%253DS4.truetruetruetrueuninitialized1",
        "hello.1-3.paste%2540i.text%252Fplain%253DS4.truetruetruetrueuninitialized1.beforeinput%2540i.insertFromP"
        "aste.S4_"
        "hello.1-3.beforecut%2540i.%253D.truetruetruetrueuninitialized0.cut%2540i.%253D.truetruetruetrueuninitial"
        "ized0.beforeinput%2540i.deleteByCut.null_"
        "hello.1-3.paste%2540i.text%252Fplain%253Del.truetruetruetrueuninitialized1.beforeinput%2540i.insertFromP"
        "aste.el",
        "secret.1-3_secret.1-3_"
        "selret.3-3.paste%2540p.text%252Fplain%253Del.truetruetruetrueuninitialized1.beforeinput%2540p.insertFrom"
        "Paste.el.input%2540p.insertFromPaste.el",
        "12345..select%2540n_"
        "12345..beforecopy%2540n.%253D.truetruetruetrueuninitialized0.copy%2540n.%253D.truetruetruetrueuninitiali"
        "zed0_12345._"
        "1234512345..paste%2540n.text%252Fplain%253D12345.truetruetruetrueuninitialized1.beforeinput%2540n.insert"
        "FromPaste.12345.input%2540n.insertFromPaste.12345",
        "abcdefgh.0-8.beforecopy%2540i.%253D.truetruetruetrueuninitialized0.copy%2540i.%253D.truetruetruetrueunin"
        "itialized0",
        "12._"
        "..paste%2540n.text%252Fplain%253Dabcdefgh.truetruetruetrueuninitialized1.beforeinput%2540n.insertFromPas"
        "te.abcdefgh.input%2540n.insertFromPaste.e",
        "xabcy.4-4.paste%2540m.text%252Fplain%253Dabcdefgh.truetruetruetrueuninitialized1.beforeinput%2540m.inser"
        "tFromPaste.abcdefgh.input%2540m.insertFromPaste.abc",
        "ronly.0-3.beforecopy%2540r.%253D.truetruetruetrueuninitialized0.copy%2540r.%253D.truetruetruetrueuniniti"
        "alized0_"
        "ronly.0-3.beforecut%2540r.%253D.truetruetruetrueuninitialized0.cut%2540r.%253D.truetruetruetrueuninitial"
        "ized0_ronly.0-3.paste%2540r.text%252Fplain%253Dron.truetruetruetrueuninitialized1",
        "qron.4-4.paste%2540i.text%252Fplain%253Dron.truetruetruetrueuninitialized1.beforeinput%2540i.insertFromP"
        "aste.ron.input%2540i.insertFromPaste.ron",
        "qron.4-4.paste%2540i.text%252Fplain%253Dron.truetruetruetrueuninitialized1.beforeinput%2540i.insertFromP"
        "aste.ron.input%2540i.insertFromPaste.ron",
        "qrs.0-2.beforecopy%2540i.%253D.truetruetruetrueuninitialized0.copy%2540i.%253D.truetruetruetrueuninitial"
        "ized0_"
        "qrs.2-2.paste%2540i.text%252Fplain%253Dqr.truetruetruetrueuninitialized1.beforeinput%2540i.insertFromPas"
        "te.qr.input%2540i.insertFromPaste.qr",
        "s.0-0.beforecut%2540i.%253D.truetruetruetrueuninitialized0.cut%2540i.%253D.truetruetruetrueuninitialized"
        "0.beforeinput%2540i.deleteByCut.null.input%2540i.deleteByCut.null_"
        "qrs.2-2.paste%2540i.text%252Fplain%253Dqr.truetruetruetrueuninitialized1.beforeinput%2540i.insertFromPas"
        "te.qr.input%2540i.insertFromPaste.qr",
        "..beforecopy%2540b.%253D.truetruetruetrueuninitialized0.copy%2540b.%253D.truetruetruetrueuninitialized0_"
        "..cut%2540b.%253D.truetruetruetrueuninitialized0_"
        "..paste%2540b.text%252Fplain%253Dqr.truetruetruetrueuninitialized1",
        "a.1-1.beforecut%2540i.%253D.truetruetruetrueuninitialized0.cut%2540i.%253D.truetruetruetrueuninitialized"
        "0.beforeinput%2540i.deleteByCut.null.input%2540i.deleteByCut.null_"
        "a%25C3%25A9%25F0%259F%2598%2580.4-4.paste%2540i.text%252Fplain%253D%25C3%25A9%25F0%259F%2598%2580.truetr"
        "uetruetrueuninitialized1.beforeinput%2540i.insertFromPaste.%25C3%25A9%25F0%259F%2598%2580.input%2540i.in"
        "sertFromPaste.%25C3%25A9%25F0%259F%2598%2580_"
        "a%25C3%25A9%25F0%259F%2598%2580%25C3%25A9%25F0%259F%2598%2580.7-7.paste%2540i.text%252Fplain%253D%25C3%2"
        "5A9%25F0%259F%2598%2580.truetruetruetrueuninitialized1.beforeinput%2540i.insertFromPaste.%25C3%25A9%25F0"
        "%259F%2598%2580.input%2540i.insertFromPaste.%25C3%25A9%25F0%259F%2598%2580",
    };
    static char name[COUNTOF(R)][24], addr[COUNTOF(R)][24];
    Probe rows[COUNTOF(R)];

    for (size_t i = 0; i < COUNTOF(R); i++) {
        const char *w = NULL;
        int t = 1;

        snprintf(name[i], sizeof name[i], "cb-%zu", i);
        snprintf(addr[i], sizeof addr[i], "/api/cb/%zu", i);
        fold_row(&t, &w, g_cb_handed > 0, "NOT REACHED: the document never asked for the person's first key");
        fold_row(&t, &w, param_value_only_undriven(js, addr[i], "v", R[i]), "a case's events or values are not Chrome's");
        rows[i] = (Probe){ name[i], t, "/api/cb/", SESS_EXPLORE, w };
    }
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_clipboardkeys);
TF_HOST(clipboardkeys, .docs = TF_HOST_DOCS("clipboardkeys"), .person_world = true, .act = clipboardkeys_act);
