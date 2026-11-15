/* THE ACTS-UNDER-A-TIMER DOCUMENT: a page that keeps an interval timer for as long as it lives (HTML §8.7 Timers'
   setInterval, re-armed by its own task) beside one listener for each act another party performs: a box below
   the first viewport an IntersectionObserver watches (the person's scroll), a modal dialog whose `close`
   listener fetches once it is closed (the person's close request), a value a load stores from `?at=` that a
   later load sends (the attacker opening the address again), a button's `click` listener and a Window
   `message` listener (the person's click and the attacker's post). The observer's callback fetches only on a
   call after its first, so a drive of it before the first frame, with unknown entries, is not the scroll. The
   interval never stops, so a flow of this document always has a clock-driven task ahead of it; each act's
   request is learned only if the act is offered at a task boundary while that clock still has work. The
   interval's third task reports itself.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ACTSTIMER_H
#define ENGINE_HOST_FIXTURE_ACTSTIMER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ACTSTIMER[] =
    "<!doctype html><html><body>"
    "<button id='atBtn'>go</button>"
    "<dialog id='atDialog'>atBody</dialog>"
    "<div style='height: 3000px'></div><div id='atBox' style='height: 10px'></div>"
    "<script>"
    "var atTicks = 0;"
    "setInterval(function () { atTicks++; if (atTicks === 3) fetch('/api/at/tick?n=' + atTicks); }, 1000);"
    "var atSeenN = 0;"
    "new IntersectionObserver(function atSeen(entries) {"
    "  atSeenN++;"
    "  if (atSeenN > 1 && entries[0].isIntersecting) fetch('/api/at/scrolled');"
    "}).observe(document.getElementById('atBox'));"
    "var atDialog = document.getElementById('atDialog');"
    "atDialog.addEventListener('close', function atOnClose() {"
    "  if (!atDialog.open) fetch('/api/at/closed');"
    "});"
    "atDialog.showModal();"
    "var atPrev = localStorage.getItem('atRef');"
    "if (atPrev !== null) {"
    "  fetch('/api/at/again?r=' + encodeURIComponent(atPrev));"
    "} else {"
    "  var atAsk = new URLSearchParams(location.search).get('at');"
    "  if (atAsk !== null) localStorage.setItem('atRef', atAsk);"
    "}"
    "document.getElementById('atBtn').addEventListener('click', function atOnClick() {"
    "  fetch('/api/at/click');"
    "});"
    "window.addEventListener('message', function atOnMessage(e) {"
    "  fetch('/api/at/message');"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
