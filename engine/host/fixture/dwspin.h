/* The written parsing-blocking script's spin document: HTML §13.2.6.4.8 'The "text" insertion mode' for a script
   end tag a document.write at a nonzero script nesting level tokenized ("set the parser pause flag to true, and
   abort the processing of any nested invocations of the tokenizer, yielding control back to the caller"): the
   writing program runs on (w), and once it returns the outer parser spins the event loop until the script is
   ready (HTML §13.2.7's execute the pending parsing-blocking scripts), so the message task the program queued after
   the write runs (M) before the written script (W) and the next one (n). The loop after the write is long enough
   that the program rests in the scheduler before it returns. Chrome 153.0.8010.12 (Playwright):
   `seq=w.M.W.n`. One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK,
   which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_DWSPIN_H
#define ENGINE_HOST_FIXTURE_DWSPIN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_DWSPIN[] =
    "<!doctype html><html><body>"
    "<script>var dso = []; window.addEventListener('message', function () { dso.push('M'); });"
    "document.write('<script src=\"/chunk/dwspin.js\"><\\/script>'); window.postMessage('m', '*');"
    " for (var dsi = 0; dsi < 200000; dsi++) {} dso.push('w');</script>"
    "<script>dso.push('n'); fetch('/api/dwspin?seq=' + dso.join('.'));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
