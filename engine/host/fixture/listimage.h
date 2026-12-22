/* The image markers document (css-lists-3 §3.3 Image Markers: the list-style-image property), by a 12 by 8 image and one
   that does not decode, whose item shows its `list-style-type`: how far the text starts after an inside marker, and the box
   the ink of an outside one fills from its item's border edge. Each value is Chrome 159.0.8154.112's for this page's own
   bytes.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_LISTIMAGE_H
#define ENGINE_HOST_FIXTURE_LISTIMAGE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_LISTIMAGE[] =
    "<!doctype html><html><style>:root{--t:url(data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAwAAAAICA"
    "IAAABChommAAAAHUlEQVR42mP4z8CAhhgWYCA6K8JU9v8OAxqisyIAOENrWaFldxgAAAAASUVORK5CYII=);--n:url(data:image/png;base64,AAAA)}"
    "body{margin:0;font:16px/20px Arial}ul{margin:0;position:absolute;width:200px;padding:0 40px;background:#fff}"
    "#a{left:0;top:0;list-style-image:var(--t)}#a li{height:44px}#b{left:400px;top:0;list-style-position:inside}</style><body>"
    "<ul id=a><li><li dir=rtl><li style='list-style-image:none'><li style='list-style:none'><li style='list-style:none var(--t)'>"
    "<li style='list-style-image:var(--n)'><li style='list-style:none var(--n)'><li style='visibility:hidden'></ul>"
    "<ul id=b><li style='list-style-image:var(--t)'>x<li style='list-style-image:var(--n)'>x"
    "<li style='list-style:inside none var(--n)'>x<li style='list-style:inside none var(--t)'>x"
    "<li dir=rtl style='list-style-image:var(--t)'>x</ul><script>"
    "function I(li){var t=li.firstChild,r=document.createRange();r.selectNodeContents(t);var a=r.getBoundingClientRect(),"
    "b=li.getBoundingClientRect();return Math.round((getComputedStyle(li).direction==='rtl'?b.right-a.right:a.left-b.left)*100)/100}"
    "addEventListener('load',function(){requestAnimationFrame(function(){setTimeout(function(){"
    "fetch('/api/limg/inside?v='+[].map.call(document.querySelectorAll('#b li'),I).join('_'));"
    "for(var o=[],i=0;i<8;i++){for(var e=[99,99,-99,-99],y=0;y<44;y++)for(var x=0;x<40;x++){"
    "var r=i===1,p=paintedFramePixel(r?240+x:x,i*44+y),d=r?x:x-40;if(p!=='ffffff'){e[0]=Math.min(e[0],d);e[1]=Math.min(e[1],y);"
    "e[2]=Math.max(e[2],d);e[3]=Math.max(e[3],y)}}o.push(e.join('.'))}fetch('/api/limg/outside?v='+o.join('_'))},0)})})"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
