/* The focus indication document: which focus moves `:focus-visible` matches after, as Chrome 159.0.8154.112 has it. Before any
   press a script's move is indicated. The person then clicks a button: the click's own move is not, nor is a script's to
   another button after it, but a script's to a text field and one whose focus(options) asks for it are.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FOCUSRING_H
#define ENGINE_HOST_FIXTURE_FOCUSRING_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* The button is the parse's fourth element (html, head, body, button), so the relayed act names it `parse#4`. */
static const char HTML_FOCUSRING[] =
    "<!doctype html><html><body><button id=frB>b</button><input id=frI><button id=frC>c</button>"
    "<script>"
    "function frF(e){return(e===document.activeElement?'f':'-')+(e.matches(':focus-visible')?'v':'-')}"
    "frC.focus();var frL=frF(frC);frC.blur();fetch('/api/fr-load?v='+frL+frF(frC));"
    "frB.addEventListener('click',function frOnClick(){var v=frF(frB);frI.focus();v+='_'+frF(frI);frC.focus();"
    "v+='_'+frF(frC);frB.focus({focusVisible:true});fetch('/api/fr-click?v='+v+'_'+frF(frB))});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The person's click on the button as the person's world states it (`person.act`'s fields): after the document
   completed, due on no reply. */
#define TF_FOCUSRING_ACT \
    "click\t\tparse#4\t{\"clientX\":12,\"clientY\":14,\"screenX\":12,\"screenY\":14}\tnone\tcomplete"

#endif
