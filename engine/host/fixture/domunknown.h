/* The unknown arguments document: a DOM member asked a boolean, an options bag or a token by a value the page does not
   know, so that each one is answered both ways.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_DOMUNKNOWN_H
#define ENGINE_HOST_FIXTURE_DOMUNKNOWN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_DOMUNKNOWN[] =
    "<!doctype html><html>"
    "<body>"
    "<script>"
    "var cl = document.createElement('div'); cl.className = 'x y'; document.body.appendChild(cl);"
    "var cll = cl.classList; cl.appendChild(document.createElement('b'));"
    "var bpar = document.createElement('section'); var bkid = document.createElement('em');"
    "bpar.appendChild(bkid); document.body.appendChild(bpar);"
    "fetch('/api/clunknown?v=' + cll.contains(location.hash)"
    " + '&c=' + cll.contains('x') + '&h=' + location.hash);"
    "bpar.addEventListener('unkcap', function(e){ fetch('/api/aelunk?v='"
    " + (e.eventPhase === 1 ? 'aelcapturing' : 'aelbubbling')); }, state.listen);"
    "bkid.dispatchEvent(new Event('unkcap', { bubbles: true }));"
    "cll.toggle('bfork', state.beta);"
    "fetch('/api/boolarg?v=' + (cll.contains('bfork') ? 'boolon' : 'booloff'));"
    "bpar.hidden = state.beta2;"
    "fetch('/api/boolattr?v=' + (bpar.hasAttribute('hidden') ? 'attrset' : 'attrclear'));"
    "fetch('/api/boolclone?v='"
    " + (cl.cloneNode(state.beta3).childNodes.length ? 'clonedeep' : 'cloneshallow'));"
    "cll.toggle('bctl', true);"
    "fetch('/api/boolctl?v=' + (cll.contains('bctl') ? 'ctlon' : 'ctloff'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
