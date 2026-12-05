/* The `dir` attribute document (`dirattr`): HTML §15.3.5 "Bidirectional text"'s `direction` and `unicode-bidi`
   rows over `:dir()`, and the layout they direct. Each case is a 300px block holding a 100px inline-block, whose
   left edge is 200 in a right-to-left block and 0 in a left-to-right one; a block with no `dir` inherits its
   parent's direction. One of test_forced.c's exploring documents (its TF_DOCS table). Chrome for Testing
   155.0.8059.84 gives every value its rows expect. It ends with TF_CANVAS_INK, which test_forced.c defines
   before including it. */
#ifndef ENGINE_HOST_FIXTURE_DIRATTR_H
#define ENGINE_HOST_FIXTURE_DIRATTR_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_DIRATTR[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>dirattr</title><style>"
    "body { margin: 0; }"
    ".c { width: 300px; height: 20px; }"
    ".c > span { display: inline-block; width: 100px; height: 10px; }"
    "</style></head><body>"
    "<div id=\"r\" class=\"c\" dir=\"rtl\"><span id=\"r1\"></span></div>"
    "<div id=\"l\" class=\"c\" dir=\"ltr\"><span id=\"l1\"></span></div>"
    "<div id=\"i\" class=\"c\" dir=\"rtl\"><div id=\"i2\" class=\"c\"><span id=\"i1\"></span></div></div>"
    "<div id=\"n\" class=\"c\"><span id=\"n1\"></span></div>"
    "<p id=\"b\">x<bdi id=\"b1\">\xd9\x85\xd8\xb1\xd8\xad\xd8\xa8\xd8\xa7</bdi></p>"
    "<script>"
    "function X(i){return document.getElementById(i).getBoundingClientRect().left;}"
    "function S(i){var s=getComputedStyle(document.getElementById(i));return s.direction+'_'+s.unicodeBidi;}"
    "fetch('/api/dirattr?r1='+X('r1')+'&l1='+X('l1')+'&i1='+X('i1')+'&n1='+X('n1')+'&r='+S('r')+'&l='+S('l')+"
    "'&i2='+S('i2')+'&n='+S('n')+'&b='+S('b')+'&b1='+S('b1'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
