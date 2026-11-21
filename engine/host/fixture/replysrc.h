/* THE REPLY-SOURCE DOCUMENT: replies whose body reaches markup. One fetches the address the fragment supplies,
   so the attacker points it at its own server and writes the reply: a field of its JSON reaches innerHTML, an
   innerHTML finding rooted in the attacker's answer to that request, the armed positive control. One fetches a
   fixed host's path with the same value in its query, a server the attacker cannot make answer: its reply is the
   world's, the invented negative control, and never fires. The bare document fetches the fragment's decoded
   address with no gate, as a page does: the session observes its empty example, the document's own address,
   and the attacker's answer is the world where the address is another value.
   One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK. */
#ifndef ENGINE_HOST_FIXTURE_REPLYSRC_H
#define ENGINE_HOST_FIXTURE_REPLYSRC_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_REPLYSRC[] =
    "<!doctype html><html><body><div id='rsOut'></div><div id='rsFx'></div>"
    "<script>"
    "var rsTo = location.hash.slice(1);"
    "if (rsTo !== '') fetch(rsTo).then(function (r) { return r.json(); })"
    "  .then(function (j) { document.getElementById('rsOut').innerHTML = j.msg; });"
    "if (rsTo !== '') fetch('https://api.rs-fixed.test/v1?q=' + encodeURIComponent(rsTo))"
    "  .then(function (r) { return r.json(); })"
    "  .then(function (j) { document.getElementById('rsFx').innerHTML = j.msg; });"
    "</script>" TF_CANVAS_INK "</body></html>";

static const char HTML_REPLYSRCBARE[] =
    "<!doctype html><html><body><div id='rbOut'></div><script>"
    "fetch(decodeURIComponent(location.hash.slice(1))).then(function (r) { return r.json(); })"
    "  .then(function (j) { document.getElementById('rbOut').innerHTML = j.msg; });"
    "</script>" TF_CANVAS_INK "</body></html>";

#endif
