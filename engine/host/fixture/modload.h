/* The module script `load` document: HTML §4.12.1.1 "execute the script element" step 8 after the module arm's
   run a module script (§8.1.4.4), whose clean up after running script performs a microtask checkpoint first.
   `mo` is the order: a module whose microtask queues another (A, Am, Amm, then its `onload` Al and the microtask
   that queues, Alm), a top-level await module whose continuation after `await 0` runs in that checkpoint (B, B0,
   Bl) and whose continuation after a timer does not hold `load` (`tla` reads `after`), an inline module whose
   `onload` must not run (I), a module with a dependency (D, C, Cl) and one whose body throws, which still gets
   `load` (E, El); the classic script after them runs first (S), since a module script is deferred. Chrome
   153.0.8010.12 (Playwright): `seq=S.A.Am.Amm.Al.Alm.B.B0.Bl.I.D.C.Cl.E.El&tla=after`. One of test_forced.c's
   exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c defines before
   including it. */
#ifndef ENGINE_HOST_FIXTURE_MODLOAD_H
#define ENGINE_HOST_FIXTURE_MODLOAD_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_MODLOAD[] =
    "<!doctype html><html><body>"
    "<script>var mo = [], mt = [];"
    "window.addEventListener('load', function () { setTimeout(function () {"
    " fetch('/api/modload?seq=' + mo.join('.') + '&tla=' + mt.join('.')); }, 0); });</script>"
    "<script type=\"module\" src=\"/chunk/mla.js\""
    " onload=\"mo.push('Al'); Promise.resolve().then(function () { mo.push('Alm'); })\"></script>"
    "<script type=\"module\" src=\"/chunk/mlb.js\" onload=\"mo.push('Bl')\"></script>"
    "<script type=\"module\" onload=\"mo.push('XI')\">mo.push('I');</script>"
    "<script type=\"module\" src=\"/chunk/mlc.js\" onload=\"mo.push('Cl')\"></script>"
    "<script type=\"module\" src=\"/chunk/mle.js\" onload=\"mo.push('El')\"></script>"
    "<script>mo.push('S');</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
