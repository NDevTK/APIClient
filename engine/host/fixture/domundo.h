/* The keyed-capture document: after a fork over an absent reply member, the observed arm writes 5000 times each
   to a reflected attribute of a markup element (`title`), to the data of that element's text node, to a markup
   attribute it removes and sets again (`lang`), and to the `title` of an element it created after the fork. The
   first three are state both arms share, so the arm's head holds one entry for each, the first, which holds the
   baseline; the fourth is the arm's own and takes none. The arm then writes `data-k` on n and moves m's `data-k`
   node onto n, so n's identity is entered before the node leaves m's. Each arm reads the six values after each of
   three timer tasks, so it reads after the scheduler has switched between them: the forced arm the markup's t0,
   x, en, no element, m0 and null, the observed arm its last writes, null and m0. One of test_forced.c's exploring documents; it ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_DOMUNDO_H
#define ENGINE_HOST_FIXTURE_DOMUNDO_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_DOMUNDO[] =
    "<!doctype html><html><body>"
    "<p id=s title=t0 lang=en>x</p><b id=m data-k=m0></b><b id=n></b>"
    "<script>"
    "(async function () {"
    "  var rec = await (await fetch('/api/domundo')).json(), s = document.getElementById('s'), t = s.firstChild,"
    "      m = document.getElementById('m'), n = document.getElementById('n'), d = null, i, k;"
    "  if (!rec.flag) {"
    "    d = document.createElement('div');"
    "    for (i = 0; i < 5000; i++) s.title = 'v' + i;"
    "    for (i = 0; i < 5000; i++) t.data = 'w' + i;"
    "    for (i = 0; i < 5000; i++) { s.removeAttribute('lang'); s.setAttribute('lang', 'l' + i); }"
    "    for (i = 0; i < 5000; i++) d.title = 'u' + i;"
    "    n.setAttribute('data-k', 'n1');"
    "    n.setAttributeNode(m.removeAttributeNode(m.getAttributeNode('data-k')));"
    "  }"
    "  for (k = 0; k < 3; k++) {"
    "    await new Promise(function (f) { setTimeout(f, 0); });"
    "    fetch('/api/domundo-k?a=' + s.title + '&t=' + t.data + '&l=' + s.getAttribute('lang') +"
    "          '&d=' + (d ? d.title : 'none') + '&m=' + m.getAttribute('data-k') +"
    "          '&n=' + n.getAttribute('data-k') + '&k=' + k);"
    "  }"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
