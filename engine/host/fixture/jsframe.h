/* An `<iframe>` whose markup `src` is a `javascript:` URL: HTML §4.8.5's post-connection steps create the child
   navigable holding its initial about:blank and process the iframe attributes with initialInsertion true, whose
   navigate takes §7.4.2.2's `javascript` scheme arm; the program's completion is not a String, so §7.4.2.3.2's
   null arm runs the iframe load event steps. Chrome for Testing 155.0.8059.84, headless, once the page's timer
   runs: the program ran once, the frame's `load` fired once, and the frame shows about:blank. (Chrome also has
   both before the next parser-inserted script runs, which the engine's queued evaluation does not; the row reads
   the state at the timer.) One of test_forced.c's exploring documents (its TF_DOCS table); it ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_JSFRAME_H
#define ENGINE_HOST_FIXTURE_JSFRAME_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_JSFRAME[] =
    "<!doctype html><html><body><script>var jsfLoads = 0;</script>"
    "<iframe id='jsf' src=\"javascript:void(parent.jsfRan=(parent.jsfRan||0)+1)\" onload='jsfLoads++'></iframe>"
    "<script>"
    "setTimeout(function () {"
    "  var f = document.getElementById('jsf');"
    "  fetch('/api/jsf-done?ran=' + (window.jsfRan || 0) + '&loads=' + jsfLoads + '&href=' +"
    "        f.contentWindow.location.href);"
    "}, 200);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
