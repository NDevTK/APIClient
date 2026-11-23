/* The failed script `error` document: HTML §4.12.1.1 "execute the script element" step 4, "If el's result is null,
   then fire an event named error at el, and return", a fire inside the algorithm rather than a queued task. `seo`
   is a deferred script answered 404 (E, the microtask its listener queues Em) before a deferred script that loads
   (K) and DOMContentLoaded (D); `sed` is the same pair inserted by a script with `async` false, the list of scripts
   that will execute in order as soon as possible. Chrome 153.0.8010.12 (Playwright): `seq=E.Em.K.D&dyn=E.Em.K`.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SCRIPTERR_H
#define ENGINE_HOST_FIXTURE_SCRIPTERR_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SCRIPTERR[] =
    "<!doctype html><html><body>"
    "<script>var seo = [], sed = [];"
    "document.addEventListener('DOMContentLoaded', function () { seo.push('D'); });"
    "window.addEventListener('load', function () { setTimeout(function () {"
    " fetch('/api/scripterr?seq=' + seo.join('.') + '&dyn=' + sed.join('.')); }, 0); });"
    "var sa = document.createElement('script'); sa.async = false; sa.src = '/chunk/semissing2.js';"
    "sa.onerror = function () { sed.push('E'); Promise.resolve().then(function () { sed.push('Em'); }); };"
    "document.body.appendChild(sa);"
    "var sb = document.createElement('script'); sb.async = false; sb.src = '/chunk/seok2.js';"
    "document.body.appendChild(sb);</script>"
    "<script defer src=\"/chunk/semissing1.js\""
    " onerror=\"seo.push('E'); Promise.resolve().then(function () { seo.push('Em'); })\"></script>"
    "<script defer src=\"/chunk/seok1.js\"></script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
