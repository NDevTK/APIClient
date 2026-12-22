/* A frame whose address or markup is unknown. `ifa` is inserted with a `src` computed from navigator.language, which
   holds an example, and `ifb`'s `src` is changed to one, so each navigates to its example and its Document's own
   Location still derives from the language: the child's pathname test forks. The parent then forks on the language
   and changes `ifb` in one arm, and a timer reads which Document each arm's `ifb` shows. `ifn`'s `src` is a
   derivation of location.hash holding no example, which leaves the frame at about:blank; as a `javascript:` URL it
   is a URL sink. `ifs`'s `srcdoc` is markup around the hash, whose encoding leaves `'` alone: a Document of this
   origin (HTML §7.3.2.1 "Creating browsing contexts"), so the markup is an HTML sink whose proof runs in the frame.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_IFRUNK_H
#define ENGINE_HOST_FIXTURE_IFRUNK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* The Document every address under /ifrunk/ answers. */
static const char IFRUNK_CHILD[] =
    "<!doctype html><script>"
    "if (location.pathname === '/ifrunk/de.html') fetch('/api/ifu-childfork');"
    "else fetch('/api/ifu-child?q=' + location.search);"
    "</script>";

static const char HTML_IFRUNK[] =
    "<!doctype html><html><body>"
    "<script>"
    "function ifuFrame(id, k, v) { var f = document.createElement('iframe'); f.id = id; f[k] = v;"
    "  document.body.appendChild(f); return f; }"
    "var ifuL = navigator.language;"
    "var ifuB = ifuFrame('ifb', 'src', 'about:blank');"
    "ifuFrame('ifa', 'src', '/ifrunk/' + ifuL + '.html?a');"
    "ifuB.src = '/ifrunk/' + ifuL + '.html?b';"
    "var ifuN = ifuFrame('ifn', 'src', location.hash.slice(1));"
    "ifuFrame('ifs', 'srcdoc', '<img src=\\'' + location.hash.slice(1) + '\\'>"
    "<script>fetch(\"/api/ifu-srcdoc?t=\" + typeof parent.ifuFrame)<\\/script>');"
    "if (ifuL === 'fr') { ifuB.src = '/ifrunk/' + ifuL + '.html?c'; }"
    "setTimeout(function () {"
    "  fetch('/api/ifu-end?b=' + ifuB.contentWindow.location.search + '&n=' + ifuN.contentWindow.location.protocol);"
    "}, 400);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
