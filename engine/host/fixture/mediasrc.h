/* THE MEDIA SOURCE DOCUMENT: a `<video>` whose `src` is the fragment. HTML §4.8.11.5 "Loading the media
   resource"'s attribute mode asks three things of that value — whether it is the empty string (step 1), whether
   urlRecord is failure (steps 2-5) and whether the fetched resource is usable — so the one write partitions
   into the empty string's `error`, the failed parse's `error`, and a URL's load with its own fetch outcome. Each
   listener's request is the page's own act on its arm.
   Chrome 153 (Playwright) fires `loadstart` then `error` (MediaError code 4) for `#` and for `#http://[`, and
   `loadstart` with currentSrc the absolute URL for `#m.mp4`, whose 404 then fires `error`.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_MEDIASRC_H
#define ENGINE_HOST_FIXTURE_MEDIASRC_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_MEDIASRC[] =
    "<!doctype html><html><body>"
    "<script>"
    "var msV = document.createElement('video');"
    "msV.addEventListener('loadstart', function () { fetch('/api/ms-loadstart'); });"
    "msV.addEventListener('error', function () { fetch('/api/ms-error?code=' + msV.error.code); });"
    "msV.addEventListener('loadedmetadata', function () { fetch('/api/ms-meta'); });"
    "msV.src = location.hash.slice(1);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
