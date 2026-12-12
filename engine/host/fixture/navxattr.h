/* HTML §4.8.5's iframe attribute change steps navigate a same-origin frame, and §7.4.2.2 fires the navigate event at
   the frame's Navigation inside the write. A parent waits for its srcdoc frame to load, adds a canceling `navigate`
   listener to the frame's Navigation, then writes `srcdoc`, removes it (the frame has no `src`, so about:blank),
   calls `setAttribute('src', …)`, sets `.src`, and removes `src` (about:blank), recording a marker after each
   write. Chrome for Testing 155.0.8059.84, headless: one event per write, before the write returns (the order
   srcdoc.w1.blank.w2.attr.w3.prop.w4.blank.w5), each with userInitiated false, destination.sameDocument false,
   cancelable true and sourceElement null, an instance of the frame's NavigateEvent, navigationType replace for
   about:srcdoc (§7.4.2.2: the url equals the active document's) and push for the rest; the frame stays where it
   was. One of test_forced.c's exploring documents (its TF_DOCS table); it ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_NAVXATTR_H
#define ENGINE_HOST_FIXTURE_NAVXATTR_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_NAVXATTR[] =
    "<!doctype html><html><body>"
    "<iframe id='nxa' srcdoc='<p>frame</p>'></iframe>"
    "<script>"
    "var nxaFrame = document.getElementById('nxa'), nxaSeq = [];"
    "nxaFrame.onload = function () { nxaFrame.onload = null; setTimeout(nxaGo, 0); };"
    "function nxaGo() {"
    "  var f = nxaFrame, w = f.contentWindow, path = w.location.href;"
    "  w.navigation.addEventListener('navigate', function (e) {"
    "    var u = e.destination.url, k = u.indexOf('about:') === 0 ? u.slice(6) : new URL(u).pathname.slice(5);"
    "    nxaSeq.push(k);"
    "    fetch('/api/nxa-' + k + '?ui=' + e.userInitiated + '&sd=' + e.destination.sameDocument + '&c=' +"
    "          e.cancelable + '&realm=' + (e instanceof w.NavigateEvent) + '&type=' + e.navigationType +"
    "          '&src=' + (e.sourceElement ? 'el' : 'null'));"
    "    e.preventDefault();"
    "  });"
    "  f.srcdoc = '<p>y</p>'; nxaSeq.push('w1');"
    "  f.removeAttribute('srcdoc'); nxaSeq.push('w2');"
    "  f.setAttribute('src', '/nxa/attr'); nxaSeq.push('w3');"
    "  f.src = '/nxa/prop'; nxaSeq.push('w4');"
    "  f.removeAttribute('src'); nxaSeq.push('w5');"
    "  setTimeout(function () { fetch('/api/nxa-done?seq=' + nxaSeq.join('.') + '&same=' +"
    "                                 (f.contentWindow.location.href === path)); }, 0);"
    "}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
