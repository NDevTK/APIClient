/* Clicks and typing on elements whose handlers are content attributes. The values are Chrome 159.0.8154.112's for the
   same clicks.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_INLINEACT_H
#define ENGINE_HOST_FIXTURE_INLINEACT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* Two buttons share one handler text, so only their targets tell them apart. The handler that does not parse is
   reported by the click that reaches it, and no click of it is driven, so nothing asks for `/api/ia/error`. */
static const char HTML_INLINEACT[] =
    "<!doctype html><html><body>"
    "<script>"
    "onerror = function () { fetch('/api/ia/error'); };"
    "function iaBuy(id) { fetch('/api/ia/buy?id=' + id); }"
    "</script>"
    "<button id='iaOne' value='1' onclick='iaBuy(this.value)'>one</button>"
    "<button id='iaTwo' value='2' onclick='iaBuy(this.value)'>two</button>"
    "<button id='iaBad' onclick='}'>bad</button>"
    "<form id='iaForm'><input name='sku' value='k7'>"
    "<button id='iaIn' type='button' onclick=\"fetch('/api/ia/form?s=' + sku.value + '&t=' + event.type)\">in</button></form>"
    "<input id='iaText' oninput=\"fetch('/api/ia/typed?n=' + this.id)\">"
    "<button id='iaWorld' onclick=\"fetch('/api/ia/world?w=kept')\">world</button>"
    "<script>"
    /* One world gives the button another handler before any click. */
    "if (location.hash.length > 3) iaWorld.setAttribute('onclick', \"fetch('/api/ia/world?w=changed')\");"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
