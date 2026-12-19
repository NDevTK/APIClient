/* The nomodule document (`nomodule`): HTML §4.12.1.1 "Processing model"'s "If element has a nomodule content
 * attribute and its type is "classic", then return." A parser-inserted classic script with `src` and one inline,
 * both `nomodule`, run nothing and fetch nothing; a module script with `nomodule` runs, and so does a plain classic
 * script beside them. A script appended by the page with `noModule` set is the same element, prepared through the
 * post-connection steps. One of test_forced.c's exploring documents (its TF_DOCS table); it ends with
 * TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_NOMODULE_H
#define ENGINE_HOST_FIXTURE_NOMODULE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_NOMODULE[] =
    "<!doctype html><html><body>"
    "<script nomodule src=\"/js/nm-classic.js\"></script>"
    "<script nomodule>fetch('/api/nm-inline');</script>"
    "<script type=\"module\" nomodule>fetch('/api/nm-module');</script>"
    "<script>"
    "var nmEl = document.createElement('script'); nmEl.noModule = true; nmEl.src = '/js/nm-appended.js';"
    "document.body.appendChild(nmEl);"
    "fetch('/api/nm-plain');"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
