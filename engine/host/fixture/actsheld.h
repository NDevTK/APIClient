/* THE ACTS-HELD DOCUMENT: sixteen buttons, each with its own `click` listener sending the button's number, beside
   an interval timer that never stops (HTML §8.7 Timers' setInterval). Every task boundary of every world offers a
   click on each button, so the frontier always holds act arms no pick has reached yet, and what each of them
   holds is what the census reads. The interval's third task reports itself.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ACTSHELD_H
#define ENGINE_HOST_FIXTURE_ACTSHELD_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ACTSHELD[] =
    "<!doctype html><html><body>"
    "<div id='ahList'></div>"
    "<script>"
    "var ahTicks = 0;"
    "setInterval(function () { ahTicks++; if (ahTicks === 3) fetch('/api/ah/tick?n=' + ahTicks); }, 1000);"
    "var ahList = document.getElementById('ahList');"
    "for (var ahI = 0; ahI < 16; ahI++) (function (k) {"
    "  var b = document.createElement('button');"
    "  b.id = 'ahBtn' + k;"
    "  ahList.appendChild(b);"
    "  b.addEventListener('click', function ahClick() { fetch('/api/ah/click?b=' + k); });"
    "})(ahI);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
