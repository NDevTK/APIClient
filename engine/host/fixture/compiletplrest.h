/* THE COMPILE-TEMPLATE-REST DOCUMENT: an indirect eval of a program whose untagged template literal holds three
   parts of 300,000 characters each (a head, a middle part and a tail around two substitutions) and whose tagged
   template (String.raw) holds one part of 200,000 characters ending in an escape. Each part's raw text and its
   cooked value are scanned at the script tokenizer's rate, many work quanta for these tokens, so the compile must
   offer a suspend point inside each part for no turn to hold the thread for a quantum. The eval's answer is the
   untagged string's length and the raw string's, reported once the program has run.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_COMPILETPLREST_H
#define ENGINE_HOST_FIXTURE_COMPILETPLREST_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_COMPILETPLREST[] =
    "<!doctype html><html><body>"
    "<script>"
    "var ctSrc = 'var ctT = `' + 'a'.repeat(300000) + '${1}' + 'b'.repeat(300000) + '${2}' + 'c'.repeat(300000)"
    " + '`; var ctR = String.raw`' + 'd'.repeat(200000) + '\\\\n`; ctT.length + \"-\" + ctR.length';"
    "fetch('/api/cmp-tpl?n=' + (0, eval)(ctSrc));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
