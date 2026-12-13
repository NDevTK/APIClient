/* The SVG resource document (`svgres`): SVG 2 §16.1.7.2 "Fetching the document" for a `use` element's `href` into
   another document. The use is in a `display: none` svg, so its reference is processed when it is connected and
   never by rendering, and the reply is never parsed (core/svg/svg_resource_document.h's residual). A gradient's
   `href` template into another document is rendered through a rect's fill and is requested by nothing. At `load`
   the page fetches /api/svgres with `s`, the sprite's state in the document's record, which is `loaded` because
   the use element's fetch delays the load event. Chrome for Testing 155.0.8059.84 requests the sprite with
   Sec-Fetch-Dest image and Sec-Fetch-Mode same-origin, fires `load` after it answered, and requests no template
   (paint13-hdrsrv in the lane scratchpad). One of test_forced.c's exploring documents (its TF_DOCS table). It
   ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SVGRES_H
#define ENGINE_HOST_FIXTURE_SVGRES_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SVGRES[] =
    "<!doctype html><html><body>"
    "<svg style=\"display: none\"><use href=\"/svgres/sprite.svg?v=1#hand\"/></svg>"
    "<svg width=\"10\" height=\"10\"><linearGradient id=\"t\" href=\"/svgres/template.svg#g\"/>"
    "<rect width=\"10\" height=\"10\" fill=\"url(#t)\"/></svg>"
    "<script>"
    "addEventListener('load', function () {"
    "  fetch('/api/svgres?s=' + svgResourceState('https://x.test/svgres/sprite.svg?v=1'));"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
