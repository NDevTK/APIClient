/* The reflections document: HTML §2.6.1 "Reflecting content attributes in IDL attributes" over the members added
   as rows of html_element.c's tables — the non-negative `long`, the positive `unsigned long` with and without a
   fallback, a null that is the empty string, a limited to only known values pair and a URL. Chrome for Testing
   159.0.8154.112 gives every value expected.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_REFLECTIONS_H
#define ENGINE_HOST_FIXTURE_REFLECTIONS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_REFLECTIONS[] =
    "<!doctype html><html><body><script>"
    "function rf(t,p){var r=[],e=document.createElement(t);r.push(e[p]);[7,-3,0,null,'x'].forEach(function(v){"
    "e=document.createElement(t);try{e[p]=v;var a=e.attributes[0];r.push(a?a.name+':'+a.value+':'+e[p]:'none:'+e[p])}"
    "catch(x){r.push(x.name)}});return r.join();}"
    "function put(u,v){fetch(u+'?v='+encodeURIComponent(v));}"
    "put('/api/rfMaxLength',rf('textarea','maxLength'));"
    "put('/api/rfSize',rf('input','size'));"
    "put('/api/rfRows',rf('textarea','rows'));"
    "put('/api/rfNull',rf('table','cellPadding'));"
    "put('/api/rfPriority',rf('img','fetchPriority'));"
    "put('/api/rfScope',rf('td','scope'));"
    "put('/api/rfWidth',rf('iframe','width'));"
    "put('/api/rfEnctype',rf('button','formEnctype'));"
    "put('/api/rfScroll',rf('marquee','scrollAmount'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
