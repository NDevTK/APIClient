/* The number form document (`numberform`): a declared number reaches layout as the double the page wrote and a
   page reads it back in CSSOM §6.7.2 "Serializing CSS Values"' six-significant-digit form. Lengths with more
   digits than that in a `style` attribute, a style rule, a lone math function and a lexbor registry shorthand
   (`gap`) each size or place a box; five rows read the specified and the computed value back. The last box,
   123.456789px tall, is laid out at the 1/64 px floor of its double (LayoutUnit), a row of its own. Each box row is
   a border box in the viewport, WxH@X_Y; Chrome for Testing 155.0.8059.84 (FONTCONFIG_FILE the paint6 profile)
   gives every value expected. One of test_forced.c's exploring documents (its TF_DOCS table). It ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_NUMBERFORM_H
#define ENGINE_HOST_FIXTURE_NUMBERFORM_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_NUMBERFORM[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>numberform</title><style>"
    "body { margin: 0; } i { display: block; width: 20px; height: 10px; } #s { height: 10.015625px; }"
    ".g { display: flex; flex-direction: column; gap: 10.015625px; }"
    "</style></head><body>"
    "<i id=\"a\" style=\"height: 10.015625px\"></i>"
    "<i id=\"c\" style=\"width: 1234567.5px; height: 1px\"></i>"
    "<i id=\"s\"></i>"
    "<i id=\"f\" style=\"height: calc(10.015625px + 0px)\"></i>"
    "<div class=\"g\"><i></i><i id=\"g\"></i></div>"
    "<i id=\"b\" style=\"height: 123.456789px\"></i>"
    "<script>"
    "function R(i){var r=document.getElementById(i).getBoundingClientRect();"
    "return r.width+'x'+r.height+'@'+r.left+'_'+r.top;}"
    "var q=[];['a','b','c','s','f','g'].forEach(function(k){q.push(k+'='+R(k));});"
    "q.push('sa='+document.getElementById('a').style.height);"
    "q.push('sf='+document.getElementById('f').style.height);"
    "q.push('ss='+document.styleSheets[0].cssRules[2].style.height);"
    "q.push('sg='+document.styleSheets[0].cssRules[3].style.rowGap);"
    "q.push('ca='+getComputedStyle(document.getElementById('a')).height);"
    "fetch('/api/numberform?'+q.join('&'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
