/* Attributes a click runs, written from attacker sources: a handler's text, a link's address, a form's action. Each stands
   once on an element with a box, where a person's click proves it, and the first two once more on an element without one,
   where no person can click and the search says so. A link whose address begins with the page's own path is no sink. */
#ifndef ENGINE_HOST_FIXTURE_ATTRSINK_H
#define ENGINE_HOST_FIXTURE_ATTRSINK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ATTRSINK[] =
    "<!doctype html><html><body><script>"
    "var asQ = new URLSearchParams(location.search);"
    "function asAdd(tag, name, value, text) {"
    "  var el = document.createElement(tag);"
    "  el.setAttribute(name, value); if (tag === 'a') el.text = text; else el.textContent = text; document.body.appendChild(el);"
    "}"
    "var asOn = asQ.get('on'), asNo = asQ.get('no'), asTo = asQ.get('to'), asEm = asQ.get('em'), asAc = asQ.get('ac'),"
    "    asId = asQ.get('id');"
    "if (asOn !== null) asAdd('div', 'onclick', asOn, 'open');"
    "if (asNo !== null) asAdd('div', 'onclick', asNo, '');"
    "if (asTo !== null) asAdd('a', 'href', asTo, 'go');"
    "if (asEm !== null) asAdd('a', 'href', asEm, '');"
    "if (asId !== null) asAdd('a', 'href', '/item/' + asId, 'item');"
    "if (asAc !== null) {"
    "  var asForm = document.createElement('form'); asForm.setAttribute('action', asAc);"
    "  asForm.innerHTML = '<input type=submit>'; document.body.appendChild(asForm);"
    "}"
    "</script>" TF_CANVAS_INK "</body></html>";

#endif
