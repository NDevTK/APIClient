/* HTML §7.4.2.3.2's evaluate a javascript: URL steps 10-17: a program whose completion is a String puts a Document parsed
   from it in the navigable, at the old one's URL, in a new Window behind the same WindowProxy, whose container fires
   `load`; a String object makes none, and a load the program itself began commits after it. Two paths give the String
   two values. The values are Chrome 159.0.8154.112's on the same page. */
#ifndef ENGINE_HOST_FIXTURE_JSRESULT_H
#define ENGINE_HOST_FIXTURE_JSRESULT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_JSRESULT[] =
    "<!doctype html><html><head></head><body>\n"
    "<iframe id=jrA src=\"/jr-kid.html?q#h\"></iframe><iframe id=jrB></iframe><iframe id=jrC src=\"/jr-kid.html\"></iframe><iframe id=jrD src=\"/jr-kid.html\"></iframe>\n"
    "<script>\n"
    "var jrN = location.hash === '#two' ? 'two' : 'one', jrS = [], jrO = {}, jrL = {}, jrG = document.getElementById.bind(document);\n"
    "['jrA', 'jrB', 'jrC', 'jrD'].forEach(function (i) { jrG(i).onload = function () { jrL[i] = (jrL[i] || 0) + 1; }; });\n"
    "setTimeout(function () {\n"
    "  ['jrA', 'jrB', 'jrC', 'jrD'].forEach(function (i) { var w = jrG(i).contentWindow; jrO[i] = [w, w.document]; w.jrOld = 1; jrL[i] = 0; });\n"
    "  jrG('jrA').src = \"javascript:'<title>t\" + jrN + \"</title><p>x<script>parent.jrS.push(document.readyState + document.URL)</scr\" + \"ipt>\\u00e9'\";\n"
    "  jrG('jrB').contentWindow.location.href = \"javascript:'<p>\" + jrN + \"'\";\n"
    "  jrG('jrC').src = \"javascript:new String('<p>no')\";\n"
    "  jrG('jrD').src = \"javascript:location.href='/jr-other.html';'<p>x'\";\n"
    "}, 200);\n"
    "setTimeout(function () {\n"
    "  var a = ['jrA', 'jrB', 'jrC', 'jrD'].map(function (i) {\n"
    "    var w = jrG(i).contentWindow, d = w.document;\n"
    "    return [w === jrO[i][0], d === jrO[i][1], w.jrOld === 1, jrL[i], d.URL.replace('https://x.test', '')].join('.');\n"
    "  }), d = jrG('jrA').contentDocument;\n"
    "  fetch('/api/jr-done-' + jrN + '?f=' + a.join(',').replace(/[?#]/g, '_') + '&a=' + [d.title, d.characterSet, d.compatMode, d.readyState, d.body.lastChild.lastChild.data.charCodeAt(0)].join() + '&b=' + jrG('jrB').contentDocument.body.textContent + '&s=' + jrS.join().replace(/[?#]/g, '_'));\n"
    "}, 700);\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
