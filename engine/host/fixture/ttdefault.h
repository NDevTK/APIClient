/* Trusted Types §3.7's default policy at every sink that takes a string: its callback is the page's code, run in the
   middle of the member, and the sink goes on with the string it answers, or throws for null. Two paths run it, each
   with its own answer. The values are Chrome 159.0.8154.112's on the same page. */
#ifndef ENGINE_HOST_FIXTURE_TTDEFAULT_H
#define ENGINE_HOST_FIXTURE_TTDEFAULT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TTDEFAULT[] =
    "<!doctype html><html><head>\n"
    "<meta http-equiv=\"Content-Security-Policy\" content=\"require-trusted-types-for 'script'\">\n"
    "</head><body><div id=tdA></div><div id=tdB></div><div id=tdC><i>c</i></div><iframe id=tdF></iframe>\n"
    "<script>\n"
    "var tdL = [], tdN = location.hash === '#two' ? 'two' : 'one', tdR = {};\n"
    "trustedTypes.createPolicy('default', {\n"
    "  createHTML: function (s, t, k) { tdL.push(k); return s.indexOf('drop') < 0 ? s.replace('RAW', tdN) : null; },\n"
    "  createScript: function (s, t, k) { tdL.push(k); return s.replace('RAW', tdN); },\n"
    "  createScriptURL: function (s, t, k) { tdL.push(k); return s.replace('RAW', tdN); }\n"
    "});\n"
    "function tdT(n, f) { try { tdR[n] = String(f()); } catch (e) { tdR[n] = e.name; } }\n"
    "var tdE = document.getElementById.bind(document);\n"
    "tdT('inner', function () { tdE('tdA').innerHTML = '<b>RAW</b>'; return tdE('tdA').textContent; });\n"
    "tdT('drop', function () { tdE('tdA').innerHTML = 'drop'; return 'set'; });\n"
    "tdT('outer', function () { tdE('tdB').outerHTML = '<u id=tdU>RAW</u>'; return tdE('tdU').textContent; });\n"
    "tdT('adj', function () { tdE('tdA').insertAdjacentHTML('beforeend', '<s>RAW</s>'); return tdE('tdA').textContent; });\n"
    "tdT('unsafe', function () { tdE('tdC').setHTMLUnsafe('RAW'); return tdE('tdC').textContent; });\n"
    "tdT('frag', function () { return document.createRange().createContextualFragment('RAW').textContent; });\n"
    "tdT('parse', function () { return new DOMParser().parseFromString('<p>RAW', 'text/html').body.textContent; });\n"
    "tdT('attr', function () { tdE('tdA').setAttribute('onclick', 'RAW'); return tdE('tdA').getAttribute('onclick'); });\n"
    "tdT('attrns', function () { tdE('tdA').setAttributeNS(null, 'onfocus', 'RAW'); return tdE('tdA').getAttribute('onfocus'); });\n"
    "tdT('node', function () { var a = document.createAttribute('onblur'); a.value = 'RAW'; tdE('tdA').setAttributeNode(a); return a.value; });\n"
    "tdT('srcdoc', function () { tdE('tdF').srcdoc = 'RAW'; return tdE('tdF').getAttribute('srcdoc'); });\n"
    "var tdS = document.createElement('script');\n"
    "tdT('text', function () { tdS.text = 'RAW'; return tdS.text; });\n"
    "tdT('itext', function () { tdS.innerText = 'RAW2'; return tdS.text; });\n"
    "tdT('src', function () { tdS.src = '/td-RAW.js'; return tdS.getAttribute('src'); });\n"
    "tdT('write', function () { document.write('<em id=tdW>RAW</em>'); return tdE('tdW').textContent; });\n"
    "tdT('worker', function () { new Worker('/td-RAW-w.js'); return 'made'; });\n"
    "var tdQ = Object.keys(tdR).map(function (k) { return k + '=' + tdR[k]; }).join('&');\n"
    "fetch('/api/td-done-' + tdN + '?' + tdQ);\n"
    "fetch('/api/td-sinks-' + tdN + '?k=' + tdL.join(',').replace(/ /g, '_'));\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
