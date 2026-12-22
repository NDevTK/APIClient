/* `style` attributes under Content Security Policy, the values from Chrome 159.0.8154.112 on the same pages. `cspstyle`:
   `style-src 'none'` refuses what markup, innerHTML and setAttribute write, whose text still reads back; a CSSOM
   write is not asked. `cspstylefork`: on the path whose script adds a
   policy a refused write leaves the declarations as they were, and the other path's write stands. */
#ifndef ENGINE_HOST_FIXTURE_CSPSTYLE_H
#define ENGINE_HOST_FIXTURE_CSPSTYLE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CSPSTYLE[] =
    "<!doctype html><html><head><meta http-equiv='Content-Security-Policy' content=\"style-src 'none'\">\n"
    "</head><body><p id=ckA style='width:5px'>a</p>\n"
    "<script>\n"
    "var ckV = [], ckA = document.getElementById('ckA'), ckD = document.createElement('p'), ckL = [];\n"
    "document.addEventListener('securitypolicyviolation', function (e) {\n"
    "  if (e.effectiveDirective === 'style-src-attr') ckV.push(e.effectiveDirective + '.' + (e.target === ckD ? 'd' : e.target.nodeName));\n"
    "});\n"
    "ckL.push('a' + ckA.style.width + getComputedStyle(ckA).width.slice(0, 1).replace(/[1-46-9]/, 'x') + ckA.getAttribute('style'));\n"
    "ckD.setAttribute('style', 'width:3px');\n"
    "ckL.push('d' + ckD.style.width);\n"
    "ckD.style.height = '4px';\n"
    "ckL.push(ckD.getAttribute('style'));\n"
    "document.body.appendChild(ckD);\n"
    "ckL.push('h' + ckD.offsetHeight);\n"
    "document.body.insertAdjacentHTML('beforeend', '<b id=ckI style=width:6px>i</b>');\n"
    "ckL.push('i' + document.getElementById('ckI').style.width);\n"
    "setTimeout(function () { fetch('/api/ck-done?log=' + ckL.join(',') + '&n=' + ckV.length + '&d=' + (ckV.indexOf('style-src-attr.d') >= 0)); }, 60);\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_CSPSTYLEFORK[] =
    "<!doctype html><html><head></head><body><p id=cfA style='width:5px'>a</p>\n"
    "<script>\n"
    "var cfN = 'open', cfA = document.getElementById('cfA'), cfM;\n"
    "if (location.hash === '#strict') {\n"
    "  cfN = 'strict';\n"
    "  cfM = document.createElement('meta'); cfM.httpEquiv = 'Content-Security-Policy'; cfM.content = \"style-src 'none'\";\n"
    "  document.head.appendChild(cfM);\n"
    "}\n"
    "cfA.setAttribute('style', 'width:9px');\n"
    "fetch('/api/cf-done-' + cfN + '?w=' + cfA.style.width + '&c=' + getComputedStyle(cfA).width + '&a=' + cfA.getAttribute('style'));\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
