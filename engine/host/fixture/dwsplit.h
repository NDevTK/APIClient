/* The mid-token write document: five streams opened by HTML §8.4.1 Opening the input stream, each left mid-token
   by its last write before a fork on absent app state (`state.flag`), so the arm that writes second resumes a
   tokenizer standing inside a token: a tag name (`<sp`), an attribute value after a completed attribute
   (`title="x`), a named character reference in data (`&am`, then `p;` or `acr;`), a hexadecimal one in an
   attribute value (`&#x4`), and a tag name after table text (`ab<t`, the pending table character tokens of
   HTML §13.2.6.4.10 'The "in table text" insertion mode'). Each arm
   finishes every stream its own way and reports its arm and, per stream, whether the body serializes as
   Chrome 153.0.8010.12 (Playwright) serializes the same writes.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_DWSPLIT_H
#define ENGINE_HOST_FIXTURE_DWSPLIT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_DWSPLIT[] =
    "<!doctype html><html><body>"
    "<script>"
    "var dsD = [], dsI, dsF;"
    "for (dsI = 0; dsI < 5; dsI++) {"
    "  dsF = document.createElement('iframe'); document.body.appendChild(dsF);"
    "  dsD.push(dsF.contentDocument); dsD[dsI].open();"
    "}"
    "dsD[0].write('<div id=r><sp');"
    "dsD[1].write('<div id=r><b class=k title=\"x');"
    "dsD[2].write('<div id=r>x&am');"
    "dsD[3].write('<div id=r title=\"&#x4');"
    "dsD[4].write('<table id=r>ab<t');"
    "var dsArm = state.flag ? 'A' : 'B';"
    "var dsRest = {"
    "  A: ['an title=A>a</span></div>', 'A\">1</b></div>', 'p;A</div>', '1;\">a</div>',"
    "      'r><td>1</td></tr></table>'],"
    "  B: ['an title=B lang=b>b</span></div>', 'B\" lang=q>2</b></div>', 'acr;B</div>', '2;\">b</div>',"
    "      'body><tr><td>2</td></tr></tbody></table>']"
    "};"
    "var dsWant = {"
    "  A: ['<div id=\"r\"><span title=\"A\">a</span></div>', '<div id=\"r\"><b class=\"k\" title=\"xA\">1</b></div>',"
    "      '<div id=\"r\">x&amp;A</div>', '<div id=\"r\" title=\"A\">a</div>',"
    "      'ab<table id=\"r\"><tbody><tr><td>1</td></tr></tbody></table>'],"
    "  B: ['<div id=\"r\"><span title=\"B\" lang=\"b\">b</span></div>',"
    "      '<div id=\"r\"><b class=\"k\" title=\"xB\" lang=\"q\">2</b></div>', '<div id=\"r\">x\\u0101B</div>',"
    "      '<div id=\"r\" title=\"B\">b</div>', 'ab<table id=\"r\"><tbody><tr><td>2</td></tr></tbody></table>']"
    "};"
    "var dsGot = [];"
    "for (dsI = 0; dsI < 5; dsI++) {"
    "  dsD[dsI].write(dsRest[dsArm][dsI]); dsD[dsI].close();"
    "  var dsH = dsD[dsI].body.innerHTML;"
    "  dsGot.push(dsH === dsWant[dsArm][dsI] ? 'ok' : 'BAD' + dsI + ':' + encodeURIComponent(dsH));"
    "}"
    "fetch('/api/dwsplit?v=' + dsArm + '-' + dsGot.join('.'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
