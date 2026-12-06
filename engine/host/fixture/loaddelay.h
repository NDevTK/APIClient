/* The load-event delay document: HTML §13.2.7 "The end" step 10 waits until nothing delays the load event, and an
   image's fetch is one such thing (§4.8.4.3.5 for an eager `<img>` and a `new Image()`, §4.10.5.1.19 for an Image
   Button). Each element's own `load` listener sets a flag, and the window's `load` listener reports the three
   flags with a `fetch()`'s, which delays nothing; a script-inserted stylesheet is a fourth (§4.2.4). Chrome for Testing 155.0.8059.84, headless, every image answered
   2 s late: each image's `load` precedes the window's, and a fetch answered as late does not. One of
   test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_LOADDELAY_H
#define ENGINE_HOST_FIXTURE_LOADDELAY_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_LOADDELAY[] =
    "<!doctype html><html><body>"
    "<img id='ldMarkup' src='/img/ld1.png'>"
    "<input type='image' id='ldButton' src='/img/ld3.png'>"
    "<script>"
    "var ldA = '0', ldB = '0', ldC = '0', ldD = '0', ldF = '0';"
    "document.getElementById('ldMarkup').addEventListener('load', function () { ldA = '1'; });"
    "document.getElementById('ldButton').addEventListener('load', function () { ldC = '1'; });"
    "var ldImg = new Image();"
    "ldImg.addEventListener('load', function () { ldB = '1'; });"
    "ldImg.src = '/img/ld2.png';"
    "var ldLink = document.createElement('link');"
    "ldLink.rel = 'stylesheet';"
    "ldLink.addEventListener('load', function () { ldD = '1'; });"
    "ldLink.href = '/sheet/ld.css';"
    "document.head.appendChild(ldLink);"
    "fetch('/data/ld.txt').then(function () { ldF = '1'; });"
    "addEventListener('load', function () {"
    "  fetch('/api/ldload?a=' + ldA + '&b=' + ldB + '&c=' + ldC + '&d=' + ldD + '&f=' + ldF);"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
