/* Markup that puts the page's fragment in an event handler attribute, with quotes the value cannot be left through: the
   fragment arrives with its double quote, `<` and space encoded, and the page takes the single quote out. The value is a
   program, so its hole is left in the program's grammar, a needed quote written as a character reference
   (HTML §8.1.8.1, §13.2.5.73); a person's click runs it.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_HANDLERHOLE_H
#define ENGINE_HOST_FIXTURE_HANDLERHOLE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_HANDLERHOLE[] =
    "<!doctype html><html><body><p id='hhOne'></p><p id='hhTwo'></p><script>"
    "hhOne.innerHTML = \"<div onclick='\" + location.hash.slice(1).replace(/'/g, '') + \"'>one</div>\";"
    "hhTwo.innerHTML = \"<div onclick='hhGo(\\\"\" + location.hash.substring(1).replace(/'/g, '') + \"\\\")'>two</div>\";"
    "function hhGo(v) { fetch('/api/hh/go?v=' + v); }"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
