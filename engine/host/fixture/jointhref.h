/* THE JOINT-ADDRESS DOCUMENT: the first question after the query's first read is over `location.href`, whose root
   joins the query and the fragment, and a program question over an absent global stands between it and the
   markup write of the decoded query. A candidate delivering the query passes the first recorded slot, which
   touches its delivery, and replays the second to the write instead of leaving the path at the first.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_JOINTHREF_H
#define ENGINE_HOST_FIXTURE_JOINTHREF_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_JOINTHREF[] =
    "<!doctype html><html><body>"
    "<div id='jhOut'></div>"
    "<script>"
    "var jhLang = new URL(location.href).searchParams.get('lang');"
    "if (jhLang) fetch('/api/jh/lang');"
    "if (window.jhFlag) fetch('/api/jh/flag');"
    "document.getElementById('jhOut').innerHTML = decodeURIComponent(location.search.slice(1));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
