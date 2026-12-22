/* The fragment written as markup under a policy that no breakout passes: `ttmarkup` requires Trusted Types and throws at the
   write, and `cspmarkup` admits scripts by a nonce alone, which no event handler has. Each search is stated as parked, with
   the directive that refused it. */
#ifndef ENGINE_HOST_FIXTURE_CSPMARKUP_H
#define ENGINE_HOST_FIXTURE_CSPMARKUP_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TTMARKUP[] =
    "<!doctype html><html><head><meta http-equiv='Content-Security-Policy' content=\"require-trusted-types-for 'script'\"></head>\n"
    "<body><div id=tmD></div>\n"
    "<script>\n"
    "var tmE = 'none';\n"
    "try { document.getElementById('tmD').innerHTML = decodeURIComponent(location.hash.slice(1)); } catch (e) { tmE = e.name; }\n"
    "fetch('/api/tm-done?e=' + tmE);\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_CSPMARKUP[] =
    "<!doctype html><html><head><meta http-equiv='Content-Security-Policy' content=\"script-src 'nonce-ok'\"></head>\n"
    "<body><div id=kmD></div>\n"
    "<script nonce=ok>\n"
    "document.getElementById('kmD').innerHTML = decodeURIComponent(location.hash.slice(1));\n"
    "fetch('/api/km-done?n=' + document.getElementById('kmD').childNodes.length);\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
