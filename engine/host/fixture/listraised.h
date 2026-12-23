/* Lists of an unknown length that the page writes to in place: reversed, and written past the end, whose length is then the
   larger of the two.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_LISTRAISED_H
#define ENGINE_HOST_FIXTURE_LISTRAISED_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_LISTRAISED[] =
    "<!doctype html><html><body><p id='lrOut'></p><script>"
    "var lrList = location.search.slice(1).split(',');"
    "lrList[2] = 'x';"
    "fetch('/api/lr-long?n=' + lrList.length);"
    "lrList.length = 2;"
    "fetch('/api/lr-cut?n=' + lrList.length + '&cut=' + (lrList[2] === undefined));"
    "document.getElementById('lrOut').innerHTML ="
    "  location.hash.slice(1).split('').reverse().reverse().join('');"
    "</script>" TF_CANVAS_INK "</body></html>";

#endif
