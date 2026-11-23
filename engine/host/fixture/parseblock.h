/* The parsing-blocking script document: HTML §4.12.1.1 "Processing model"'s pending parsing-blocking script,
   which HTML §13.2.7 "The end"'s "execute the pending parsing-blocking scripts" spins the event loop for
   and runs before the parser reads on (HTML §14.2 "Parsing XML documents" for the XML parser). `pbo` is the
   order: the first inline script (I1); its zero-delay timer (T), run during the spin; a `defer` script (D, after
   the parse); the network-answered blocking script (B); inline I2; a `data:` blocking script (F); inline I3; the
   `onerror` of a blocking script answered 404 (E, fired by "execute the script element" step 4); inline I4; and
   DOMContentLoaded (L). T and B record whether B has run and the markup after B is parsed; B also records
   `currentScript` and the readiness. I1 replaces the body's markup `onload` handler, which the load event then
   calls. The iframe's document is served application/xhtml+xml at `/xmlparseblock`.
   Chrome 153.0.8010.12 (Playwright), B answered 500 ms after the others: `I1.T.B.I2.F.I3.E.I4.D.L`,
   `g=undefined&after=absent`, `g=number&cs=/chunk/pbslow.js&rs=loading&after=absent`, `g=fast&cs=inline`, and
   `g=number&after=absent`, and `w=idl` for the load handler. One of test_forced.c's exploring documents (its TF_DOCS table); it ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PARSEBLOCK_H
#define ENGINE_HOST_FIXTURE_PARSEBLOCK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PARSEBLOCK[] =
    "<!doctype html><html><body onload=\"fetch('/api/pbhandler?w=markup')\">"
    "<script>var pbo = ['I1']; document.body.onload = function () { fetch('/api/pbhandler?w=idl'); };"
    "setTimeout(function () { pbo.push('T'); fetch('/api/pbspin?g=' + typeof pbSlow + '&after=' +"
    " (document.getElementById('pbafter') === null ? 'absent' : 'present')); }, 0);"
    "document.addEventListener('DOMContentLoaded', function () {"
    " pbo.push('L'); fetch('/api/pborder?seq=' + pbo.join('.')); });</script>"
    "<script defer src=\"/chunk/pbdefer.js\"></script>"
    "<script src=\"/chunk/pbslow.js\"></script>"
    "<script>pbo.push('I2');"
    "fetch('/api/pbglobal?g=' + typeof pbSlow + '&cs=' + pbCs + '&rs=' + pbRs + '&after=' + pbAfter);</script>"
    "<p id=pbafter></p>"
    "<script src=\"data:text/javascript,pbo.push('F');window.pbFast='fast';\"></script>"
    "<script>pbo.push('I3');"
    "fetch('/api/pbfast?g=' + window.pbFast + '&cs=' + (document.currentScript.src ? 'src' : 'inline'));</script>"
    "<script src=\"/chunk/pbmissing.js\" onerror=\"pbo.push('E')\"></script>"
    "<script>pbo.push('I4');</script>"
    "<iframe src=\"/xmlparseblock\"></iframe>"
    TF_CANVAS_INK
    "</body></html>";

/* The iframe's document, which the fixture's network serves at any address holding `/xmlparseblock`. */
static const char PARSEBLOCK_XML[] =
    "<?xml version=\"1.0\"?><html xmlns=\"http://www.w3.org/1999/xhtml\"><body>"
    "<script src=\"/chunk/pbxml.js\"></script>"
    "<script>fetch('/api/pbxml?g=' + typeof pbX + '&amp;after=' + pbXAfter);</script>"
    "<p id=\"pbxafter\"></p>"
    "</body></html>";

#endif
