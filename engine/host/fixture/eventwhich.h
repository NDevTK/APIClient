/* `which` on each kind of UIEvent (UI Events §7.1), as Chrome 159.0.8154.112 gives it: a MouseEvent's button plus one, a
   KeyboardEvent's keyCode, 0 on the rest, and never an init dictionary's member.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_EVENTWHICH_H
#define ENGINE_HOST_FIXTURE_EVENTWHICH_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_EVENTWHICH[] =
    "<!doctype html><html><body><button id='wh'>w</button>"
    "<script>"
    "function whNew(C, i) { return new C('x', i).which; }"
    "var whRead = 0, whInit = { get which() { whRead++; return 9; } };"
    "fetch('/api/wh/new?l=' + [whNew(UIEvent, whInit), whNew(MouseEvent, whInit), whNew(MouseEvent, { button: 2 }),"
    "  whNew(MouseEvent, { button: -1 }), whNew(PointerEvent), whNew(WheelEvent, { button: 1 }), whNew(FocusEvent),"
    "  whNew(KeyboardEvent, { keyCode: 13, charCode: 65 }), whNew(KeyboardEvent, { charCode: 65 }), whRead].join('_'));"
    "var whLog = [];"
    "['pointerdown', 'mousedown', 'pointerup', 'mouseup'].forEach(function (t) {"
    "  wh.addEventListener(t, function (e) { whLog.push(e.which); });"
    "});"
    "wh.addEventListener('click', function whClick(e) {"
    "  if (e.isTrusted) fetch('/api/wh/person?l=' + whLog.join('_') + '_' + e.which);"
    "});"
    /* One world gives the event another button. */
    "var whEvent = new MouseEvent('a', { button: 1, buttons: 3 });"
    "if (location.hash.length > 3) whEvent.initMouseEvent('b', true, true, window, 1, 0, 0, 0, 0, 0, 0, 0, 0, 2, null);"
    "setTimeout(function () { fetch('/api/wh/world?w=' + whEvent.which + '_' + whEvent.button + '_' + whEvent.buttons); }, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
