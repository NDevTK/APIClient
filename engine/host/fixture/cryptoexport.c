#include "test_forced_rows.h"

/* The rows of the `cryptoexport` document (fixture/cryptoexport.h). */
static void probes_cryptoexport(const char *js, Probe *tab, int *n) {
    const char *xkreach_why = NULL;
    int xk_reach = 1;
    fold_value_only(&xk_reach, &xkreach_why, js, "/api/xkreach", "d", "ok",
                    "§14.3.6 generateKey over §29.4.3 AES-GCM did not resolve, so NOTHING below is about §29.4.5. "
                    "Its TWO readings are told apart by the record: no /api/xkreach record at all means no flow "
                    "reached this statement — check `jobs run` before reading it as a defect, because every record "
                    "here is behind an await and settles through sc_resolve's JS_EnqueueCallJob, so a run with zero "
             "jobs cannot answer it however much `schedEvents` it reports; a record whose `d` carries `no` means "
                    "generateKey REJECTED and its `n` param names the DOMException");
    const char *xkraw_why = NULL;
    int xk_raw = 1;
    fold_row(&xk_raw, &xkraw_why, xk_reach, xkreach_why);
    fold_value_only(&xk_raw, &xkraw_why, js, "/api/xkraw", "d", "ok",
                    "§29.4.5 step 2's `raw` arm did not hand back the key's 32 octets: `d` carries `wrong` (the "
                    "ArrayBuffer came back a different length than §29.4.3 step 3 drew), or a DOMException name (the "
                    "arm threw where the standard defines no throw for `raw`), or two values (the flow forked over a "
                    "length this statement pins with a literal)");
    const char *xkjwk_why = NULL;
    int xk_jwk = 1;
    fold_row(&xk_jwk, &xkjwk_why, xk_reach, xkreach_why);
    fold_value_only(&xk_jwk, &xkjwk_why, js, "/api/xkjwk", "kty", "oct",
                    "§29.4.5 step 2's `jwk` arm did not set `kty` to \"oct\" — or it threw, in which case `kty` "
                    "carries the DOMException name instead, which is the same param deliberately so that a throw "
                    "cannot read as an absent record");
    fold_value_only(&xk_jwk, &xkjwk_why, js, "/api/xkjwk", "alg", "A256GCM",
                    "§29.4.5's `alg` sub-step answered the wrong clause for a 256-bit key. Its three clauses are "
                    "128/192/256 against A128GCM/A192GCM/A256GCM and it has NO Otherwise, so a wrong value here is "
                    "the length selector disagreeing with §29.4.3 step 8's `length`, not a page's input");
    fold_value_only(&xk_jwk, &xkjwk_why, js, "/api/xkjwk", "ext", "true",
                    "§29.4.5's `ext` sub-step did not copy the [[extractable]] slot this statement set to true");
    fold_value_only(&xk_jwk, &xkjwk_why, js, "/api/xkjwk", "ops", "encrypt.decrypt",
                    "§29.4.5's `key_ops` sub-step did not answer §9's recognized ORDER. The statement asked for "
                    "['encrypt','decrypt'] and §9 lists encrypt before decrypt, so `decrypt.encrypt` here is the two "
                    "walks core/crypto/crypto_key.h keeps as one having come apart, and a membership test would miss "
                    "it");
    const char *xkspki_why = NULL;
    int xk_spki = 1;
    fold_row(&xk_spki, &xkspki_why, xk_reach, xkreach_why);
    fold_value_only(&xk_spki, &xkspki_why, js, "/api/xkspki", "d", "NotSupportedError",
                    "§29.4.5 step 2's `Otherwise: throw a NotSupportedError` did not fire for \"spki\": `d` carries "
                    "`resolved` (an AES-GCM key was exported in a format §29.4.5 defines no arm for) or another "
                    "DOMException name (the refusal happened for a different reason than the format)");
    const Probe rows[] = {
        { "xk-reach", xk_reach, "/api/xkreach", SESS_EXPLORE, xkreach_why },
        { "xk-raw", xk_raw, "/api/xkraw", SESS_EXPLORE, xkraw_why },
        { "xk-jwk", xk_jwk, "/api/xkjwk", SESS_EXPLORE, xkjwk_why },
        { "xk-spki", xk_spki, "/api/xkspki", SESS_EXPLORE, xkspki_why },
    };
    probes_append(tab, n, rows, (int)COUNTOF(rows));
}

TF_ROWS(probes_cryptoexport);
