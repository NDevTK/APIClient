/* The nested svg elements' parse-end `load` document: fragment parses whose nested `svg` elements Chrome sends
   `load` at their pop, beside the parses and markup it sends none, logged in order and fetched once; and a
   markup sink on an element that is never connected, which only that `load` can fire.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SVGPARSELOAD_H
#define ENGINE_HOST_FIXTURE_SVGPARSELOAD_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SVGPARSELOAD[] =
    "<!doctype html><html><body>"
    "<div id='splOut'></div>"
    "<script>"
    "var splL = []; function splP(c) { splL.push(c); }"
    "var splD = document.createElement('div');"
    /* Pop order, before the setter returns, on an element in no document. */
    "splD.innerHTML = '<svg><svg onload=splP(\"b\")><svg onload=splP(\"c\")></svg></svg>"
                      "<svg onload=splP(\"d\")></svg></svg>'; splP('r');"
    /* Unclosed, so the pop is the parse end's; a fragment nobody inserts. */
    "var splR = document.createRange(); splR.selectNodeContents(splD);"
    "splR.createContextualFragment('<svg><svg onload=splP(\"x\")>'); splP('s');"
    /* Template contents: no browsing context. */
    "document.createElement('template').innerHTML = '<svg><svg onload=splP(\"t\")>'; splP('T');"
    /* setHTMLUnsafe sends it with one argument and not with two. */
    "splD.setHTMLUnsafe('<svg><svg onload=splP(\"u\")>', {}); splP('U');"
    "splD.setHTMLUnsafe('<svg><svg onload=splP(\"v\")>'); splP('V');"
    /* A listener the first one adds to its parent is there when the parent pops. */
    "splD.innerHTML = '<svg><svg><svg onload=\"splP(&quot;p&quot;);this.parentNode.addEventListener(&quot;load&quot;,"
                      "function(){splP(&quot;q&quot;)})\"></svg></svg></svg>'; splP('Q');"
    /* Invented negatives: an HTML element's onload, an svg's onclick, an outermost svg in a fragment. */
    "splD.innerHTML = '<div onload=splP(\"n\")></div><svg><svg onclick=splP(\"k\")></svg></svg>"
                      "<svg onload=splP(\"o\")></svg>'; splP('N');"
    "splD.innerHTML = '<svg><svg onload=\"splP(event.isTrusted+&quot;-&quot;+event.bubbles+&quot;-&quot;+"
                      "event.cancelable)\"></svg></svg>'; splP('E');"
    "fetch('/api/spl?log=' + splL.join('.'));"
    /* @S HTML: a markup write on an element that is never connected. */
    "document.createElement('div').innerHTML = '<div>' + state.spldh + '</div>';"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
