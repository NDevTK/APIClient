/* `scrollbar-color` (`scrollbarcolor`): css-scrollbars-1 §2 "Scrollbar Colors: the scrollbar-color property" as it is parsed,
 * specified, computed and inherited (p, i, r), animated (a, b) and supported (s). Chrome 159.0.8154.112's answers. One of
 * test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before
 * including it. */
#ifndef ENGINE_HOST_FIXTURE_SCROLLBARCOLOR_H
#define ENGINE_HOST_FIXTURE_SCROLLBARCOLOR_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SCROLLBARCOLOR[] =
    "<!doctype html><html><head><style>body{margin:0;font:10px/10px \"DejaVu Sans Mono\"}.s{width:100px;height:80px;overflo"
    "w:auto;color:green}p{margin:0;height:200px;width:150px}</style></head><body><div class=s id=s><p id=c></p></div>"
    "<script>"
    "var y=s.style,G=function(e){return getComputedStyle(e).scrollbarColor},o=[];['auto','red blue','red','red blue green',"
    "'auto red','currentcolor transparent','RED  #00F8','rgba(1,2,3,.5) hsl(120 100% 50%)','light-dark(red,blue) canvas','c"
    "olor-mix(in srgb,red,blue) lab(50% 20 30)','none','inherit','red,blue','rgb(from red g r b) oklch(.5 .1 20)','color-mi"
    "x(in srgb,currentcolor,blue) red','accentcolor inherit','thin','lch(50% 20% 30deg) color(xyz 50% 20% 30%)','oklab(50% "
    "20% -30%) lab(none 20% none / none)','lab(150% 20 30) lab(calc(20% + 30%) 20 30)'].forEach(function(v,i){y.scrollbarCo"
    "lor='';y.scrollbarColor=v;fetch('/api/sco/p'+i+'?v='+encodeURIComponent(y.scrollbarColor+'|'+G(s)+'|'+G(c)))});y.scrol"
    "lbarColor='currentcolor blue';c.style.color='red';fetch('/api/sco/i?v='+encodeURIComponent(G(c)));document.documentEle"
    "ment.style.scrollbarColor='red blue';y.scrollbarColor='';fetch('/api/sco/r?v='+encodeURIComponent(G(s)));y.scrollbarCo"
    "lor='initial';var a=s.animate([{scrollbarColor:'red blue'},{scrollbarColor:'blue lime'}],{duration:100,delay:-50,fill:"
    "'both'});a.pause();fetch('/api/sco/a?v='+encodeURIComponent(G(s)));a.cancel();a=s.animate([{scrollbarColor:'red blue'}"
    ",{scrollbarColor:'auto'}],{duration:100,delay:-30});a.pause();fetch('/api/sco/b?v='+encodeURIComponent(G(s)));a.cancel"
    "();fetch('/api/sco/s?v='+encodeURIComponent([CSS.supports('scrollbar-color','red blue'),CSS.supports('scrollbar-color'"
    ",'red')]))"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
