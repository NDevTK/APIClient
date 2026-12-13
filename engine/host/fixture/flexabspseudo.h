/* The absolutely positioned pseudo-element document (`flexabspseudo`): a ::before box and a span, each
   absolutely positioned against a `position: relative` flex container that is itself a flex item, whose height
   is its container's: a `column` container's §9.7 used main size, and a wrapping `row` container's stretched
   line. CSS 2.1 §10.6.4's solve reads that height. Each row reports a box's border box in the viewport,
   X_Y_W_H; Chrome for Testing 155.0.8059.84 gives every value expected. One of test_forced.c's exploring
   documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FLEXABSPSEUDO_H
#define ENGINE_HOST_FIXTURE_FLEXABSPSEUDO_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FLEXABSPSEUDO[] =
    "<!doctype html><html><head><style>.x::before{content:\"\";position:absolute;top:0;bottom:0;left:0;width:"
    "10px;background:#00f}</style></head><body style=\"margin:0\"><div id=\"c\" style=\"display:flex;flex-dir"
    "ection:column;height:100px;width:300px\"><a id=\"a\" class=\"x\" style=\"display:flex;position:relative;"
    "flex:1\"><span id=\"s\" style=\"position:absolute;top:5px;bottom:5px;left:20px;width:30px\"></span></a><"
    "div id=\"d\" style=\"height:20px\"></div></div><div id=\"w\" style=\"display:flex;flex-wrap:wrap;width:3"
    "00px\"><a id=\"b\" class=\"x\" style=\"display:flex;position:relative;width:200px\"><span id=\"t\" style"
    "=\"position:absolute;top:0;bottom:0;left:20px;width:30px\"></span><div id=\"g\" style=\"width:10px;heigh"
    "t:10px\"></div></a><div id=\"f\" style=\"width:50px;height:30px\"></div><div id=\"e\" style=\"width:200p"
    "x;height:40px\"></div></div><div id=\"z\" style=\"height:4px\"></div><script>function R(k){var r=documen"
    "t.getElementById(k).getBoundingClientRect();return k+'='+r.left+'_'+r.top+'_'+r.width+'_'+r.height;}var "
    "Q=['c','a','s','d','w','b','t','g','f','e','z'].map(R).join('&');fetch('/api/flexabspseudo?'+Q);</script"
    ">"
    TF_CANVAS_INK
    "</body></html>";

#endif
