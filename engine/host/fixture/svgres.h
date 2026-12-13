/* The SVG resource documents (`svgres`): SVG 2 §16.1.7.2 "Fetching the document" and §16.1.7.3 "Processing the
   subresource document" for references into other documents. A use in a `display: none` svg is processed when
   it is connected and never by rendering. Five 20 by 20 cells at y 40 reference test_forced.c's SVGRES_SPRITE: a
   use of its #0000ff rect, the same file served text/plain, an empty reply, an ID it lacks, and a rect filled
   with its #ff00ff gradient. A gradient's `href` template into another document is requested by nothing. At
   `load` the page reads `s`, the sprite's state in the document's record, which is `loaded` because the use
   element's fetch delays the load event. The gradient's document is requested at the first paint, which may
   follow `load`, so the page waits for its record to say `loaded`; once a frame has painted after that it
   fetches /api/svgres with `s` and each cell's pixel. Chrome for Testing 155.0.8059.84 (paint6 font profile) requests the sprite with Sec-Fetch-Dest
   image and Sec-Fetch-Mode same-origin, fires `load` after it answered, requests no template, and paints the
   cells 0000ff, 00ff00, 00ff00, 00ff00 and ff00ff over the 00ff00 ink (paint13-hdrsrv and paint14-srv in the lane
   scratchpad). One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SVGRES_H
#define ENGINE_HOST_FIXTURE_SVGRES_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SVGRES[] =
    "<!doctype html><html><head><style>body { margin: 0 } svg.c { position: absolute; top: 40px }</style></head>"
    "<body>"
    "<svg style=\"display: none\"><use href=\"/svgres/sprite.svg?v=1#hand\"/></svg>"
    "<svg width=\"10\" height=\"10\"><linearGradient id=\"t\" href=\"/svgres/template.svg#g\"/>"
    "<rect width=\"10\" height=\"10\" fill=\"url(#t)\"/></svg>"
    "<svg class=\"c\" style=\"left: 0\" width=\"20\" height=\"20\"><use href=\"/svgres/sprite.svg?v=1#hand\"/></svg>"
    "<svg class=\"c\" style=\"left: 30px\" width=\"20\" height=\"20\"><use href=\"/svgres/plain.svg#hand\"/></svg>"
    "<svg class=\"c\" style=\"left: 60px\" width=\"20\" height=\"20\"><use href=\"/svgres/empty.svg#hand\"/></svg>"
    "<svg class=\"c\" style=\"left: 90px\" width=\"20\" height=\"20\"><use href=\"/svgres/sprite.svg?v=1#nope\"/>"
    "</svg>"
    "<svg class=\"c\" style=\"left: 120px\" width=\"20\" height=\"20\">"
    "<rect width=\"20\" height=\"20\" fill=\"url(/svgres/sprite.svg?v=1#g) #ffff00\"/></svg>"
    "<script>"
    "var svgS;"
    "function svgSample() {"
    "  if (svgResourceState('https://x.test/svgres/sprite.svg?v=1', 'property') !== 'loaded') {"
    "    requestAnimationFrame(svgSample);"
    "    return;"
    "  }"
    "  requestAnimationFrame(function () { setTimeout(function () {"
    "    fetch('/api/svgres?s=' + svgS + '&a=' + paintedFramePixel(10, 50) + '&b=' + paintedFramePixel(40, 50) +"
    "          '&c=' + paintedFramePixel(70, 50) + '&d=' + paintedFramePixel(100, 50) +"
    "          '&e=' + paintedFramePixel(130, 50));"
    "  }, 0); });"
    "}"
    "addEventListener('load', function () {"
    "  svgS = svgResourceState('https://x.test/svgres/sprite.svg?v=1');"
    "  requestAnimationFrame(svgSample);"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
