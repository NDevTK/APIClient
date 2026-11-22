/* The parse checkpoint document. HTML §13.2.6.4.8 'The "text" insertion mode', an end tag whose tag name is
   "script", step 1 ("perform a microtask checkpoint") and HTML §14.2 "Parsing XML documents" ("perform a microtask
   checkpoint, and then prepare the script element"): the first script registers a MutationObserver on the body
   and queues a promise reaction; the parser then inserts a `p` and the second `script`, and the second script
   reads the log. The root is HTML (/api/parsecheckpoint); its iframe is served application/xhtml+xml
   (/api/xmlcheckpoint, PARSECHECKPOINT_XML).
   Chrome 153.0.8010.12 (Playwright) logs `p1,mo2:P.SCRIPT,s2` and `p1,mo2:p.script,s2` for the two pages.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PARSECHECKPOINT_H
#define ENGINE_HOST_FIXTURE_PARSECHECKPOINT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* Both pages' scripts: the observer counts the records of its one callback. */
#define PARSECHECKPOINT_S1 \
    "var log = [];" \
    "new MutationObserver(function (rs) { log.push('mo' + rs.length); }).observe(document.body, { childList: true });" \
    "Promise.resolve().then(function () { log.push('p1'); });"
#define PARSECHECKPOINT_S2(at) "fetch('" at "?log=' + log.join('.'));"

static const char HTML_PARSECHECKPOINT[] =
    "<!doctype html><html><body>"
    "<script>" PARSECHECKPOINT_S1 "</script>"
    "<p id=a></p>"
    "<script>" PARSECHECKPOINT_S2("/api/parsecheckpoint") "</script>"
    "<iframe src=\"/xmlcheckpoint\"></iframe>"
    TF_CANVAS_INK
    "</body></html>";

/* The iframe's document, which the fixture's network serves at any address holding `/xmlcheckpoint`. */
static const char PARSECHECKPOINT_XML[] =
    "<?xml version=\"1.0\"?><html xmlns=\"http://www.w3.org/1999/xhtml\"><body>"
    "<script>" PARSECHECKPOINT_S1 "</script>"
    "<p id=\"a\"></p>"
    "<script>" PARSECHECKPOINT_S2("/api/xmlcheckpoint") "</script>"
    "</body></html>";

#endif
