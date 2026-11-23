/* The mid-token load document: a load by HTML §7.5.2 Loading HTML documents whose inline script forks on absent
   app state (`state.flag`), followed by 5,000 spans of 41 bytes, each holding a named and a hexadecimal character reference in an attribute
   value and a named one in data. The load fills its parser one rest unit of input bytes at a time
   (solver/rest_unit.h), an odd unit length puts each fill's end at a different byte of a span, and the two arms
   take turns at the one parser, so an arm resumes a tokenizer its last fill left inside a tag name, an attribute
   or a character reference. The box is `hidden`, so the spans make no boxes to lay out. The arms differ in the
   tree: the true arm appends an `em` to the box first. The closing script reports the arm, the spans, the spans
   whose title and text decoded, and the `em`s: Chrome 153.0.8010.12 (Playwright) reports `A-5000-5000-1` and
   `B-5000-5000-0`.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_LOADSPLIT_H
#define ENGINE_HOST_FIXTURE_LOADSPLIT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

#define LOADSPLIT_U1 "<span title=\"x&amp;y&#x41;z\">t&lt;</span>"
#define LOADSPLIT_U10 LOADSPLIT_U1 LOADSPLIT_U1 LOADSPLIT_U1 LOADSPLIT_U1 LOADSPLIT_U1 \
                      LOADSPLIT_U1 LOADSPLIT_U1 LOADSPLIT_U1 LOADSPLIT_U1 LOADSPLIT_U1
#define LOADSPLIT_U100 LOADSPLIT_U10 LOADSPLIT_U10 LOADSPLIT_U10 LOADSPLIT_U10 LOADSPLIT_U10 \
                       LOADSPLIT_U10 LOADSPLIT_U10 LOADSPLIT_U10 LOADSPLIT_U10 LOADSPLIT_U10
#define LOADSPLIT_U1000 LOADSPLIT_U100 LOADSPLIT_U100 LOADSPLIT_U100 LOADSPLIT_U100 LOADSPLIT_U100 \
                        LOADSPLIT_U100 LOADSPLIT_U100 LOADSPLIT_U100 LOADSPLIT_U100 LOADSPLIT_U100

static const char HTML_LOADSPLIT[] =
    "<!doctype html><html><body><div id=lsBox hidden>"
    "<script>"
    "var lsArm = state.flag ? 'A' : 'B';"
    "if (lsArm === 'A') document.getElementById('lsBox').appendChild(document.createElement('em'));"
    "</script>"
    LOADSPLIT_U1000 LOADSPLIT_U1000 LOADSPLIT_U1000 LOADSPLIT_U1000 LOADSPLIT_U1000
    "</div>"
    "<script>"
    "var lsB = document.getElementById('lsBox'), lsS = lsB.getElementsByTagName('span'), lsOk = 0, lsI;"
    "for (lsI = 0; lsI < lsS.length; lsI++)"
    "  if (lsS[lsI].title === 'x&yAz' && lsS[lsI].textContent === 't<') lsOk++;"
    "fetch('/api/loadsplit?v=' + lsArm + '-' + lsS.length + '-' + lsOk + '-' + lsB.getElementsByTagName('em').length);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
