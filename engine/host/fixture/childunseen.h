/* Children written below elements without a box (`childunseen`, `childkept`): core/css/child_change.h's question. Each write of
   `childunseen` is followed by a read of where a box is and, once a frame was painted, of its pixel: a script put into the head
   moves nothing, and one a `:has()` names moves the box until it goes; a style sheet put there applies; `:empty` of an element
   with no box, beside the box and of an element it hides, reads the text it is given; and an option given to a select that is
   shown widens it. The values follow from the rules. `childkept` puts a script into the head and takes it out, and writes the
   title, forty times with a read of layout after each, and the page is laid out once. Two of test_forced.c's exploring
   documents (its TF_DOCS table), run as the person's world with its frames shown. */
#ifndef ENGINE_HOST_FIXTURE_CHILDUNSEEN_H
#define ENGINE_HOST_FIXTURE_CHILDUNSEEN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CHILDUNSEEN[] =
    "<!doctype html><html><head><title>one</title><style>body { margin: 0 } #b { margin-top: 10px; height: 20px; background: "
    "#ff0000 } html:has(script.mark) #b { margin-top: 50px } #h { display: none } #h:empty ~ #b { margin-left: 7px } "
    ".box:empty { display: none } .box { height: 100px } select { position: absolute; top: 300px }</style></head><body>"
    "<div id=h></div><div id=b></div><div class=box id=x></div><div id=y>after</div><select id=s><option>i</select>"
    "<script>var H = document.head, r = [], p = [];"
    "function g(id) { return document.getElementById(id) } function at() { r.push(g('b').getBoundingClientRect().top + '.' +"
    "g('b').offsetLeft + '.' + (g('y').getBoundingClientRect().top - g('b').getBoundingClientRect().bottom)) }"
    "function put(c, k) { var e = document.createElement(k || 'script'); if (c) e.className = c; H.appendChild(e); return e }"
    "function frame(f) { requestAnimationFrame(function () { setTimeout(function () { p.push(paintedFramePixel(300, 25) + '.' +"
    "paintedFramePixel(300, 55)); f() }, 0) }) }"
    "var m, st, w, steps = [function () { put() }, function () { m = put('mark') }, function () { m.remove() },"
    "function () { document.title = 'two' }, function () { st = put('', 'style'); st.textContent = '#b { margin-top: 30px }' },"
    "function () { st.remove() }, function () { g('h').appendChild(document.createTextNode('t')) },"
    "function () { g('h').textContent = '' }, function () { g('x').append('full') }, function () { g('x').textContent = '' }];"
    "function next() { if (steps.length) { steps.shift()(); at(); frame(next); return } w = g('s').offsetWidth;"
    "g('s').firstChild.append(' and much longer than it was'); fetch('/api/childunseen?r=' + r.join() + '&p=' + p.join() +"
    "'&s=' + (g('s').offsetWidth > w + 50) + '&t=' + document.title) }"
    "onload = function () { at(); frame(next) };</script>" TF_CANVAS_INK "</body></html>";

static const char HTML_CHILDKEPT[] =
    "<!doctype html><html><head><title>one</title><style>div { height: 5px } p:has(b) { color: #000001 }</style></head><body>"
    "<div></div><div></div><div></div><div></div><div></div><div></div><div></div><div></div><div></div><div></div>"
    "<div></div><div></div><div></div><div></div><div></div><div></div><div></div><div></div><div></div><div></div><div id=e></div>"
    "<script>onload = function () { requestAnimationFrame(function () { setTimeout(function () { var s = 0, i, e;"
    "s += document.getElementById('e').offsetTop; for (i = 0; i < 40; i++) { e = document.createElement('script');"
    "document.head.appendChild(e); s += document.getElementById('e').offsetTop; document.head.removeChild(e);"
    "document.title = 't' + i; s += document.getElementById('e').offsetTop } fetch('/api/childkept?s=' + s) }, 0) }) };"
    "</script>" TF_CANVAS_INK "</body></html>";

#endif
