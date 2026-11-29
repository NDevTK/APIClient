/* The bidi order document (`bidiorder`): two lines in DejaVu Sans at 50px under `white-space: pre`, each three
   spans of one text node, whose positions are UAX #9's L2 reordering of a line for display
   (core/layout/text_run.h's TextRunVisualLine): Hebrew spans on a left-to-right line, placed right to left,
   and Latin spans on a `direction: rtl` line, placed left to right after the Hebrew. A Range over each of the
   first Hebrew span's two letters reports the right-to-left cluster placement. test_forced.c's probes hold
   each left edge and width to Chrome for Testing 155.0.8059.84's getBoundingClientRect() over the same pinned
   face file loaded by @font-face.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_BIDIORDER_H
#define ENGINE_HOST_FIXTURE_BIDIORDER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

#define BO_LINE(dir) "<div style=\"font-family:'DejaVu Sans';font-size:50px;width:1000px;white-space:pre" dir "\">"

static const char HTML_BIDIORDER[] =
    "<!doctype html><html><body style=\"margin:0\">"
    BO_LINE("") "<span id=a1>&#x5d0;&#x5d1;</span><span id=a2>&#x5d2;&#x5d3;</span><span id=a3>xy</span></div>"
    BO_LINE(";direction:rtl") "<span id=b1>ab</span><span id=b2>cd</span><span id=b3>&#x5d0;&#x5d1;</span></div>"
    "<script>"
    "var boQ = [], boI = ['a1', 'a2', 'a3', 'b1', 'b2', 'b3'];"
    "for (var i = 0; i < boI.length; i++) {"
    "  var q = document.getElementById(boI[i]).getBoundingClientRect();"
    "  boQ.push(boI[i] + 'x=' + q.left, boI[i] + 'w=' + q.width);"
    "}"
    "var boT = document.getElementById('a1').firstChild, boR = document.createRange();"
    "for (var k = 0; k < 2; k++) {"
    "  boR.setStart(boT, k); boR.setEnd(boT, k + 1);"
    "  var r = boR.getBoundingClientRect();"
    "  boQ.push('r' + k + 'x=' + r.left, 'r' + k + 'w=' + r.width);"
    "}"
    "fetch('/api/bidiorder?' + boQ.join('&'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#undef BO_LINE

#endif
