#include "test_forced_rows.h"

/* The rows of the `keydomain` document: an unknown String key whose domain no key of the object's chain lies in
   reads as OrdinaryGet's miss (quickjs.c's GP_KEYDOMAIN, Document and WindowProperties answering by a resting
   walk), and one whose domain a chain key or a supported name lies in keeps both arms. */
static void probes_keydomain(const char *js, Probe *tab, int *n) {
    const char *miss_why = NULL, *keep_why = NULL;
    int miss_tt = 1, keep_tt = 1;

    fold_row(&miss_tt, &miss_why,
             emitted_record_has(js, "/api/kd-b1", "\"door\":\"fetch\"") &&
                 emitted_record_has(js, "/api/kd-b3", "\"door\":\"fetch\""),
             "NOT REACHED: no /api/kd-b1 or /api/kd-b3 record, so the script reading through the unknown key did "
             "not finish");
    fold_row(&miss_tt, &miss_why, !strstr(js, "\"/api/kd-a1\""),
             "a /api/kd-a1 record exists: a read of an ordinary object no link of whose chain holds a key the "
             "unknown key's domain contains took an arm where it hit");
    fold_row(&miss_tt, &miss_why, !strstr(js, "\"/api/kd-a3\""),
             "a /api/kd-a3 record exists: a slot written through the unknown key did not read back what was written");
    fold_row(&miss_tt, &miss_why, !strstr(js, "\"/api/kd-a2\""),
             "a /api/kd-a2 record exists: an element, whose chain is read from storage, took an arm where the "
             "unknown key hit");
    fold_row(&miss_tt, &miss_why,
             emitted_record_has(js, "/api/kd-b6", "\"door\":\"fetch\"") &&
                 emitted_record_has(js, "/api/kd-b7", "\"door\":\"fetch\"") &&
                 emitted_record_has(js, "/api/kd-b11", "\"door\":\"fetch\""),
             "NOT REACHED: no /api/kd-b6, kd-b7 or kd-b11 record, so the document and window reads did not finish");
    fold_row(&miss_tt, &miss_why, !strstr(js, "\"/api/kd-a6\"") && !strstr(js, "\"/api/kd-a11\""),
             "a /api/kd-a6 or kd-a11 record exists: a Document none of whose supported names or chain keys lies in "
             "the unknown key's domain took an arm where it hit");
    fold_row(&miss_tt, &miss_why, !strstr(js, "\"/api/kd-a7\""),
             "a /api/kd-a7 record exists: a WindowProxy none of whose Window's keys, named properties or chain "
             "keys lies in the unknown key's domain took an arm where it hit");
    fold_row(&miss_tt, &miss_why,
             emitted_record_has(js, "/api/kd-b12", "\"door\":\"fetch\"") &&
                 emitted_record_has(js, "/api/kd-b13", "\"door\":\"fetch\""),
             "NOT REACHED: no /api/kd-b12 or kd-b13 record, so the reads keyed by a replace's digits did not finish");
    fold_row(&miss_tt, &miss_why, !strstr(js, "\"/api/kd-a12\""),
             "a /api/kd-a12 record exists: the global `jQuery`, shorter than the expando's length bound (its prefix "
             "and the three digits replace(/\\D/g, \"\") keeps of `3.7.1`), took an arm where it hit");
    fold_row(&miss_tt, &miss_why, !strstr(js, "\"/api/kd-a13\""),
             "a /api/kd-a13 record exists: the global `znNotDigits`, with a non-digit after the prefix of a key "
             "whose tail replace(/\\D/g, \"\") left digits only, took an arm where it hit");
    /* The read's answer holds no example, so neither arm is the one this run observed and both grade derived. */
    fold_row(&keep_tt, &keep_why,
             emitted_record_has(js, "/api/kd-a4", "\"door\":\"fetch\"") &&
                 emitted_record_has(js, "/api/kd-a5", "\"door\":\"fetch\""),
             "an object holding a key the domain contains (`kdNear`), or a name spent on `window.name`, read as a "
             "miss: its hit arm is gone");
    fold_row(&keep_tt, &keep_why,
             emitted_record_has(js, "/api/kd-a8", "\"door\":\"fetch\"") &&
                 emitted_record_has(js, "/api/kd-a9", "\"door\":\"fetch\""),
             "an `img` whose name lies in the unknown key's domain did not keep the hit arm of the Document's or "
             "the WindowProxy's read");
    fold_row(&keep_tt, &keep_why, emitted_record_has(js, "/api/kd-a10", "\"door\":\"fetch\""),
             "a global whose name lies in the unknown key's domain did not keep the hit arm of the WindowProxy's "
             "read");
    fold_row(&miss_tt, &miss_why, !strstr(js, "\"/api/kd-a14\""),
             "a /api/kd-a14 record exists: the global `jQuery123`, whose digits do not begin with the `371` "
             "replace(/\\D/g, \"\") keeps of the version, took an arm where it hit");
    fold_row(&keep_tt, &keep_why, emitted_record_has(js, "/api/kd-a15", "\"door\":\"fetch\""),
             "the global `jQuery3710123`, whose digits lie in the expando's domain, did not keep the hit arm of the "
             "WindowProxy's read");
    fold_row(&miss_tt, &miss_why,
             emitted_record_has(js, "/api/kd-b16", "\"door\":\"fetch\"") && !strstr(js, "\"/api/kd-a16\""),
             "no /api/kd-b16 record, or a /api/kd-a16 one: a name spent on `location.hash`, which is empty or "
             "begins with `#` (HTML §7.2.4's hash getter), took an arm where a key beginning `kd` hit it");
    fold_row(&miss_tt, &miss_why, !strstr(js, "\"/api/kd-a17\"") && !strstr(js, "\"/api/kd-a18\""),
             "a /api/kd-a17 or kd-a18 record exists: a read through `location.hash` hit the key `#`, which the "
             "getter answers as \"\", or `#a b`, whose space the fragment percent-encode set takes");
    fold_row(&keep_tt, &keep_why, emitted_record_has(js, "/api/kd-b17", "\"door\":\"fetch\""),
             "a read through `location.hash` did not keep the arm where it is the key `#x`");
    fold_row(&keep_tt, &keep_why,
             emitted_record_has(js, "/api/kd-b19", "\"door\":\"fetch\"") &&
                 emitted_record_has(js, "/api/kd-b20", "\"door\":\"fetch\"") &&
                 emitted_record_has(js, "/api/kd-b21", "\"door\":\"fetch\"") &&
                 emitted_record_has(js, "/api/kd-b22", "\"door\":\"fetch\"") &&
                 emitted_record_has(js, "/api/kd-b23", "\"door\":\"fetch\"") &&
                 emitted_record_has(js, "/api/kd-b24", "\"door\":\"fetch\""),
             "a write, `in` or `delete` through the unknown key did not keep both the world where it is the member "
             "`kd0.5` and the one where it is none (kd-b19 to kd-b24)");
    fold_row(&miss_tt, &miss_why, !strstr(js, "\"/api/kd-a25\""),
             "a /api/kd-a25 record exists: a write through the unknown key overwrote `zz`, outside its domain");
    fold_row(&keep_tt, &keep_why,
             emitted_record_has(js, "/api/kd-b26", "\"door\":\"fetch\"") &&
                 emitted_record_has(js, "/api/kd-b27", "\"door\":\"fetch\"") &&
                 emitted_record_has(js, "/api/kd-b28", "\"door\":\"fetch\""),
             "the member a write through the unknown key filled enumerated as its example's name, so a test of it "
             "against `kd0.5` did not keep both arms (kd-b26, kd-b27 for Object.keys, kd-b28 for for-in)");
    fold_row(&keep_tt, &keep_why,
             emitted_record_has(js, "/api/kd-b29", "\"door\":\"fetch\"") &&
                 emitted_record_has(js, "/api/kd-b30", "\"door\":\"fetch\"") &&
                 emitted_record_has(js, "/api/kd-b31", "\"door\":\"fetch\"") &&
                 emitted_record_has(js, "/api/kd-b32", "\"door\":\"fetch\""),
             "hasOwnProperty or Object.hasOwn through the unknown key did not keep both the world where it is the "
             "own member `kd0.5` and the one where it is none (kd-b29 to kd-b32)");
    fold_row(&keep_tt, &keep_why,
             emitted_record_has(js, "/api/kd-b33", "\"door\":\"fetch\"") &&
                 emitted_record_has(js, "/api/kd-b34", "\"door\":\"fetch\""),
             "a for-in yielded the inherited member a write through the unknown key filled on a prototype as its "
             "example's name, so a test of it against `kd0.5` did not keep both arms (kd-b33, kd-b34)");
    const Probe rows[] = {
        { "keydomain-miss", miss_tt, "kdKey", SESS_EXPLORE, miss_why },
        { "keydomain-kept", keep_tt, "kdKey", SESS_EXPLORE, keep_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_keydomain);
