/* A value that is one CSS-wide roll-back keyword only once var() is replaced (css-values-5 "Invalid Substitution"), as
   WordPress's image block writes `display: var(--x,revert-layer)`: the cascade answers as if the keyword had been declared.
   Chrome 159.0.8154.112's values.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_VARROLLBACK_H
#define ENGINE_HOST_FIXTURE_VARROLLBACK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_VARROLLBACK[] =
    "<!doctype html><html><head><style>@layer a,b;@layer a{.a{display:grid;color:red;width:10px;padding:1px;font-variant-nu"
    "meric:ordinal}}@layer b{.a{display:var(--n,revert-layer);color:var(--n, revert-layer);width:var(--n,revert);padding:va"
    "r(--n,revert-layer);font-variant-numeric:var(--n,revert-layer)}}figure.f{display:var(--n,revert-layer);margin:var(--n,"
    "revert)}.r{color:blue}.r2{color:var(--n,revert-rule)}.c{width:5px;width:var(--n,revert-layer)}.l{margin-inline:3px}.l2"
    "{margin-left:var(--n,revert-rule)}@layer a{.d{height:1px}}@layer b{.d{height:var(--n,revert-layer)}}.d{height:var(--n,"
    "revert-layer)}.k{color:var(--n,inherit)}.w{color:var(--n,initial)}.z{--n:7px;width:var(--n,revert-layer)}</style></hea"
    "d><body>"
    "<script>"
    "var i=0,q=function(h,p){var t=document.createElement('div');t.innerHTML=h;document.body.appendChild(t);t.style.color='"
    "rgb(1,2,3)';var c=getComputedStyle(t.firstChild);fetch('/api/vrb/'+i+++'?v='+encodeURIComponent(p.split(' ').map(funct"
    "ion(x){return c.getPropertyValue(x)}).join('|')))};q('<p class=a>','display color width padding-left font-variant-nume"
    "ric');q('<figure class=f>','display margin-left margin-top');q('<p class=\"r r2\">','color');q('<p class=c>','width');"
    "q('<p class=\"l l2\">','margin-left margin-right');q('<p class=d>','height');q('<p class=k>','color');q('<p class=w>',"
    "'color');q('<p class=z>','width');q('<b style=\"font-weight:var(--n,revert)\">','font-weight');q('<p style=\"display:v"
    "ar(--n,revert-layer)\" class=a>','display');q('<p style=\"margin:var(--n,revert)\">','margin-top margin-left');q('<div"
    " style=\"display:var(--n,revert)\">','display');q('<span style=\"display:var(--n,  revert-layer )\">','display');"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
