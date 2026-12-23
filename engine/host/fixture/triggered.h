/* Requests of fixed bytes an attacker brings about or does not: one a message handler sends for one type of message, one a
   parameter of the address gates, one both send that the page also sends on its load, one behind a person's click, and one a
   message sends after that click. The attacker's are each sent again by a run handed only the attacker's part. The last is
   behind a test of the address that no address passes, so no run sends it. */
#ifndef ENGINE_HOST_FIXTURE_TRIGGERED_H
#define ENGINE_HOST_FIXTURE_TRIGGERED_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TRIGGERED[] =
    "<!doctype html><html><body><button id='trGo' style='width:200px;height:60px'>go</button><script>"
    "function trPost(u) { fetch(u, { method: 'POST', body: 'a=1' }); }"
    "var trArmed = false;"
    "addEventListener('message', function (e) {"
    "  if (e.data.type === 'delete') { trPost('/api/tr-message'); trPost('/api/tr-load'); }"
    "  if (trArmed) trPost('/api/tr-both');"
    "});"
    "if (new URLSearchParams(location.search).get('confirm') === '1') { trPost('/api/tr-address'); trPost('/api/tr-load'); }"
    "document.getElementById('trGo').addEventListener('click', function () { trArmed = true; trPost('/api/tr-click'); });"
    "if (location.search.replace(/./g, '').length > 3) trPost('/api/tr-never');"
    "trPost('/api/tr-load');"
    "</script>" TF_CANVAS_INK "</body></html>";

#endif
