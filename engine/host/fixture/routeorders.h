/* The orders document: a page that loads its orders, of a tab its fragment names, and writes a posted message's `roHtml` into
   markup with no check of the sender. The path of an ordinary visit rests on nothing; beside it stand paths whose load
   failed, and one of those reaches the markup write first. The finding is the ordinary visit's.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_ROUTEORDERS_H
#define ENGINE_HOST_FIXTURE_ROUTEORDERS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ROUTEORDERS[] =
    "<!doctype html><html><body><p id='roOut'>loading</p>"
    "<button onclick=\"fetch('/api/ro-orders/7/cancel',{method:'POST',body:'{}'})\">Cancel</button>"
    "<script>"
    "var roTab = location.hash.slice(1) || 'open', roOut = document.getElementById('roOut');"
    "fetch('/api/ro-orders/' + roTab, { credentials: 'include' }).then(function (r) { return r.json(); })"
    "  .then(function (d) { roOut.textContent = d.length + ' orders'; });"
    "addEventListener('message', function roOnMessage(e) {"
    "  if (e.data && e.data.kind === 'note') fetch('/api/ro-notes', { method: 'POST', body: JSON.stringify({ text: e.data.text }) });"
    "  if (e.data && e.data.kind === 'show') roOut.innerHTML = e.data.roHtml;"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
