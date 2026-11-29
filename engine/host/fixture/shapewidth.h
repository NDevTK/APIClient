/* The shaped width document (`shapewidth`): twelve runs in the four installed faces at 100px, each a
   `white-space: pre` span, and one run wrapped at a 250px width, whose widths are HarfBuzz's shaping as Blink
   lays it (core/layout/text_run.h): ligatures (DejaVu Sans `office`), GPOS kerning (`AVAWAY`), combining marks,
   Arabic joining and Hebrew, two unpaired surrogates the script writes (which render as U+FFFD), and a line cut
   after a space before a kerned pair. test_forced.c's probes hold each
   width to Chrome for Testing 155.0.8059.84's getBoundingClientRect().width (getClientRects() for the wrapped
   run) over the same pinned face files loaded by @font-face.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SHAPEWIDTH_H
#define ENGINE_HOST_FIXTURE_SHAPEWIDTH_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

#define SW_SPAN(face, text) "<span style=\"font-family:'" face "';font-size:100px;white-space:pre\">" text "</span><br>"

static const char HTML_SHAPEWIDTH[] =
    "<!doctype html><html><body style=\"margin:0\"><div id=swRuns>"
    SW_SPAN("DejaVu Sans", "office")
    SW_SPAN("DejaVu Sans", "AVAWAY")
    SW_SPAN("DejaVu Sans", "e&#x301;")
    SW_SPAN("DejaVu Sans", "a&#x308;&#x323;")
    SW_SPAN("DejaVu Sans", "&#x645;&#x631;&#x62d;&#x628;&#x627;")
    SW_SPAN("DejaVu Sans", "&#x5e9;&#x5dc;&#x5d5;&#x5dd;")
    SW_SPAN("Liberation Sans", "AVAWAY Tokyo")
    SW_SPAN("Liberation Sans", "office fi ffl")
    SW_SPAN("Liberation Serif", "AVAWAY Wave")
    SW_SPAN("DejaVu Sans Mono", "office")
    SW_SPAN("Liberation Sans", "To. Ta Y.")
    SW_SPAN("DejaVu Sans", "")
    "</div><div style=\"font-family:'Liberation Sans';font-size:100px;width:250px\"><span id=swWrap>AVA TAVA</span>"
    "</div>"
    "<script>"
    "var swS = document.getElementById('swRuns').getElementsByTagName('span'), swQ = [];"
    "swS[11].textContent = 'a\\uDC00\\uD800b';"
    "for (var i = 0; i < swS.length; i++) swQ.push('w' + i + '=' + swS[i].getBoundingClientRect().width);"
    "var swR = document.getElementById('swWrap').getClientRects();"
    "swQ.push('n=' + swR.length, 'l0=' + swR[0].width, 'l1=' + swR[1].width);"
    "fetch('/api/shapewidth?' + swQ.join('&'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#undef SW_SPAN

#endif
