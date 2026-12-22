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
    "var xlN = 'plain', xlF = document.getElementById('xlF'), xlW = xlF.contentWindow, xlL, xlM = new WeakMap(), xlS = 0;\n"
    "if (location.hash === '#mark') xlN = 'mark';\n"
    "(function xlP() {\n"
    "  if (xlF.contentDocument !== null) { setTimeout(xlP, 50); return; }\n"
    "  if (xlS++ === 0) { xlL = xlW.location; xlM.set(xlL, xlN); setTimeout(xlP, 100); return; }\n"
    "  var e = '';\n"
    "  try { xlW.location.pathname; } catch (x) { e = x.name; }\n"
    "  fetch('/api/xl-done-' + xlN + '?same=' + (xlL === xlW.location) + '&kept=' + xlM.get(xlW.location) + '&read=' + e);\n"
    "})();\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
