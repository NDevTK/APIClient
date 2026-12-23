/* A page that navigates to its own address where it was opened from nowhere, as a page does to give itself a referrer. The
   request is an attacker's to shape through its query: at another path the server answers another page.
   Two of test_forced.c's exploring documents (its TF_DOCS table). Each ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_SELFNAVIGATE_H
#define ENGINE_HOST_FIXTURE_SELFNAVIGATE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SELFNAVIGATE[] =
    "<!doctype html><html><body><p id='selfNavOut'></p><script>"
    "if (document.referrer == '') location.href = location.href;"
    "</script>" TF_CANVAS_INK "</body></html>";

/* A request the attacker shapes through the path alone, which is then its attack: it states that the server was not asked. */
static const char HTML_PATHREQUEST[] =
    "<!doctype html><html><body><script>"
    "fetch('/api/pathreq?at=' + location.pathname);"
    "</script>" TF_CANVAS_INK "</body></html>";

#endif
