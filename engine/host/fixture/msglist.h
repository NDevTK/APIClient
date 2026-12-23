/* THE MESSAGE-LIST DOCUMENT: a `message` listener hands `e.data.s` to File System Access §3.2.1's process accept types,
   whose `(USVString or sequence<USVString>)` union forks its arms over the unknown, and renders `e.data.h` into markup
   only when the picker rejects with the SecurityError a page with no user activation gets. A list of any length, the
   empty one first, takes it there, so the composed message proves the sink where its `s` is an array: Web IDL §3.2.21
   iterates the value, and an object with no iterator is refused before the picker reads the activation.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_MSGLIST_H
#define ENGINE_HOST_FIXTURE_MSGLIST_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_MSGLIST[] =
    "<!doctype html><html><body>"
    "<div id='mtOut'></div>"
    "<script>"
    "window.addEventListener('message', async function mtOnMessage(e) {"
    "  var d = e.data;"
    "  if (d === null || typeof d !== 'object' || typeof d.s === 'string') return;"
    "  try {"
    "    await showOpenFilePicker({ types: [{ accept: { 'text/plain': d.s } }] });"
    "  } catch (ex) {"
    "    if (ex.name === 'SecurityError') document.getElementById('mtOut').innerHTML = d.h;"
    "  }"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
