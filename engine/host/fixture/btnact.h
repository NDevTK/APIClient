/* A form control's activation behaviour inside a hyperlink: DOM §2.9 runs the activation target's behaviour, the
   nearest entry of the click's path that has one, target first. Script `click()`s, one per task after the last
   one's navigation, each canceled by a `navigate` listener: a submit `<button>` and an `<input type=submit>` in a form, each inside `<a href>`; a
   `type=button` button and a span inside a link in a form; and a button with no form owner inside a link. Chrome
   for Testing 155.0.8059.84, headless: the two submit controls submit their forms (a `submit` event whose
   submitter is the control, then navigate with sourceElement the control and userInitiated true), and the other
   three follow the link (sourceElement the link, userInitiated false), so Chrome gives a `type=button` button and
   a button with no form owner no activation behaviour. One of test_forced.c's exploring documents (its TF_DOCS
   table); it ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_BTNACT_H
#define ENGINE_HOST_FIXTURE_BTNACT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_BTNACT[] =
    "<!doctype html><html><body>"
    "<form id='bf1' action='/bta/form1' method='get'><a id='ba1' href='/bta/link1'><button id='bb1'>b</button></a>"
    "</form>"
    "<form id='bf2' action='/bta/form2' method='get'><a id='ba2' href='/bta/link2'><input id='bi2' type='submit'>"
    "</a></form>"
    "<form id='bf3' action='/bta/form3' method='get'><a id='ba3' href='/bta/link3'><span id='bs3'>s</span>"
    "<button id='bb3' type='button'>b</button></a></form>"
    "<a id='ba5' href='/bta/link5'><button id='bb5'>noform</button></a>"
    "<script>"
    "var btaSubmits = [], btaIds = ['bb1', 'bi2', 'bb3', 'bs3', 'bb5'];"
    "function btaNext() {"
    "  var id = btaIds.shift();"
    "  if (id) document.getElementById(id).click();"
    "  else fetch('/api/bta-done?submits=' + btaSubmits.join('.'));"
    "}"
    "navigation.addEventListener('navigate', function (e) {"
    "  var p = new URL(e.destination.url).pathname, s = e.sourceElement;"
    "  fetch('/api/bta-' + p.slice(5) + '?src=' + (s ? s.id : 'null') + '&ui=' + e.userInitiated);"
    "  e.preventDefault();"
    "  setTimeout(btaNext, 0);"
    "});"
    "document.addEventListener('submit', function (e) {"
    "  btaSubmits.push(e.target.id + ':' + (e.submitter ? e.submitter.id : 'null'));"
    "}, true);"
    "btaNext();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
