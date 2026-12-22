/* CSP §6.4.2.1's frame-ancestors navigation response check and HTML §7.7's X-Frame-Options: a frame whose response refuses its
   embedder shows an opaque document, runs nothing and fires `load` once, and the embedder sees no violation event. Two paths
   load one frame with a response that refuses and one that admits. The values are Chrome 159.0.8154.112's on the same page. */
#ifndef ENGINE_HOST_FIXTURE_FRAMING_H
#define ENGINE_HOST_FIXTURE_FRAMING_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FRAMING[] =
    "<!doctype html><html><head></head><body><iframe id=frP></iframe><script>\n"
    "var frN = location.hash === '#two' ? 'two' : 'one', frR = [], frL = {}, frV = 0, frP = document.getElementById('frP');\n"
    "var frK = ['path', 'report', 'both', 'pair', 'same'];\n"
    "document.addEventListener('securitypolicyviolation', function () { frV++; });\n"
    "function frD(f) { return f.contentDocument === null ? 'null' : f.contentDocument.body.firstChild.data; }\n"
    "frK.forEach(function (k) {\n"
    "  var f = document.createElement('iframe');\n"
    "  f.id = 'fr-' + k; f.onload = function () { frL[k] = (frL[k] || 0) + 1; }; f.src = '/framing/' + k; document.body.appendChild(f);\n"
    "});\n"
    "frP.src = frN === 'one' ? '/framing/deny' : '/framing/self';\n"
    "setTimeout(function () {\n"
    "  fetch('/api/fr-done-' + frN + '?d=' + frK.map(function (k) { return k + (frD(document.getElementById('fr-' + k)) === 'null' ? 'null' : 'ran' + frL[k]); }).join() +\n"
    "    '&p=' + frD(frP) + '&v=' + frV + '&r=' + frR.sort().join());\n"
    "}, 700);\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

/* The responses at /framing/<name>, each with its framing fields; every body is FRAMING_BODY. */
#define FRAMING_BODY "<body>ran<script>parent.frR.push(location.pathname.slice(9))</script>"
static const struct { const char *name, *field, *value; } FRAMING_FIELDS[] = {
    { "self", "content-security-policy", "frame-ancestors 'self'" },
    { "path", "content-security-policy", "frame-ancestors https://x.test/p" },
    { "report", "content-security-policy-report-only", "frame-ancestors 'none'" },
    { "deny", "x-frame-options", "DENY" },
    { "same", "x-frame-options", "SameOrigin" },
    { "both", "x-frame-options", "DENY" },
    { "both", "content-security-policy", "frame-ancestors 'self'" },
    { "pair", "x-frame-options", "SAMEORIGIN, DENY" },
};

#endif
