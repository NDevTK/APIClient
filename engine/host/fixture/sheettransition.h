/* The late sheet document (`sheettransition`): a head sheet that arrives after the parse has ended, whose rules give an element
   and a `::before` a transition and the values it would run to. HTML §3.1.6 "Render-blocking mechanism" keeps a frame from the
   document meanwhile, and Chrome 159.0.8154.112 computes no style in it either, so CSS Transitions Level 1 §3's style change
   event finds no before-change style and nothing runs: `D0.L1`, DOMContentLoaded with no sheet, then `load` with it, and no
   `transitionrun`. The page has no script after the sheet, which the parser would hold for it. One of test_forced.c's exploring
   documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SHEETTRANSITION_H
#define ENGINE_HOST_FIXTURE_SHEETTRANSITION_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SHEETTRANSITION[] =
    "<!doctype html><html><head><script>var o = [];"
    "function c() { return [].filter.call(document.styleSheets, function (s) { return s.href; }).length; }"
    "document.addEventListener('DOMContentLoaded', function () { o.push('D' + c()); });"
    "document.addEventListener('transitionrun', function (e) { o.push('R' + e.propertyName); });"
    "function r() { requestAnimationFrame(function () { requestAnimationFrame(function () {"
    " var p = document.getElementById('p');"
    " fetch('/api/sheettransition?seq=' + o.join('.') + '&n=' + document.getAnimations().length"
    " + '&o=' + getComputedStyle(p).opacity + '&w=' + p.offsetWidth); }); }); }"
    "addEventListener('load', function () { o.push('L' + c()); r(); });</script>"
    "<link rel=stylesheet href=\"/sheet/st.css\"></head><body><p id=p class=t>x</p><p class=u>y</p>"
    TF_CANVAS_INK
    "</body></html>";

#endif
