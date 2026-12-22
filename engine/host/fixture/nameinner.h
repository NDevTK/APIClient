/* The inner names document: an id and a name written on descendants of a subtree after the subtree joined the page's
   document (DOM §4.2.3 insert), then a fork on the fragment whose arms rename the element and remove the subtree. Each
   answer reads the document's name index, whose recount at the session's close is what fails when an undone insert
   leaves a value behind.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_NAMEINNER_H
#define ENGINE_HOST_FIXTURE_NAMEINNER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_NAMEINNER[] =
    "<!doctype html><html><body><script>"
    "function has(i){return !!document.getElementById(i);}"
    "var b=document.createElement('div');b.innerHTML='<i></i><img name=niOld>';document.body.appendChild(b);"
    "b.firstChild.id='zed';b.lastChild.name='niNew';"
    "fetch('/api/niOwn?v='+has('zed')+'.'+typeof document.niNew+'.'+typeof document.niOld);"
    "if(location.hash.length>4){b.firstChild.id='far';fetch('/api/niFork/far?v='+has('zed')+'.'+has('far'));}"
    "else{b.remove();b.firstChild.id='out';"
    "fetch('/api/niFork/out?v='+has('zed')+'.'+has('out')+'.'+typeof document.niNew);}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
