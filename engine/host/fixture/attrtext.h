/* A hole in an attribute of an element whose text the tokenizer reads in a state of its own: a script's src written with a
   message's part, and a textarea's name holding the fragment. The `>` that ends the tag opens that text, so markup behind it
   is none until the element's end tag (HTML §13.2.5.2 to §13.2.5.4).
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_ATTRTEXT_H
#define ENGINE_HOST_FIXTURE_ATTRTEXT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ATTRTEXT[] =
    "<!doctype html><html><body><p id='atBox'></p><script>"
    "atBox.innerHTML = '<textarea name=\"' + decodeURIComponent(location.hash.slice(1)) + '\"></textarea>';"
    "addEventListener('message', function (e) {"
    "  var c = JSON.parse(e.data);"
    "  document.write('<scr' + 'ipt src=\"' + c.atUrl + '\"></scr' + 'ipt>');"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
