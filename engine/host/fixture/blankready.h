/* The initial about:blank of a frame is complete when script first sees it and no event of a load is fired in it
   (HTML §7.3.2.1), and document.open() makes it load once, with every event of a load. A frame whose page is being
   fetched shows its initial about:blank until then. Every value is Chrome 159.0.8154.112's.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c
   defines before including it, and the fetched frame loads IFRUNK_CHILD (fixture/ifrunk.h). */
#ifndef ENGINE_HOST_FIXTURE_BLANKREADY_H
#define ENGINE_HOST_FIXTURE_BLANKREADY_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_BLANKREADY[] =
    "<!doctype html><html><body><iframe id=brM></iframe><script>"
    "var brL = { m: [], e: [], w: [] };"
    "function brWatch(k, w) { brL[k].push(w.document.readyState);"
    "  ['DOMContentLoaded', 'load'].forEach(function (t) { w.addEventListener(t, function () { brL[k].push(t); }); }); }"
    "function brFrame(src) { var f = document.createElement('iframe'); if (src) f.src = src;"
    "  document.body.appendChild(f); return f.contentWindow; }"
    "brWatch('m', brM.contentWindow); brWatch('e', brFrame());"
    "var brW = brFrame(), brD = brW.document; brL.w.push(brD.readyState); brD.open(); brWatch('w', brW);"
    "brD.write('<p>x'); brD.close();"
    "fetch('/api/br-src?r=' + brFrame('/ifrunk/r.html?r').document.readyState);"
    "addEventListener('load', function () { setTimeout(function () {"
    "  fetch('/api/br-end?m=' + brL.m.join('.') + '&e=' + brL.e.join('.') + '&w=' + brL.w.join('.') +"
    "        '.' + brD.readyState); }, 50); });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
