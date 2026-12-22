/* HTML §7.2.4's Location of a document another agent holds, read by two paths. Each path's reads answer one object,
   which refuses `pathname`, as Chrome 159.0.8154.112's do. */
#ifndef ENGINE_HOST_FIXTURE_XLOCFORK_H
#define ENGINE_HOST_FIXTURE_XLOCFORK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_XLOCFORK[] =
    "<!doctype html><html><head></head><body>\n"
    "<iframe id=xlF src=\"data:text/html,x\"></iframe>\n"
    "<script>\n"
    "var xlN = 'plain', xlW = document.getElementById('xlF').contentWindow, xlL, xlM = new WeakMap();\n"
    "if (location.hash === '#mark') xlN = 'mark';\n"
    "setTimeout(function () { xlL = xlW.location; xlM.set(xlL, xlN); }, 300);\n"
    "setTimeout(function () {\n"
    "  var e = '';\n"
    "  try { xlW.location.pathname; } catch (x) { e = x.name; }\n"
    "  fetch('/api/xl-done-' + xlN + '?same=' + (xlL === xlW.location) + '&kept=' + xlM.get(xlW.location) + '&read=' + e);\n"
    "}, 500);\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
