/* The parsing-blocking script document. HTML §4.12.1.1 "Processing model" step 35 makes a parser-inserted classic
   `<script src>` with neither `async` nor `defer` its parser document's pending parsing-blocking script, and HTML
   §13.2.7 "The end"'s "execute the pending parsing-blocking scripts" runs it before the parser reads the next
   input character; HTML §14.2 "Parsing XML documents" states the same of the XML parser.
   `pbo` is the order: the first inline script (I1), a zero-delay timer it sets (T, which runs while the parse
   spins the event loop on the blocking script), a `defer` script fetched before the blocking one (D, run by
   §13.2.7's "execute the deferred scripts" after the parse), the network-answered blocking script (B), the inline
   script after it (I2), a `data:` script §4.3 Scheme fetch answers inside the agent (F), the inline script after
   that (I3), the `error` listener of a blocking script the network answers 404 (E, fired synchronously by
   §4.12.1.1's "execute the script element" step 4), the inline script after it (I4), and DOMContentLoaded (L).
   The timer records whether the blocking script has run and whether the markup after it has been parsed; the
   blocking script records `currentScript`, the readiness and the same markup. The iframe's document is served application/xhtml+xml at `/xmlparseblock`.
   Chrome 153.0.8010.12 (Playwright), with the blocking script answered 500 ms after the others, reports
   `I1.T.B.I2.F.I3.E.I4.D.L`, `g=undefined&after=absent`, `g=number&cs=/chunk/pbslow.js&rs=loading&after=absent`,
   `g=fast&cs=inline` and `g=number&after=absent`.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PARSEBLOCK_H
#define ENGINE_HOST_FIXTURE_PARSEBLOCK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PARSEBLOCK[] =
    "<!doctype html><html><body>"
    "<script>var pbo = ['I1'];"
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
