/* The person-act document: a button the person moves onto, presses and releases in their own world, as the zone hands the
   acts to the instance that shows the page (solver/engine.h's engine_person_pointer), each found by the hit test and stated
   as a `person.act` notice. The question is whether each notice names the element and the number the zone gave the act, by
   which the zone knows which of its acts the instance performed; the click its release makes is the page's own request.
   One of test_forced.c's exploring documents (its TF_DOCS table), run without forking. It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PERSONACT_H
#define ENGINE_HOST_FIXTURE_PERSONACT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* The button is the parse's fourth element (html, head, body, button). The timers keep the page's world running until the
   acts, which the host hands it once it has loaded, are taken. */
static const char HTML_PERSONACT[] =
    "<!doctype html><html><body style='margin:0'>"
    "<button id=paB style='position:absolute;left:20px;top:20px;width:100px;height:40px'>act</button>"
    "<script>paB.addEventListener('click',function(e){fetch('/api/pa-click?v='+e.clientX+'_'+e.clientY+'_'+e.detail)});"
    "addEventListener('load',function(){fetch('/api/pa-loaded')});"
    "var paN=0;(function paTick(){if(++paN<400)setTimeout(paTick,0)})()</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
