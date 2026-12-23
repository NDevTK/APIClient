/* The clock-bytes document: a page packs the clock's milliseconds into a Uint8Array and spells them in hexadecimal, as a
   time-ordered UUID does. ECMAScript §10.4.5.18 TypedArraySetElement converts each stored value to the element type, so
   each byte reads back below 256, whatever the clock's example is, and the text is twelve digits long. A request states
   its length, and another whether the bytes are the clock's.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CLOCKBYTES_H
#define ENGINE_HOST_FIXTURE_CLOCKBYTES_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CLOCKBYTES[] =
    "<!doctype html><html><body>"
    "<script>"
    "var clkDigits = '0123456789abcdef', clkNow = Date.now(), clkText = '', clkSum = 0;"
    "var clkBytes = new Uint8Array(6);"
    "for (var i = 0; i < 6; i++) clkBytes[i] = clkNow / Math.pow(2, 40 - 8 * i);"
    "for (var i = 0; i < 6; i++) {"
    "  clkText += clkDigits.charAt(clkBytes[i] >>> 4) + clkDigits.charAt(15 & clkBytes[i]);"
    "  clkSum = clkSum * 256 + clkBytes[i];"
    "}"
    "fetch('/api/clk-text?n=' + clkText.length);"
    "fetch('/api/clk-sum?off=' + (clkSum - clkNow));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
