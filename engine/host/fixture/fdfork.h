/* THE FORMDATA-FORK DOCUMENT: the entry list of XHR §4 "Interface FormData" written across a fork. The page builds a
   FormData holding `k=base`, then forks on `location.hash`. The example's arm runs `append('x', '1')` and
   `set('k', 'arm')` from a task, so its list is « (k, arm), (x, 1) ». The other arm never writes the FormData and
   reads it, in the boot script and from a later task, by which time the scheduler may have run the writing arm's
   task: its list is still « (k, base) ». Each arm reports what it read.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FDFORK_H
#define ENGINE_HOST_FIXTURE_FDFORK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FDFORK[] =
    "<!doctype html><html><body>"
    "<script>"
    "var fdS = new FormData(); fdS.append('k', 'base');"
    "function fdRead() {"
    "  return fdS.getAll('k').length + '-' + fdS.get('k') + '-' + (fdS.has('x') ? 1 : 0);"
    "}"
    "if (location.hash === '#keep') {"
    "  var fdNow = fdRead();"
    "  setTimeout(function () { setTimeout(function () {"
    "    fetch('/api/fd-kept?s=' + fdNow + '&t=' + fdRead());"
    "  }, 0); }, 0);"
    "} else {"
    "  setTimeout(function () {"
    "    fdS.append('x', '1'); fdS.set('k', 'arm');"
    "    setTimeout(function () { fetch('/api/fd-arm?t=' + fdRead()); }, 0);"
    "  }, 0);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
