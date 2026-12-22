/* THE SEED-AT-BASELINE DOCUMENT: a markup `<script src>` admitted by its nonce under `script-src-elem 'nonce-sbOK'`,
   whose `sbRender` writes the fragment into innerHTML and is never called by the page, then an inline script that
   rewrites that element's nonce to one the policy refuses and forks on the fragment. The rewrite runs before the
   fork, so it stands in the base chain every exploring member shares. The sink is reached only by the orphan drive of
   `sbRender`, so its candidate cannot start at a snapshot (solve.c's cut_refusal, `drive-chain`) and re-runs the
   document from the baseline. A browser loading the candidate's address prepares the external script with the nonce
   the markup gave it, so the candidate loads it and fires (`script-src-attr 'unsafe-inline'` admits the payload's
   handler), which is no finding, since only the engine calls `sbRender`; a seed whose park read the outgoing member's chain refuses it, and its inline script fetches /api/sbmiss.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SEEDBASE_H
#define ENGINE_HOST_FIXTURE_SEEDBASE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SEEDBASE[] =
    "<!doctype html><html><head>"
    "<meta http-equiv=\"Content-Security-Policy\" content=\"script-src-elem 'nonce-sbOK'; script-src-attr 'unsafe-inline'\">"
    "</head><body><div id='sbOut'></div>"
    "<script nonce='sbOK' id='sbLate' src='/chunk/sblate.js'></script>"
    "<script nonce='sbOK'>"
    "if (typeof sbRender !== 'function') fetch('/api/sbmiss');"
    "document.getElementById('sbLate').setAttribute('nonce', 'sbBAD');"
    "if (location.hash === '#sbfork') fetch('/api/sbarm');"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
