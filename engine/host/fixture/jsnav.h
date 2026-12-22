/* HTML §7.4.2.3.2's `javascript:` navigations under Content Security Policy and Trusted Types, each page's values
   read in Chrome 159.0.8154.112.
   `jsnavtt`: `require-trusted-types-for 'script'` alone refuses a link's program and a frame's, whose `load` still
   fires, and the fragment that reaches location.href is a sink no `javascript:` payload fires at.
   `jsnavttpol`: the default policy is given each program, whose percent-decoding is Latin-1 where it is no UTF-8;
   its microtask runs before the program, null and an unparseable URL are violations, a throw is silent, and what it
   returns runs without being decoded again.
   `jsnavcsp`: `script-src` with a hash of the whole decoded URL admits that link and refuses another link, a form's
   action and a frame's `src`, whose `load` does not fire.
   `jsnavfork`: the path forks before the click, one arm adding a policy by script, which must not bind the other.
   Four of test_forced.c's exploring documents (its TF_DOCS table), each ending with TF_CANVAS_INK, which
   test_forced.c defines before including this file. */
#ifndef ENGINE_HOST_FIXTURE_JSNAV_H
#define ENGINE_HOST_FIXTURE_JSNAV_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_JSNAVTT[] =
    "<!doctype html><html><head>\n"
    "<meta http-equiv='Content-Security-Policy' content=\"require-trusted-types-for 'script'\">\n"
    "</head><body><a id=jtA href=\"javascript:window.jtLink=1\">a</a>\n"
    "<script>\n"
    "var jtV = [], jtLoad = 0, jtLink = 0, jtFrame = 0;\n"
    "document.addEventListener('securitypolicyviolation', function (e) {\n"
    "  jtV.push(e.violatedDirective + '/' + e.blockedURI + '/' + e.sample + '/' + e.disposition);\n"
    "});\n"
    "document.getElementById('jtA').click();\n"
    "var jtF = document.createElement('iframe');\n"
    "jtF.onload = function () { jtLoad++; };\n"
    "jtF.src = 'javascript:parent.jtFrame=1';\n"
    "document.body.appendChild(jtF);\n"
    "setTimeout(function () {\n"
    "  fetch('/api/jt-done?link=' + jtLink + '&frame=' + jtFrame + '&load=' + jtLoad\n"
    "        + '&n=' + jtV.length + '&v=' + jtV[0]);\n"
    "}, 50);\n"
    "if (location.hash.length > 1) location.href = location.hash.slice(1);\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_JSNAVTTPOL[] =
    "<!doctype html><html><head>\n"
    "<meta http-equiv='Content-Security-Policy' content=\"require-trusted-types-for 'script'\">\n"
    "</head><body>\n"
    "<script>\n"
    "var jpLog = [], jpV = 0, jpErr = 0;\n"
    "window.addEventListener('error', function () { jpErr++; });\n"
    "document.addEventListener('securitypolicyviolation', function () { jpV++; });\n"
    "trustedTypes.createPolicy('default', { createScript: function (s, t, k) {\n"
    "  var c = s.slice(0, 2);\n"
    "  if (c === 'A;') {\n"
    "    jpLog.push('cb:' + t + ':' + k);\n"
    "    Promise.resolve().then(function () { jpLog.push('micro'); });\n"
    "    return s;\n"
    "  }\n"
    "  if (c === 'N;') return null;\n"
    "  if (c === 'T;') throw new Error('jp');\n"
    "  if (c === 'B;') return '//[';\n"
    "  if (c === 'E;') return \"jpLog.push('E%41')\";\n"
    "  if (c === 'F;') { jpLog.push('in' + s.charCodeAt(2) + '.' + s.charCodeAt(3)); return ''; }\n"
    "  return 'jpLog.push(\"other\")';\n"
    "} });\n"
    "var A = 0, N = 0, T = 0, B = 0, E = 0, F = 0;\n"
    "var jpUrls = [\"A;jpLog.push('ran')\", \"N;jpLog.push('bad')\", \"T;jpLog.push('bad')\", \"B;jpLog.push('bad')\",\n"
    "              \"E;\", \"F;%FF%41\"];\n"
    "function jpNext(i) {\n"
    "  if (i === jpUrls.length) {\n"
    "    fetch('/api/jp-done?log=' + jpLog.join(',') + '&v=' + jpV + '&err=' + jpErr);\n"
    "    return;\n"
    "  }\n"
    "  location.href = 'javascript:' + jpUrls[i];\n"
    "  setTimeout(jpNext, 20, i + 1);\n"
    "}\n"
    "jpNext(0);\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_JSNAVCSP[] =
    "<!doctype html><html><head>\n"
    "<meta http-equiv='Content-Security-Policy' content=\"script-src 'nonce-ok' 'unsafe-hashes' 'sha256-KHmoUOSREpdIYFIhcNLojXKLIvGOZNRuEyDYL7QmZNs='\">\n"
    "</head><body>\n"
    "<a id=jcH href=\"javascript:void(window.jcA='%41')\">a</a><a id=jcR href=\"javascript:window.jcB=1\">b</a>\n"
    "<form id=jcFm action=\"javascript:window.jcC=1\"></form>\n"
    "<script nonce=ok>\n"
    "var jcV = [], jcLoad = 0, jcA = 0, jcB = 0, jcC = 0, jcD = 0;\n"
    "document.addEventListener('securitypolicyviolation', function (e) {\n"
    "  jcV.push(e.violatedDirective + '/' + e.blockedURI + '/' + (e.target === document ? 'doc' : e.target.nodeName));\n"
    "});\n"
    "document.getElementById('jcH').click();\n"
    "document.getElementById('jcR').click();\n"
    "document.getElementById('jcFm').submit();\n"
    "var jcF = document.createElement('iframe');\n"
    "jcF.onload = function () { jcLoad++; };\n"
    "jcF.src = 'javascript:parent.jcD=1';\n"
    "document.body.appendChild(jcF);\n"
    "setTimeout(function () {\n"
    "  fetch('/api/jc-done?hash=' + jcA + '&link=' + jcB + '&form=' + jcC\n"
    "        + '&frame=' + jcD + '&load=' + jcLoad + '&n=' + jcV.length\n"
    "        + '&v=' + jcV.sort().join(','));\n"
    "}, 50);\n"
    "if (location.hash.length > 1) location.href = location.hash.slice(1);\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_JSNAVFORK[] =
    "<!doctype html><html><body><a id=jfA href=\"javascript:void(window.jfRan=1)\">a</a>\n"
    "<script>\n"
    "var jfArm = 'open', jfRan = 0;\n"
    "if (localStorage.getItem('jfStrict')) {\n"
    "  jfArm = 'strict';\n"
    "  var jfM = document.createElement('meta');\n"
    "  jfM.httpEquiv = 'Content-Security-Policy';\n"
    "  jfM.content = \"require-trusted-types-for 'script'\";\n"
    "  document.head.appendChild(jfM);\n"
    "}\n"
    "document.getElementById('jfA').click();\n"
    "setTimeout(function () { fetch('/api/jf-done-' + jfArm + '?ran=' + jfRan); }, 20);\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
