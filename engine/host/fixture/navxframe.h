/* The cross-document navigate event of another navigable: HTML §7.4.2.2 fires it at the TARGET navigable's
   Navigation, in that navigable's realm, when the target's active document is same origin-domain with the
   source document and is not the initial about:blank. A parent navigates its srcdoc frame four ways once the
   frame has loaded, each canceled by a `navigate` listener the parent adds to the frame's Navigation: the frame's
   `location.href`, a script `click()` on a link targeting the frame, `requestSubmit()` on a GET form targeting
   it, and `open(url, name)`. Chrome for Testing 155.0.8059.84, headless: sourceElement null, the link, the form,
   and null; userInitiated false, destination.sameDocument false, cancelable true and navigationType push for all
   four; each event is an instance of the frame's NavigateEvent; open() returns the frame's WindowProxy; and the
   frame stays where it was. One of test_forced.c's exploring documents (its TF_DOCS table); it ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_NAVXFRAME_H
#define ENGINE_HOST_FIXTURE_NAVXFRAME_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_NAVXFRAME[] =
    "<!doctype html><html><body>"
    "<iframe id='nxf' name='nxf' srcdoc='<p>frame</p>'></iframe>"
    "<a id='nxfLink' href='/nxf/link' target='nxf'>link</a>"
    "<form id='nxfForm' action='/nxf/form' method='get' target='nxf'><input name='q' value='1'></form>"
    "<script>"
    "var nxfFrame = document.getElementById('nxf');"
    "nxfFrame.onload = function () { nxfFrame.onload = null; setTimeout(nxfGo, 0); };"
    "function nxfGo() {"
    "  var w = nxfFrame.contentWindow, path = w.location.href;"
    "  w.navigation.addEventListener('navigate', function (e) {"
    "    var p = new URL(e.destination.url).pathname, s = e.sourceElement;"
    "    fetch('/api/nxf-' + p.slice(5) + '?src=' + (s ? s.id : 'null') + '&ui=' + e.userInitiated +"
    "          '&sd=' + e.destination.sameDocument + '&c=' + e.cancelable + '&realm=' +"
    "          (e instanceof w.NavigateEvent) + '&type=' + e.navigationType);"
    "    e.preventDefault();"
    "  });"
    "  w.location.href = '/nxf/loc';"
    "  document.getElementById('nxfLink').click();"
    "  document.getElementById('nxfForm').requestSubmit();"
    "  var opened = open('/nxf/open', 'nxf');"
    "  setTimeout(function () { fetch('/api/nxf-done?same=' + (nxfFrame.contentWindow.location.href === path) +"
    "                                 '&ow=' + (opened === w)); }, 0);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
