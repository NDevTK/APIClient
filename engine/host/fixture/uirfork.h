/* `upgrade-insecure-requests`, the values from Chrome 159.0.8154.112 on the same page: on the path whose script adds the
   policy an http fetch, XMLHttpRequest, socket and frame of the https page go over TLS, and on the other path the first
   two are network errors, the socket's constructor throws and the frame keeps its about:blank. */
#ifndef ENGINE_HOST_FIXTURE_UIRFORK_H
#define ENGINE_HOST_FIXTURE_UIRFORK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_UIRFORK[] =
    "<!doctype html><html><head></head><body>\n"
    "<script>\n"
    "var ufN = 'plain', ufLeft = 2, ufM, ufF, ufX, ufL = {};\n"
    "function ufEnd() {\n"
    "  if (--ufLeft > 0) return;\n"
    "  ufL.frame = ufF.contentWindow.location.href;\n"
    "  fetch('/api/uf-done-' + ufN + '?fetch=' + ufL.fetch + '&xhr=' + ufL.xhr + '&ws=' + ufL.ws + '&frame=' + ufL.frame);\n"
    "}\n"
    "if (location.hash === '#up') {\n"
    "  ufN = 'up';\n"
    "  ufLeft = 3;\n"
    "  ufM = document.createElement('meta'); ufM.httpEquiv = 'Content-Security-Policy'; ufM.content = 'upgrade-insecure-requests';\n"
    "  document.head.appendChild(ufM);\n"
    "}\n"
    "fetch('http://other.test/uf-a').then(function () { ufL.fetch = 'ok'; ufEnd(); }, function (e) { ufL.fetch = e.name; ufEnd(); });\n"
    "ufX = new XMLHttpRequest();\n"
    "ufX.open('GET', 'http://other.test/uf-x');\n"
    "ufX.onloadend = function () { ufL.xhr = ufX.status + ufX.responseURL; ufEnd(); };\n"
    "ufX.send();\n"
    "try { ufL.ws = new WebSocket('ws://other.test/uf-s').url; } catch (e) { ufL.ws = e.name; }\n"
    "ufF = document.createElement('iframe'); ufF.src = 'http://x.test/uf-frame.html'; ufF.onload = ufEnd;\n"
    "document.body.appendChild(ufF);\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
