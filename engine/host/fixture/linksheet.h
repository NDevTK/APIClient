/* The `sheet` of a `link`: CSSOM §6.2's LinkStyle mixin, and §6.1's origin-clean flag. `lsq` reads, in order: a
   link outside the document (n); one loaded, whose sheet is the Document's and names it as its owner; a no-cors
   cross-origin one, whose address is readable and whose rules are a SecurityError; the same with `crossorigin`; one
   answered 404, an empty sheet; one parsed disabled (n), and one disabled now (n). The page then forks on its
   fragment and removes a link in one arm, and a timer reads that link's sheet and how many the links have.
   Chrome 159.0.8154.112: `n.own.ls2.css.SecurityError.1.s0.n.n`, and `s4` or `n3`. One of test_forced.c's
   exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c defines before including
   it. */
#ifndef ENGINE_HOST_FIXTURE_LINKSHEET_H
#define ENGINE_HOST_FIXTURE_LINKSHEET_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_LINKSHEET[] =
    "<!doctype html><html><head>"
    "<link id=lsa rel=stylesheet href='/sheet/ls1.css'>"
    "<link id=lsx rel=stylesheet href='https://css.test/ls2.css'>"
    "<link id=lsy rel=stylesheet crossorigin href='https://css.test/ls3.css'>"
    "<link id=lsm rel=stylesheet href='/sheet/lsmissing.css'>"
    "<link id=lsd rel=stylesheet disabled href='/sheet/ls4.css'>"
    "<link id=lse rel=stylesheet href='/sheet/ls5.css'>"
    "</head><body><script>"
    "function lss(e) { return e.sheet === null ? 'n' : 's'; }"
    "var lsq = [lss(document.createElement('link'))];"
    "addEventListener('load', function () {"
    "  var g = function (i) { return document.getElementById(i); }, a = g('lsa'), y = g('lsy'), n;"
    "  lsq.push(a.sheet && a.sheet === document.styleSheets[0] && a.sheet.ownerNode === a ? 'own' : 'bad');"
    "  lsq.push(g('lsx').sheet.href.slice(-7));"
    "  try { n = g('lsx').sheet.cssRules.length; } catch (e) { n = e.name; } lsq.push(n);"
    "  lsq.push(y.sheet.cssRules.length);"
    "  lsq.push(lss(g('lsm')) + g('lsm').sheet.cssRules.length);"
    "  lsq.push(lss(g('lsd'))); g('lse').disabled = true; lsq.push(lss(g('lse')));"
    "  fetch('/api/linksheet?seq=' + lsq.join('.'));"
    "  if (location.hash === '#drop') y.remove();"
    "  setTimeout(function () { fetch('/api/linksheetend?y=' + lss(y) +"
    "    (document.styleSheets.length - document.querySelectorAll('style').length)); }, 0);"
    "});</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
