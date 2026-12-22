/* A frame navigated to a `data:` URL (Fetch §4.3): its Document is another agent's, made from the type and the body the
   URL holds, which the provision record states, and no request is made for it. The page's own navigation to one is
   refused, and it runs on at its address (Chrome 159.0.8154.112).
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_DATAFRAME_H
#define ENGINE_HOST_FIXTURE_DATAFRAME_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_DATAFRAME[] =
    "<!doctype html><html><body><iframe id='dfF'></iframe><script>"
    "var dfTries = 0; dfF.src = 'data:text/html,<p>hi'; location.href = 'data:text/html,top';"
    "function dfPoll() {"
    "  if (dfF.contentDocument === null) fetch('/api/df-remote?at=' + location.protocol);"
    "  else if (++dfTries < 40) setTimeout(dfPoll, 25);"
    "}"
    "setTimeout(dfPoll, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
