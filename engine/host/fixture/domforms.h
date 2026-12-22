/* The form submission document: HTML §4.10.22 Form submission by submit() and requestSubmit(), and an enumeration
   attribute's setter (Web IDL §3.7.6 Attributes).
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_DOMFORMS_H
#define ENGINE_HOST_FIXTURE_DOMFORMS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_DOMFORMS[] =
    "<!doctype html><html>"
    "<body>"
    "<script>"
    "var fq = document.createElement('form'); fq.action = '/api/search';"
    "var fi = document.createElement('input'); fi.name = 'q'; fq.appendChild(fi); fi.value = state.q;"
    "var fd = document.createElement('input'); fd.name = 'off'; fd.setAttribute('disabled',''); fq.appendChild(fd);"
    "var fc = document.createElement('input'); fc.name = 'agree'; fc.setAttribute('type','checkbox');"
    "fq.appendChild(fc); document.body.appendChild(fq); fq.submit();"
    "fc.checked = true; fq.action = '/api/consent'; fq.submit();"
    "fetch('/api/formstate?v=' + (fq.elements.length === 3 && document.forms.length >= 1 ? 'isform' : 'wrong'));"
    "var fr = document.createElement('form'); fr.action = '/api/never'; document.body.appendChild(fr);"
    "fr.addEventListener('submit', function(e){ e.preventDefault(); }); fr.requestSubmit();"
    "var fof = document.createElement('iframe'); fof.name = 'fosub'; document.body.appendChild(fof);"
    "var fo = document.createElement('form'); fo.action = '/api/didsubmit'; fo.target = 'fosub';"
    "var foi = document.createElement('input'); foi.name = 'ok'; fo.appendChild(foi);"
    "document.body.appendChild(fo); foi.value = 'rs'; fo.requestSubmit();"
    "var scrign = 'wrong';"
    "try { history.scrollRestoration = 'manual'; history.scrollRestoration = 'bogus';"
    " scrign = history.scrollRestoration === 'manual' ? 'isignored' : 'changed'; } catch (e) { scrign = 'threw'; }"
    "fetch('/api/scrign?v=' + scrign);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
