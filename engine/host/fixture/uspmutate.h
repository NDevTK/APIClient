/* The query mutation document: a URLSearchParams parsed from `location.search`, appended to, deleted from and set, then
   read into a branch and a markup sink and sent as a request body, each of which derives from the query.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_USPMUTATE_H
#define ENGINE_HOST_FIXTURE_USPMUTATE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_USPMUTATE[] =
    "<!doctype html><html>"
    "<body>"
    "<div id='uspOut'></div>"
    "<script>"
    "var uspM = new URLSearchParams(location.search);"
    "uspM.append('a', '1');"
    "uspM.delete('b');"
    "uspM.set('c', 'yes');"
    "if (uspM.get('mode') === 'admin') fetch('/api/uspm-get');"
    "document.getElementById('uspOut').innerHTML = uspM.get('q');"
    "fetch('/api/uspb', { method: 'POST', body: uspM });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
