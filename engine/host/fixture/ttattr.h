/* Trusted Types §3.9's compliant attribute value at the sinks that declare a trusted type beside a string: a script's `src`,
   an iframe's `srcdoc`, setAttribute and setAttributeNS. An instance of the sink's type passes where the policy requires
   it, one of another type counts as its string, and an attribute that is no sink takes any. The values are Chrome
   159.0.8154.112's on the same page. */
#ifndef ENGINE_HOST_FIXTURE_TTATTR_H
#define ENGINE_HOST_FIXTURE_TTATTR_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TTATTR[] =
    "<!doctype html><html><head></head><body>\n"
    "<script>\n"
    "var taL = [], taN = location.hash === '#enforce' ? 'enforce' : 'none', taM;\n"
    "if (taN === 'enforce') {\n"
    "  taM = document.createElement('meta'); taM.httpEquiv = 'Content-Security-Policy'; taM.content = \"require-trusted-types-for 'script'\";\n"
    "  document.head.appendChild(taM);\n"
    "}\n"
    "var taP = trustedTypes.createPolicy('ta', { createHTML: function (s) { return 'h' + s; }, createScript: function (s) { return 's' + s; }, createScriptURL: function (s) { return s; } });\n"
    "var taH = taP.createHTML('<b>'), taS = taP.createScript('=1'), taU = taP.createScriptURL('https://x.test/ta.js');\n"
    "function taE(n) { return document.createElement(n); }\n"
    "function taC(n, f) { var r; try { r = f(); } catch (e) { r = e.name; } taL.push(n + '_' + r); }\n"
    "taC('src', function () { var e = taE('script'); e.src = taU; return e.getAttribute('src').slice(-5) + e.src.slice(-5); });\n"
    "taC('srcstr', function () { var e = taE('script'); e.src = 'a'; return e.getAttribute('src'); });\n"
    "taC('srchtml', function () { var e = taE('script'); e.src = taH; return e.getAttribute('src').length; });\n"
    "taC('doc', function () { var e = taE('iframe'); e.srcdoc = taH; return e.srcdoc.length; });\n"
    "taC('docstr', function () { var e = taE('iframe'); e.srcdoc = 'a'; return e.srcdoc; });\n"
    "taC('docurl', function () { var e = taE('iframe'); e.srcdoc = taU; return e.srcdoc.length; });\n"
    "taC('img', function () { var e = taE('img'); e.src = taU; return e.getAttribute('src').slice(-5); });\n"
    "taC('attrsrc', function () { var e = taE('script'); e.setAttribute('SRC', taU); return e.src.slice(-5); });\n"
    "taC('attrdoc', function () { var e = taE('iframe'); e.setAttribute('srcdoc', taH); return e.srcdoc.length; });\n"
    "taC('attron', function () { var e = taE('div'); e.setAttribute('onclick', taS); return e.getAttribute('onclick') + typeof e.onclick; });\n"
    "taC('attronstr', function () { var e = taE('div'); e.setAttribute('onclick', 'a'); return e.getAttribute('onclick'); });\n"
    "taC('attronhtml', function () { var e = taE('div'); e.setAttribute('onclick', taH); return e.getAttribute('onclick').length; });\n"
    "taC('attrtitle', function () { var e = taE('div'); e.setAttribute('title', taH); return e.title.length; });\n"
    "taC('ns', function () { var e = taE('script'); e.setAttributeNS(null, 'src', taU); return e.src.slice(-5); });\n"
    "taC('svg', function () { var e = document.createElementNS('http://www.w3.org/2000/svg', 'script'); e.setAttributeNS('http://www.w3.org/1999/xlink', 'xlink:href', taU); return e.getAttributeNS('http://www.w3.org/1999/xlink', 'href').slice(-5); });\n"
    "taC('forged', function () { var e = taE('div'); taH.toString = function () { return 'x'; }; e.setAttribute('title', taH); return e.title.length; });\n"
    "taC('lone', function () { var e = taE('script'); e.src = taP.createScriptURL('\\ud800'); return e.getAttribute('src').charCodeAt(0); });\n"
    "fetch('/api/ta-done-' + taN + '?l=' + taL.join('.'));\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
