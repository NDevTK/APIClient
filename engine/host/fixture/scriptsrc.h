/* THE SCRIPT-SOURCE DOCUMENT: script elements whose address an attacker source supplies. One takes its whole
   address from the fragment, so the attacker points it at its own server and the program that server answers
   runs in the page's origin: an eval finding rooted in the attacker's answer. One appends a query value to a
   fixed host's path, which the attacker cannot move off that host: no such finding, the invented negative
   control. The second document loads a fragment script the same way under `script-src 'self' 'unsafe-inline'`,
   whose §6.7.1.1 pre-request check refuses the attacker's host, so its search is found and never fires. The
   third loads the fragment's address as a module script element, whose program is the module the attacker's
   server writes, which runs in the page's origin as the classic one does. The fourth import()s it, a request
   whose host the fragment decides, and handles both settlements with no further work.
   Exploring documents of test_forced.c (its TF_DOCS table); each ends with TF_CANVAS_INK. */
#ifndef ENGINE_HOST_FIXTURE_SCRIPTSRC_H
#define ENGINE_HOST_FIXTURE_SCRIPTSRC_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

#define SCRIPTSRC_PROGRAM                                                                                         \
    "<script>"                                                                                                    \
    "var ssTo = location.hash.slice(1);"                                                                          \
    "if (ssTo !== '') { var ssEl = document.createElement('script'); ssEl.src = ssTo;"                          \
    "                   document.body.appendChild(ssEl); }"                                                      \
    "var ssP = new URLSearchParams(location.search).get('p');"                                                    \
    "if (ssP !== null) { var ssFx = document.createElement('script'); ssFx.src = 'https://cdn.ss-fixed.test/lib/' + ssP;" \
    "                    document.body.appendChild(ssFx); }"                                                     \
    "</script>"

static const char HTML_SCRIPTSRC[] =
    "<!doctype html><html><body>" SCRIPTSRC_PROGRAM TF_CANVAS_INK "</body></html>";

static const char HTML_SCRIPTSRCCSP[] =
    "<!doctype html><html><head>"
    "<meta http-equiv='Content-Security-Policy' content=\"script-src 'self' 'unsafe-inline'\">"
    "</head><body><script>"
    "var sscTo = location.hash.slice(1);"
    "if (sscTo !== '') { var sscEl = document.createElement('script'); sscEl.src = sscTo;"
    "                    document.body.appendChild(sscEl); }"
    "</script>" TF_CANVAS_INK "</body></html>";

static const char HTML_SCRIPTSRCMODULE[] =
    "<!doctype html><html><body><script>"
    "var ssmTo = location.hash.slice(1);"
    "if (ssmTo !== '') { var ssmEl = document.createElement('script'); ssmEl.type = 'module'; ssmEl.src = ssmTo;"
    "                    document.body.appendChild(ssmEl); }"
    "</script>" TF_CANVAS_INK "</body></html>";

static const char HTML_SCRIPTSRCIMPORT[] =
    "<!doctype html><html><body><script>"
    "var ssiTo = location.hash.slice(1);"
    "if (ssiTo !== '') import(ssiTo).then(function () {}, function () {});"
    "</script>" TF_CANVAS_INK "</body></html>";

#endif
