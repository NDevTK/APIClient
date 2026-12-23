/* The family variable document: `font-family` and `font` taken from a custom property (css-variables-1 §3 over css-fonts-4 §2.1).
   Each value is Chrome 159.0.8154.112's for this page's own bytes.
   - `family`: the computed family, size and line height of a list, one name, a name that needs quotes, a list written around the
     var(), the `font` shorthand, a fallback, and a value that is no family.
   - `text`: how a declared family reads back, by its spelling, and what CSS.supports() answers for a var().
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FAMILYVAR_H
#define ENGINE_HOST_FIXTURE_FAMILYVAR_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FAMILYVAR[] =
    "<!doctype html><html><head><style>:root{--a:Arial,'Segoe UI',sans-serif;--b:Arial;--e:-apple-system;--n:16px}"
    "#f1{font-family:var(--a)}#f2{font-family:var(--b)}#f3{font-family:var(--e)}#f4{font-family:x y,var(--b)}#f5{font:var(--n)/1.5 "
    "var(--a)}#f6{font-family:var(--no,serif)}#f7{font-family:var(--n)}#f8{font-family:var(--w)}div{font-family:Arial}</style></head><body>"
    "<p id=f1></p><p id=f2></p><p id=f3></p><p id=f4></p><p id=f5></p><p id=f6></p><p id=f7></p><div><p id=f8></p></div><script>var D=document;"
    "fetch('/api/famvar/family?v='+encodeURIComponent(['f1','f2','f3','f4','f5','f6','f7','f8'].map(function(k){var c=getComputedStyle("
    "D.getElementById(k));return c.fontFamily+' '+c.fontSize+' '+c.lineHeight}).join('|')));var d=D.getElementById('f1');"
    "fetch('/api/famvar/text?v='+encodeURIComponent([\"'Segoe UI'\",'Segoe UI',\"'Arial'\",\"'sans-serif'\",\"'a  b'\",'a   b','system-ui',"
    "\"'inherit'\",'Sans-Serif, x','var(--b)','A,var( --b , c)','var(--b','var(b)','var()','var(--b c)','var(--b,)'].map(function(v){d.style.fontFamily='';d.style.fontFamily=v;"
    "return d.style.fontFamily}).join('|')+CSS.supports('font-family','var(--q)')))</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
