/* The relinked-node document (`cowrelink`): a node the boot flow creates, links into the body, unlinks, and then
 * appends to a DocumentFragment it also created, before a fork on `location.hash`. The body's link and unlink
 * are captured in the delta (the document is older than the flow), and the fork's context switch unapplies and
 * reapplies that delta, so each world reads the tree the switch left: the node's parent is the fragment, the
 * fragment's only child is the node, and the body no longer contains it. Each arm reports `ok` when all of that
 * reads true and `torn` otherwise. One of test_forced.c's exploring documents (its TF_DOCS table); it ends with
 * TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_COWRELINK_H
#define ENGINE_HOST_FIXTURE_COWRELINK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_COWRELINK[] =
    "<!doctype html><html><body><p id=crlTail></p>"
    "<script>"
    "var crlN = document.createElement('div'), crlF = document.createDocumentFragment();"
    "document.body.appendChild(crlN);"
    "document.body.removeChild(crlN);"
    "crlF.appendChild(crlN);"
    "function crlRead() {"
    "  return crlN.parentNode === crlF && crlF.firstChild === crlN && crlF.childNodes.length === 1 &&"
    "         !document.body.contains(crlN) ? 'ok' : 'torn';"
    "}"
    "if (location.hash === '#keep') fetch(crlRead() === 'ok' ? '/api/crl-keep-ok' : '/api/crl-keep-torn');"
    "else fetch(crlRead() === 'ok' ? '/api/crl-other-ok' : '/api/crl-other-torn');"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
