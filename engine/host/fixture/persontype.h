/* The person-typing document: an `input type=email` a script focused, which the person types into. HTML §4.10.20's
   selection members do not apply to the state and it holds a text entry cursor all the same. The questions are the value
   after three characters and a Backspace, `selectionStart`, and where a character goes after a script set the value. Then a
   number field: a letter it refuses, a text that is no number yet, one that is none after all, and the step an arrow key
   makes, each with its events, the value and `badInput`. The values are Chrome 159.0.8154.112's for the same keys.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PERSONTYPE_H
#define ENGINE_HOST_FIXTURE_PERSONTYPE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PERSONTYPE[] =
    "<!doctype html><html><body><input id=ptE type=email><input id=ptN type=number step=0.1>"
    "<script>"
    "ptE.addEventListener('input',function ptOnInput(){var v=ptE.value;"
    "if(v==='a@c'){fetch('/api/pt-email?v='+encodeURIComponent(v)+'&s='+ptE.selectionStart);ptE.value='xy@h'}"
    "else if(v.length===5){fetch('/api/pt-set?v='+encodeURIComponent(v));ptN.focus()}});"
    "var ptL=[];['beforeinput','input','change'].forEach(function(t){ptN.addEventListener(t,function ptOnNumber(e){"
    "ptL.push([t.slice(0,2),e.inputType,e.data,ptN.value,ptN.validity.badInput].join('.'));"
    "if(t==='change')fetch('/api/pt-number?v='+ptL.join('_'))})});"
    "ptE.focus();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The person's keys as the person's world states them (`person.act`'s fields), each pressed and released, after the document
   completed, due on no reply. */
#define TF_PERSONTYPE_EVENT(pressed, key, text) \
    "key\t\tdocument\t{\"pressed\":" pressed ",\"repeat\":false,\"key\":\"" key "\",\"code\":\"\",\"text\":\"" text \
    "\",\"location\":0,\"keyCode\":0,\"modifiers\":0}\tnone\tcomplete"
#define TF_PERSONTYPE_KEY(key, text) TF_PERSONTYPE_EVENT("true", key, text), TF_PERSONTYPE_EVENT("false", key, "")
static const char *const TF_PERSONTYPE_ACTS[] = {
    TF_PERSONTYPE_KEY("a", "a"), TF_PERSONTYPE_KEY("b", "b"), TF_PERSONTYPE_KEY("Backspace", ""),
    TF_PERSONTYPE_KEY("@", "@"), TF_PERSONTYPE_KEY("c", "c"), TF_PERSONTYPE_KEY("z", "z"),
    TF_PERSONTYPE_KEY("a", "a"), TF_PERSONTYPE_KEY(".", "."), TF_PERSONTYPE_KEY("2", "2"), TF_PERSONTYPE_KEY("e", "e"),
    TF_PERSONTYPE_KEY("Backspace", ""), TF_PERSONTYPE_KEY("ArrowUp", ""),
};

#endif
