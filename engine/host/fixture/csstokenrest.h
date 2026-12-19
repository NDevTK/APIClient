/* The CSS token rest document: the boot program builds a style sheet shaped like canva.com's inline one (a few small
   rules around three @font-face rules whose `src` is one base64 data URL token of about 58, 27 and 52 KiB) and
   inserts it in a `style` element, so HTML §4.2.6's update a style block parses it through
   core/css/css_sheet_build.c's rest units (REST_UNIT_CSS_PARSE_BYTES). Each token is below the quantum's bytes, so
   a parse that offers its yield between tokens (core/css/css_sheet_parse.c's hook) charges each unit one token at
   most, and a unit charged the whole sheet is a parse that offered none.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CSSTOKENREST_H
#define ENGINE_HOST_FIXTURE_CSSTOKENREST_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CSSTOKENREST[] =
    "<!doctype html><html><head></head><body>"
    "<script>"
    "function ctrFont(name, n) {"
    "  return '@font-face{font-family:' + name + ';src:url(data:font/woff2;base64,' + 'QUJD'.repeat(n) +"
    "         ') format(\"woff2\")}';"
    "}"
    "var ctrCss = ':root{--grid-cols: 1;--grid-rows: 1}.ctr{width:100%;height:100vh;position:relative}' +"
    "             ctrFont('ctr1', 14500) + '.ctr b{color:blue}' + ctrFont('ctr2', 6900) + ctrFont('ctr3', 13000) +"
    "             '.ctr i{color:green}';"
    "var ctrStyle = document.createElement('style');"
    "ctrStyle.textContent = ctrCss;"
    "document.head.appendChild(ctrStyle);"
    "fetch('/api/csstokenrest/end?rules=' + ctrStyle.sheet.cssRules.length + '&len=' + ctrCss.length);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
