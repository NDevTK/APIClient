/* THE FRAME-NAVIGATION DOCUMENT: an iframe inserted with no `src`, so its navigable holds this agent's initial
   about:blank, then given a cross-origin `src`. HTML §7.4.2.2 navigates the nested navigable to a response of
   another origin, so its Document is built in a peer instance: the provision record carries what the container
   holds (§7.3.1.3's parent, Permissions Policy §9.5's answer, §3.1.3's ancestor origins, §15.3.2's margins and
   §8.1.3.1's top-level creation URL), and on the zone's answer the iframe's content navigable is a remote one.
   The page reads that from the parent's side: no content document, and the content window's parent is its own.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FRAMENAV_H
#define ENGINE_HOST_FIXTURE_FRAMENAV_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FRAMENAV[] =
    "<!doctype html><html><body>"
    "<iframe id='fnF' marginheight='7' marginwidth='5'></iframe>"
    "<script>"
    "var fnF = document.getElementById('fnF'), fnTries = 0;"
    "function fnPoll() {"
    "  if (fnF.contentDocument === null) {"
    "    fetch('/api/fn-remote?par=' + (fnF.contentWindow.parent === window));"
    "  } else if (++fnTries < 40) {"
    "    setTimeout(fnPoll, 25);"
    "  }"
    "}"
    "fnF.src = 'https://other.test/framenav-child';"
    "setTimeout(fnPoll, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
