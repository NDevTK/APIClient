/* THE JSON-STRING-REST DOCUMENT: a JSON.parse of a text whose one member has a key of 200,000 characters and a
   value of 300,000. Each string's body is charged at the JSON tokenizer's rate, many work quanta for these
   tokens, so the parse must offer a suspend point inside each string for no turn to hold the thread for a
   quantum. The answer is the key's length and the value's, reported once the parse has returned.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_JSONSTRREST_H
#define ENGINE_HOST_FIXTURE_JSONSTRREST_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_JSONSTRREST[] =
    "<!doctype html><html><body>"
    "<script>"
    "var jsText = '{\"' + 'k'.repeat(200000) + '\":\"' + 'v'.repeat(300000) + '\"}';"
    "var jsObj = JSON.parse(jsText), jsKey = Object.keys(jsObj)[0];"
    "fetch('/api/json-str?n=' + jsKey.length + '-' + jsObj[jsKey].length);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
