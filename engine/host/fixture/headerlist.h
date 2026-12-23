/* A header list a page makes long: three hundred names appended, one of them twice and one set, then read back by name and
   by iteration (Fetch §2.2.2 Headers, §5.1 Headers class). Each append looks its name up and reads no pair, so building the
   list costs its length and not its square (core/fetch/headers.c's PAIRS_NAMES). One of test_forced.c's exploring documents
   (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_HEADERLIST_H
#define ENGINE_HOST_FIXTURE_HEADERLIST_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_HEADERLIST[] =
    "<!doctype html><html><body><script>"
    "var hl = new Headers(), hlOrder = '', hlLast = '', hlCount = 0;"
    "for (var i = 0; i < 300; i++) hl.append('X-Hl-' + (999 - i), i);"
    "hl.append('x-hl-990', 'again'); hl.set('X-HL-980', 'set'); hl.delete('x-hl-970'); hl.append('Set-Cookie', 'b=2');"
    "hl.append('set-cookie', 'a=1');"
    "hl.delete('absent'); hl.append('X-Hl-970', 'back');"
    "for (var p of hl) { if (p[0] === 'set-cookie') hlOrder += p[1]; else if (!(hlLast < p[0])) hlOrder += '!'; hlLast = p[0]; hlCount++; }"
    "fetch('/api/hdl?joined=' + encodeURIComponent(hl.get('X-hl-990')) + '&set=' + hl.get('x-hl-980') + '&back=' + hl.get('x-hl-970') +"
    "      '&has=' + hl.has('x-hl-971') + '&gone=' + hl.has('x-hl-1') + '&n=' + hlCount + '&order=' + encodeURIComponent(hlOrder));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
