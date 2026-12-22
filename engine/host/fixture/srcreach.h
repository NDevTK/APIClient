/* The source reach document: a markup sink written with a parameter of the address, read through URL and
   URLSearchParams parses of each of its spellings. With fixture/src{container,string,fragment,member,message}.h it
   covers the derivations real bundles put between an address source and a sink, one per element.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SRCREACH_H
#define ENGINE_HOST_FIXTURE_SRCREACH_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* The step of each source-reach document: the arm that holds a value writes it into the element named `n`, and the arm that
   holds none and a throw each report. */
#define TF_SRC_ROW \
    "function srRow(n, f) { try { var v = f(); if (v) { fetch('/api/' + n + '-arm');" \
    "  document.getElementById(n).innerHTML = v; } else fetch('/api/' + n + '-none'); }" \
    "  catch (e) { fetch('/api/' + n + '-threw?n=' + e.name); } }"

static const char HTML_SRCREACH[] =
    "<!doctype html><html>"
    "<body>"
    "<div id='sr1'></div><div id='sr2'></div><div id='sr15'></div><div id='sr16'></div>"
    "<script>"
    TF_SRC_ROW
    "srRow('sr1', function () { return new URLSearchParams(location.search).get('sra'); });"
    "srRow('sr2', function () { return new URL(location.href).searchParams.get('srb'); });"
    "srRow('sr15', function () { return new URL(document.URL).searchParams.get('srn'); });"
    "srRow('sr16', function () { return "
    "  new URL(location.origin + location.pathname + location.search).searchParams.get('sro'); });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The same sources are read and the markup sink is reached with a constant alone: reached, and not tainted. */
static const char HTML_SRCREACHNEG[] =
    "<!doctype html><html><body>"
    "<div id='srnOut'></div>"
    "<script>"
    "var srnQ = new URLSearchParams(location.search).get('srz');"
    "var srnH = location.hash.slice(1);"
    "document.getElementById('srnOut').innerHTML = '<b>srn-constant</b>';"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
