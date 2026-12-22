/* The person-act document: a button the person moves onto, presses and releases in their own world, as the zone hands the
   acts to the instance that shows the page (solver/engine.h's engine_person_pointer), each found by the hit test and stated
   as a `person.act` notice. The question is whether each notice names the element and the number the zone gave the act, by
   which the zone knows which of its acts the instance performed; the click its release makes is the page's own request,
   and tells which focus moves Chrome 159.0.8154.112 indicates: a script's before the press, not the press's own nor a
   script's to a button after it, but a script's to a text field and one that asks for it.
   One of test_forced.c's exploring documents (its TF_DOCS table), run without forking. It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PERSONACT_H
#define ENGINE_HOST_FIXTURE_PERSONACT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* The button is the parse's fourth element (html, head, body, button). The host hands the acts at the
   payment after it saw /api/pa-loaded, which pays /api/pa-held too, and the timers then run until the acts are taken. */
static const char HTML_PERSONACT[] =
    "<!doctype html><html><body style='margin:0'>"
    "<button id=paB style='position:absolute;left:20px;top:20px;width:100px;height:40px'>act</button>"
    "<input id=paI style='position:absolute;top:100px'><button id=paC style='position:absolute;top:200px'>c</button>"
    "<script>function paF(e){return(e===document.activeElement?'f':'-')+(e.matches(':focus-visible')?'v':'-')}"
    "paB.addEventListener('click',function(e){var v=e.clientX+'_'+e.clientY+'_'+e.detail+'_'+paF(paB);paI.focus();v+='_'+paF(paI);"
    "paC.focus();v+='_'+paF(paC);paB.focus({focusVisible:true});fetch('/api/pa-click?v='+v+'_'+paF(paB))});"
    "addEventListener('load',function(){paC.focus();var v=paF(paC);paC.blur();fetch('/api/pa-loaded?v='+v+paF(paC))"
    ".then(function(){return fetch('/api/pa-held')}).then(paTick)});"
    "var paN=0;function paTick(){if(++paN<400)setTimeout(paTick,0)}</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
