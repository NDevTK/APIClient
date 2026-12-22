/* A subresource whose reply came over a redirect, the values from Chrome 159.0.8154.112 for the same requests: a
   fetch, an XMLHttpRequest and a script that the policy admits fail where the redirect leads to a host it refuses,
   each reported at the address the page named; a script with the policy's nonce loads from there, but not from an
   http address. `originalPolicy` is the text the page wrote. */
#ifndef ENGINE_HOST_FIXTURE_CSPHOP_H
#define ENGINE_HOST_FIXTURE_CSPHOP_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CSPHOP[] =
    "<!doctype html><html><head>\n"
    "<meta http-equiv='Content-Security-Policy' content=\"connect-src  'self';;  script-src 'self' 'unsafe-inline'; script-src-elem 'self' 'nonce-ok'\">\n"
    "</head><body>\n"
    "<script nonce=ok>\n"
    "var chV = [], chP = '', chL = {}, chLeft = 5, chX, chI;\n"
    "document.addEventListener('securitypolicyviolation', function (e) {\n"
    "  if (e.effectiveDirective === 'connect-src') chP = e.originalPolicy;\n"
    "  chV.push(e.effectiveDirective + '|' + e.blockedURI);\n"
    "});\n"
    "function chEnd(k, v) {\n"
    "  chL[k] = v;\n"
    "  if (--chLeft === 0) setTimeout(function () {\n"
    "    fetch('/api/ch-done?fetch=' + chL.f + '&xhr=' + chL.x + '&a=' + chL.a + '&b=' + chL.b + '&m=' + chL.m\n"
    "          + '&v=' + chV.sort().join(',') + '&p=' + chP);\n"
    "  }, 50);\n"
    "}\n"
    "function chS(k, nonce) {\n"
    "  var s = document.createElement('script');\n"
    "  s.onload = function () { chEnd(k, 'load'); };\n"
    "  s.onerror = function () { chEnd(k, 'error'); };\n"
    "  if (nonce) s.nonce = nonce;\n"
    "  s.src = '/rr/' + k + '.js';\n"
    "  document.body.appendChild(s);\n"
    "}\n"
    "fetch('/rr/f').then(function () { chEnd('f', 'ok'); }, function (e) { chEnd('f', e.name); });\n"
    "chX = new XMLHttpRequest();\n"
    "chX.open('GET', '/rr/x');\n"
    "chX.onloadend = function () { chEnd('x', chX.status); };\n"
    "chX.send();\n"
    "chS('a');\n"
    "chS('b', 'ok');\n"
    "chS('m', 'ok');\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
