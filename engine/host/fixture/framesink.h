/* Sinks inside the page's own frames, reached from the page the attacker opens: a frame whose address is the fragment,
   and a srcdoc frame that evaluates a message's member and, at a click on its button, a query parameter of its parent.
   The attack opens the page and names the frame a message or a click goes to. */
#ifndef ENGINE_HOST_FIXTURE_FRAMESINK_H
#define ENGINE_HOST_FIXTURE_FRAMESINK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FRAMESINK[] =
    "<!doctype html><html><body>"
    "<iframe id='fsIn' srcdoc=\"<button id='fsGo'>go</button><script>"
    "addEventListener('message', function fsOnMessage(e) { if (e.data && e.data.run) eval(e.data.run); });"
    "document.getElementById('fsGo').addEventListener('click', function fsOnClick() {"
    "  var c = new URLSearchParams(parent.location.search).get('c'); if (c !== null) eval(c); });"
    "</script>\"></iframe><script>"
    "var fsTo = location.hash.slice(1);"
    "if (fsTo) { var fsOut = document.createElement('iframe'); fsOut.src = fsTo; document.body.appendChild(fsOut); }"
    "</script>" TF_CANVAS_INK "</body></html>";

#endif
