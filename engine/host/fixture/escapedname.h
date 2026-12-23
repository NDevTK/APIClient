/* Custom properties whose names hold characters an identifier has to escape: read by var(), and written back by CSSOM §6.7.2
   "Serializing CSS Values"' serialization as a text that parses to the same names. Chrome 159.0.8154.112's values.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ESCAPEDNAME_H
#define ENGINE_HOST_FIXTURE_ESCAPEDNAME_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ESCAPEDNAME[] =
    "<!doctype html><html><head><style>:root{--a\\/b:1px;--\\31 x:2px;--w-1\\.5:3px}#a{width:var(--a\\/b);height:var(--\\31"
    " x);margin-left:var(--w-1\\.5)}.md\\:w-1\\/2{--tw-1\\/2:33px;--md\\:x:44px;width:var(--tw-1\\/2);height:var(--md\\:x)}"
    ".\\32 xl{--\\32 xl:55px;width:var(--\\32 xl)}</style></head><body><div id=a style=\"--q\\/r:5px;top:var(--q\\/r);posit"
    "ion:absolute\"></div><p id=b class=\"md:w-1/2\"></p><p id=c class=2xl></p>"
    "<script>"
    "var n=0,k=getComputedStyle(a);function L(){fetch('/api/esn/'+(n++)+'?v='+encodeURIComponent([].join.call(arguments,'|'"
    ")))}L(k.width,k.height,k.marginLeft,k.top);L(document.styleSheets[0].cssRules[0].cssText);L(a.style.cssText,a.style[0]"
    ",a.style.getPropertyValue('--q/r'),k.getPropertyValue('--a/b'));a.style.setProperty('--z/y','7px');L(a.style.cssText,a"
    ".getAttribute('style'));a.style.left='var(--z\\\\/y)';L(k.left);L(document.styleSheets[0].cssRules[0].style[1]);k=getC"
    "omputedStyle(b);L(k.width,k.height,k.getPropertyValue('--tw-1/2'),k.getPropertyValue('--md:x'),getComputedStyle(c).wid"
    "th);var r=document.styleSheets[0].cssRules;L(r[2].cssText,r[3].selectorText,r[3].style.cssText);b.style.setProperty('-"
    "-a:b.c d','1px');L(b.getAttribute('style'),b.style[0]);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
