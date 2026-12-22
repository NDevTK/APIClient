/* The handparam document: a page that reads its own parameters by hand (the token `name=`, what follows it, up to the
   next `&`, decoded), writes one to innerHTML only where another is present and not empty, and asks a third whether it
   is empty before it opens it. The attacker's address must give each asked parameter a value as well as a name.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_HANDPARAM_H
#define ENGINE_HOST_FIXTURE_HANDPARAM_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_HANDPARAM[] =
    "<!doctype html><html><body><div id='hpOut'></div>"
    "<iframe name='hpFrame'></iframe><a id='hpLink' target='hpFrame'>next</a>"
    "<script>"
    "function hpParam(name) {"
    "  var q = location.search, at = q.indexOf(name + '=');"
    "  return at < 0 ? '' : decodeURIComponent(q.slice(at + name.length + 1).split('&')[0]);"
    "}"
    "if (hpParam('mode')) hpOut.innerHTML = hpParam('html');"
    "var hpNext = hpParam('next');"
    "if (!hpNext) hpNext = '/api/hp/home';"
    "hpLink.href = hpNext; hpLink.click();"
    "fetch('/api/hp/ran?r=ran');"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
