/* The sandboxed fragment navigation document: HTML §7.4.2.2 navigate asks step 6 (§7.4.2.4 allowed by sandboxing
   to navigate) before step 15 routes a fragment destination to §7.4.2.3.3, so a frame under the sandboxed
   top-level navigation flags that sets `top.location.hash` is refused as a cross-document `top.location.href` is.
   A frame with allow-scripts allow-same-origin sets it; the parent reports what the frame read.
   test_forced.c's probes_sbxhash holds Chrome 155.0.8059.84's answer.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SBXHASH_H
#define ENGINE_HOST_FIXTURE_SBXHASH_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SBXHASH[] =
    "<!doctype html><html><body><script>var R = {};"
    "function done() { fetch('/api/sbxhash?hash=' + R.hash + '&top=' + (location.hash || 'none')); }</script>"
    "<iframe sandbox='allow-scripts allow-same-origin' srcdoc=\"<script>"
    "try { top.location.hash = 'h'; parent.R.hash = 'set'; } catch (e) { parent.R.hash = e.name; }"
    " parent.done();</script>\"></iframe>"
    TF_CANVAS_INK
    "</body></html>";

#endif
