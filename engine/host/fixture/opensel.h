/* THE OPEN-SELECTION DOCUMENT: an `<iframe>`'s about:blank document, whose selection the page keeps, then a fork
   on `location.hash`. The example's arm runs HTML §8.4.1's document open steps on the frame document from a task
   and closes it, so Selection API §2 replaces its selection: it reads a new, empty one. The other arm never opens
   the document and reads the selection it kept, in the boot script and again from a later task, by which time the
   scheduler may have run the opening arm's open. Each arm reports what it read.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_OPENSEL_H
#define ENGINE_HOST_FIXTURE_OPENSEL_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_OPENSEL[] =
    "<!doctype html><html><body>"
    "<script>"
    "var osF = document.createElement('iframe'); document.body.appendChild(osF);"
    "var osD = osF.contentDocument, osSaved = osD.getSelection();"
    "if (location.hash === '#keep') {"
    "  var osNow = osD.getSelection() === osSaved ? 1 : 0;"
    "  setTimeout(function () { setTimeout(function () {"
    "    fetch('/api/os-kept?s=' + osNow + '&t=' + (osD.getSelection() === osSaved ? 1 : 0));"
    "  }, 0); }, 0);"
    "} else {"
    "  setTimeout(function () {"
    "    osD.open(); osD.close();"
    "    var osNew = osD.getSelection();"
    "    setTimeout(function () {"
    "      fetch('/api/os-open?s=' + (osNew === osSaved ? 1 : 0) + '&n=' + (osNew !== null ? 1 : 0) +"
    "            '&k=' + (osD.getSelection() === osNew ? 1 : 0) + '&r=' + (osNew ? osNew.rangeCount : -1));"
    "    }, 0);"
    "  }, 0);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
