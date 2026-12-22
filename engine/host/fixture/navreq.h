/* What core/frame/navigation_request.h asks of a navigation when it begins, the values from Chrome 159.0.8154.112 on
   the same pages. `nrcsp`: a frame whose src `frame-src` refuses shows an opaque document, a refused form action
   leaves its target's document alone, and neither a srcdoc nor the allowed frame is reported. `nrport`: with no
   policy, a bad port gives the frame an opaque document, and an http frame on the https page keeps its about:blank
   and fires no `load`. `nrfork`: the policy one path's script adds refuses the frame that path inserts, and not the
   other path's. `nrhop`: each redirect's target is asked before it is requested, on another host without the policy's
   path, and form-action reports the address the form named; a redirect to a data: URL shows an opaque document, and
   one to a javascript: URL is dropped. */
#ifndef ENGINE_HOST_FIXTURE_NAVREQ_H
#define ENGINE_HOST_FIXTURE_NAVREQ_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_NRCSP[] =
    "<!doctype html><html><head>\n"
    "<meta http-equiv='Content-Security-Policy' content='frame-src https://x.test/nr-ok.html; form-action https://x.test/nr-form'>\n"
    "</head><body>\n"
    "<iframe id=ncA name=ncA src='/nr-ok.html'></iframe><iframe id=ncB src='/nr-no.html?q#f'></iframe><iframe id=ncC srcdoc='<p>c'></iframe>\n"
    "<form id=ncF action='/nr-ok.html' target=ncA><input name=q value=1></form>\n"
    "<form id=ncG action='/nr-self.html' method=post></form>\n"
    "<script>\n"
    "var ncV = [], ncLoad = 0;\n"
    "document.addEventListener('securitypolicyviolation', function (e) {\n"
    "  ncV.push(e.effectiveDirective + '|' + e.blockedURI + '|' + e.disposition + '|' + (e.target === document));\n"
    "});\n"
    "document.getElementById('ncA').addEventListener('load', function () {\n"
    "  ncLoad++;\n"
    "  if (ncLoad > 1) return;\n"
    "  document.getElementById('ncF').submit();\n"
    "  setTimeout(function () { document.getElementById('ncG').submit(); }, 0);\n"
    "  setTimeout(function () {\n"
    "    var a = document.getElementById('ncA'), b = document.getElementById('ncB'), c = document.getElementById('ncC');\n"
    "    fetch('/api/nc-done?a=' + a.contentWindow.location.pathname + '&b=' + (b.contentDocument === null)\n"
    "          + '&c=' + c.contentDocument.URL + '&load=' + ncLoad + '&v=' + ncV.sort().join(','));\n"
    "  }, 500);\n"
    "});\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_NRPORT[] =
    "<!doctype html><html><head></head><body>\n"
    "<iframe id=npA src='https://x.test:25/np-port.html'></iframe><iframe id=npB src='http://x.test/np-mixed.html'></iframe>\n"
    "<script>\n"
    "var npB = 0;\n"
    "document.getElementById('npB').onload = function () { npB++; };\n"
    "setTimeout(function () {\n"
    "  var a = document.getElementById('npA'), b = document.getElementById('npB');\n"
    "  fetch('/api/np-done?port=' + (a.contentDocument === null) + '&mixed=' + (b.contentDocument && b.contentDocument.URL)\n"
    "        + '&load=' + npB);\n"
    "}, 500);\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_NRFORK[] =
    "<!doctype html><html><head></head><body>\n"
    "<script>\n"
    "var nfN = 'open', nfV = [];\n"
    "document.addEventListener('securitypolicyviolation', function (e) { nfV.push(e.effectiveDirective + '|' + e.blockedURI); });\n"
    "if (location.hash === '#strict') {\n"
    "  var nfM = document.createElement('meta');\n"
    "  nfM.httpEquiv = 'Content-Security-Policy';\n"
    "  nfM.content = \"frame-src 'none'; form-action 'none'\";\n"
    "  document.head.appendChild(nfM);\n"
    "  nfN = 'strict';\n"
    "}\n"
    "var nfF = document.createElement('iframe');\n"
    "nfF.src = '/nf-child.html';\n"
    "document.body.appendChild(nfF);\n"
    "setTimeout(function () {\n"
    "  fetch('/api/nf-done-' + nfN + '?null=' + (nfF.contentDocument === null) + '&v=' + nfV.join(','));\n"
    "}, 500);\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_NRHOP[] =
    "<!doctype html><html><head>\n"
    "<meta http-equiv='Content-Security-Policy' content='frame-src https://x.test/nr-hop/ https://x.test/nr-ok; form-action https://x.test/nr-hop/'>\n"
    "</head><body>\n"
    "<iframe id=nhA src='/nr-hop/a?https://x.test/nr-other'></iframe><iframe id=nhB src='/nr-hop/b?https://other.test/nr-no?q'></iframe>\n"
    "<iframe id=nhC src='/nr-hop/c?data:text/html,x'></iframe><iframe id=nhD src='/nr-hop/d?javascript:1'></iframe>\n"
    "<form id=nhF action='/nr-hop/f?https://other.test/nr-x' method=post></form>\n"
    "<script>\n"
    "var nhV = [];\n"
    "document.addEventListener('securitypolicyviolation', function (e) { nhV.push(e.effectiveDirective + '|' + e.blockedURI); });\n"
    "function nhS(i) {\n"
    "  var f = document.getElementById(i), u;\n"
    "  try { u = f.contentWindow.location.pathname; } catch (e) { u = e.name; }\n"
    "  return u + (f.contentDocument === null ? '-null' : '');\n"
    "}\n"
    "setTimeout(function () { document.getElementById('nhF').submit(); }, 100);\n"
    "setTimeout(function () {\n"
    "  fetch('/api/nh-done?frames=' + ['nhA', 'nhB', 'nhC', 'nhD'].map(nhS).join(',') + '&v=' + nhV.sort().join(','));\n"
    "}, 600);\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
