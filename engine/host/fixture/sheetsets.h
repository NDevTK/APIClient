/* CSSOM §6.2's style sheet sets, every value Chrome 159.0.8154.112's. In the first half two titled links, an alternate
   one and an untitled one: the first title is the document's, each sheet is listed and none is `disabled`, and only
   the first and the untitled apply. Then a branch on an unknown: one arm toggles the alternate's `disabled`
   attribute, which enables it explicitly, and the other sets its sheet's `disabled` to false, which does not.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SHEETSETS_H
#define ENGINE_HOST_FIXTURE_SHEETSETS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SHEETSETS[] =
    "<!doctype html><html><head>"
    "<link rel=stylesheet title=A href=/sheet/ss1.css><link rel=stylesheet title=B href=/sheet/ss2.css>"
    "<link id=ssc rel='alternate stylesheet' title=C href=/sheet/ss3.css><link rel=stylesheet href=/sheet/ss4.css>"
    "<style title=B>:root{--s5:5}</style>"
    "<script>"
    "function ssApplied() { var c = getComputedStyle(document.documentElement), r = '';"
    "  for (var i = 1; i < 6; i++) r += c.getPropertyValue('--s' + i).trim(); return r; }"
    "addEventListener('load', function () { var l = '', d = 0;"
    "  for (var i = 0; i < 5; i++) { var s = document.styleSheets[i]; l += s.title || '-'; d += s.disabled ? 1 : 0; }"
    "  fetch('/api/sheetsets?on=' + ssApplied() + '&list=' + l + '&dis=' + d);"
    "  if (location.hash === '#t') { ssc.disabled = true; ssc.disabled = false;"
    "    ssc.onload = function () { fetch('/api/sheetsetsend?t=' + ssApplied()); }; }"
    "  else { ssc.sheet.disabled = false; fetch('/api/sheetsetsend?s=' + ssApplied()); } });"
    "</script></head><body>"
    TF_CANVAS_INK
    "</body></html>";

#endif
