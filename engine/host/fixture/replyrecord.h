/* The reply-record documents. `replyrec`: a page that asks for one reply and reports its length in a second
   request, so the store records two answered sends and the page's flow trails the first before it reads it.
   `replynone`: a page that asks for nothing, the control. `replyreferrer`: a parsing-blocking script in the head,
   then a `<meta name=referrer>` (HTML §4.2.5.1) that changes the policy container's referrer policy, then
   `salefloor`'s fork; at the bill listing /api/rr-rp-owed test_forced.c's provider sells every member but the one
   switched in with the allocator at its floor, so the owing member is rebuilt by replay from the baseline and
   re-makes the script's park at its slot under the policy its path had there. `replycsp`: the same shape with a
   `<meta http-equiv=Content-Security-Policy>` (HTML §4.2.5.3) whose `script-src 'unsafe-inline'` would block the
   head script had it been delivered first, so a rebuild that saw the boot flow's meta policy at the script's
   fetch loses the script. Four of test_forced.c's exploring documents (TF_DOCS); each ends with TF_CANVAS_INK,
   which test_forced.c defines before including this file. */
#ifndef ENGINE_HOST_FIXTURE_REPLYRECORD_H
#define ENGINE_HOST_FIXTURE_REPLYRECORD_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_REPLYREC[] =
    "<!doctype html><html><body>"
    "<script>"
    "var rrTrail = 1;"
    "fetch('/api/rr-owed').then(function (r) { return r.text(); })"
    "  .then(function (t) { fetch('/api/rr-done?b=' + t.length); });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_REPLYREFERRER[] =
    "<!doctype html><html><head>"
    "<script src=\"/chunk/rrinit.js\"></script>"
    "<meta name=\"referrer\" content=\"origin\">"
    "</head><body>"
    "<script>"
    "var rrReferrer = location.hash === '#owe';"
    "if (rrReferrer) {"
    "  fetch('/api/rr-rp-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) { fetch('/api/rr-rp-done?b=' + t.length + '&i=' + rrInit); });"
    "} else {"
    "  var rrN = 0; for (var rrI = 0; rrI < 200000; rrI++) rrN += rrI & 1;"
    "  fetch('/api/rr-rp-busy?n=' + rrN);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_REPLYCSP[] =
    "<!doctype html><html><head>"
    "<script src=\"/chunk/rcinit.js\"></script>"
    "<meta http-equiv=\"Content-Security-Policy\" content=\"script-src 'unsafe-inline'\">"
    "</head><body>"
    "<script>"
    "var rrCsp = location.hash === '#owe';"
    "if (rrCsp) {"
    "  fetch('/api/rr-csp-owed').then(function (r) { return r.text(); })"
    "    .then(function (t) {"
    "      fetch('/api/rr-csp-done?b=' + t.length + '&i=' + (typeof rcInit === 'undefined' ? 'none' : rcInit));"
    "    });"
    "} else {"
    "  var rcN = 0; for (var rcI = 0; rcI < 200000; rcI++) rcN += rcI & 1;"
    "  fetch('/api/rr-csp-busy?n=' + rcN);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_REPLYNONE[] =
    "<!doctype html><html><body>"
    "<script>var rrNone = 1;</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
