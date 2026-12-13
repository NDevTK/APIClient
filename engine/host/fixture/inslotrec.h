/* The `in`-over-a-written-member document: ECMAScript §10.1.7.1 OrdinaryHasProperty over a reply record after the
   page wrote a member, by the operator and by Reflect.has (the routed [[HasProperty]]), beside a member nobody
   wrote, whose answer is the record's own question and forks. Chrome for Testing 155.0.8059.84, headless, over the
   same parsed object: w=1, r=1, v=0. One of test_forced.c's exploring documents (its TF_DOCS table); it ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_INSLOTREC_H
#define ENGINE_HOST_FIXTURE_INSLOTREC_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_INSLOTREC[] =
    "<!doctype html><html><body>"
    "<script>"
    "(async function () {"
    "  var rec = await (await fetch('/api/inslotrec')).json();"
    "  rec.w = 1;"
    "  fetch('/api/inslot-set?w=' + ('w' in rec ? 1 : 0) + '&r=' + (Reflect.has(rec, 'w') ? 1 : 0) +"
    "        '&v=' + ('v' in rec ? 1 : 0));"
    "})();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
