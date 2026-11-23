/* The load parser's document.write document: HTML §8.4.3 "document.write()" from a script the document's own
   parser is executing, where §13.2.3.5's insertion point is defined. The first script writes markup that the
   write itself parses (`i`); the second writes a parsing-blocking script and a paragraph, and per §13.2.6.4.8
   'The "text" insertion mode' (a script end tag, "If the script nesting level is not zero: Set the parser
   pause flag to true, and abort the processing of any nested invocations of the tokenizer, yielding control
   back to the caller") the write returns before that script runs or the paragraph is parsed (w), the outer
   parser runs it (W), and the next script sees both (n). Chrome 153.0.8010.12 (Playwright):
   `i=i&seq=w:undefined:nop.W.n:number:p`. One of test_forced.c's exploring documents (its TF_DOCS table); it
   ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_DWLOAD_H
#define ENGINE_HOST_FIXTURE_DWLOAD_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_DWLOAD[] =
    "<!doctype html><html><body>"
    "<script>var dwo = []; document.write('<i id=dwi></i>');"
    "var dwi = document.getElementById('dwi') ? 'i' : 'noi';</script>"
    "<script>document.write('<script src=\"/chunk/dwload.js\"><\\/script><p id=dwp></p>');"
    "dwo.push('w:' + typeof dwG + ':' + (document.getElementById('dwp') ? 'p' : 'nop'));</script>"
    "<script>dwo.push('n:' + typeof dwG + ':' + (document.getElementById('dwp') ? 'p' : 'nop'));"
    "fetch('/api/dwload?i=' + dwi + '&seq=' + dwo.join('.'));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
