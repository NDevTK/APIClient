/* The script element `load` document: HTML §4.12.1.1 "execute the script element" step 8, "If el's from an
   external file is true, then fire an event named load at el". `slo` is the parse's order: a parsing-blocking
   script answered by the network (B, its microtask Bm, its `onload` Bl), a `data:` one (F, Fl), an inline one
   whose `onload` must not run (I), and a deferred one (P, Pm, Pl). `sld` is a script a script inserted: an
   external one (D, Dm, Dl) and an inline one (DI) whose `onload` must not run. The microtask runs before
   `load`, because the program's clean up after running script performs a checkpoint first. Chrome
   153.0.8010.12 (Playwright): `seq=B.Bm.Bl.F.Fl.I.P.Pm.Pl&dyn=DI.D.Dm.Dl`. One of test_forced.c's exploring
   documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SCRIPTLOAD_H
#define ENGINE_HOST_FIXTURE_SCRIPTLOAD_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SCRIPTLOAD[] =
    "<!doctype html><html><body>"
    "<script>var slo = [], sld = [];"
    "window.addEventListener('load', function () {"
    " fetch('/api/slorder?seq=' + slo.join('.') + '&dyn=' + sld.join('.')); });</script>"
    "<script src=\"/chunk/slblock.js\" onload=\"slo.push('Bl')\"></script>"
    "<script src=\"data:text/javascript,slo.push('F')\" onload=\"slo.push('Fl')\"></script>"
    "<script onload=\"slo.push('XI')\">slo.push('I');"
    "var sd = document.createElement('script'); sd.src = '/chunk/sldyn.js';"
    "sd.onload = function () { sld.push('Dl'); }; document.body.appendChild(sd);"
    "var si = document.createElement('script'); si.onload = function () { sld.push('XD'); };"
    "si.textContent = \"sld.push('DI')\"; document.body.appendChild(si);</script>"
    "<script defer src=\"/chunk/sldefer.js\" onload=\"slo.push('Pl')\"></script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
