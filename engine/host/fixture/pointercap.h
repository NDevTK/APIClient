/* Pointer capture over a person's click, and the position a mouse event has in its target. The values are what Chrome
   159.0.8154.112 gives for the same page and the same click.
   Two of test_forced.c's exploring documents (its TF_DOCS table). Each ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_POINTERCAP_H
#define ENGINE_HOST_FIXTURE_POINTERCAP_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* A drag handle's first line, and where the rest of the click then goes. Each world captures to its own element. */
static const char HTML_POINTERCAP[] =
    "<!doctype html><html><body><div id='pcOne'>one</div><div id='pcTwo'>two</div>"
    "<script>"
    "var pcLog = [], pcArm = 'one', pcTo = pcOne;"
    "function pcTry(f) { try { return f(); } catch (e) { return e.name; } }"
    "['pointerdown', 'mousedown', 'gotpointercapture', 'pointerup', 'mouseup', 'lostpointercapture'].forEach(function (t) {"
    "  window.addEventListener(t, function (e) {"
    "    pcLog.push(t.replace('pointer', 'p').replace('mouse', 'm') + e.target.id.slice(2));"
    "  });"
    "});"
    "fetch('/api/pc/none?l=' + [pcTry(function () { return pcOne.setPointerCapture(1); }), pcOne.hasPointerCapture(1),"
    "  pcTry(function () { pcOne.setPointerCapture(99); }), pcTry(function () { pcOne.releasePointerCapture(99); }),"
    "  pcTry(function () { document.createElement('p').setPointerCapture(1); })].join('_'));"
    "pcOne.addEventListener('pointerdown', function pcDown(e) {"
    "  pcTo.setPointerCapture(e.pointerId); pcLog.push(pcTo.hasPointerCapture(e.pointerId));"
    "});"
    "pcOne.addEventListener('click', function pcPress() {});"
    "window.addEventListener('click', function pcClick(e) {"
    "  if (e.isTrusted) fetch('/api/pc/' + pcArm + '?l=' + pcLog.join('_') + '_' + e.target.id); pcLog = [];"
    "});"
    "if (location.hash.length > 3) { pcArm = 'two'; pcTo = pcTwo; }"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* offsetX and offsetY through a scroll position and a transform, one world scrolled on. */
static const char HTML_EVENTOFFSET[] =
    "<!doctype html><html><body style='margin:0'>"
    "<div id='eoList' style='position:absolute;left:30px;top:20px;width:100px;height:60px;overflow:auto;"
    "border:3px solid;padding:5px'>"
    "<div id='eoRow' style='height:400px'>x</div></div>"
    "<div id='eoTurn' style='position:absolute;left:200px;top:100px;width:100px;height:50px;"
    "transform:translate(20px,10px) rotate(90deg)'>t</div>"
    "<script>"
    "function eoAt(el, x, y) {"
    "  var at; el.addEventListener('m', function (e) { at = Math.round(e.offsetX) + '_' + Math.round(e.offsetY); }, { once: true });"
    "  el.dispatchEvent(new MouseEvent('m', { clientX: x, clientY: y })); return at;"
    "}"
    /* A pointer event keeps a coordinate's fraction, a mouse event and a click do not. */
    "fetch('/api/eo/frac?l=' + [[MouseEvent, 'm'], [PointerEvent, 'pointermove'], [PointerEvent, 'click']].map(function (c) {"
    "  var e = new c[0](c[1], { screenX: -0.6, clientX: 2.9, clientY: -3.2, movementX: 4.9 });"
    "  return [e.screenX, e.x, e.clientY, e.pageX, e.offsetX, e.offsetY, e.movementX].join('_'); }).join('.'));"
    "eoList.scrollTop = 50;"
    "fetch('/api/eo/at?l=' + [eoAt(eoRow, 60, 50), eoAt(eoList, 60, 50), eoAt(eoTurn, 260, 120)].join('.'));"
    "if (location.hash.length > 3) eoList.scrollTop = 80;"
    "setTimeout(function () { fetch('/api/eo/world?l=' + eoAt(eoRow, 60, 50)); }, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
