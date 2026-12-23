/* The filter document: filter-effects-1 §5 "Graphic filters: the filter property", filter-effects-2 §2 "Backdrop filters: the
   backdrop-filter property" and compositing-1 §3.4.1 "The mix-blend-mode property". Each value is Chrome 159.0.8154.112's for
   this page's own bytes.
   - `marks`: pixels of the page's own last frame (`paintedFramePixel`) for each filter function, two in either order, a filter
     under a clip and an opacity, a backdrop's curve, edges and root, each blend mode and what isolates it. Four bits of each
     component.
   - `text`: the specified and computed value of filter lists; CSS.supports().
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CSSFILTER_H
#define ENGINE_HOST_FIXTURE_CSSFILTER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CSSFILTER[] =
    "<!doctype html><html><head><style>"
    "html{background:#0f0}body{margin:0;font:20px/20px Arial}.r{position:absolute;width:200px;height:64px;overflow:clip;isolati"
    "on:isolate}.m{width:40px;height:40px;background:#3070c0}.a{position:absolute}.g{background:#3070c0;width:40px;height:40px;"
    "position:absolute;left:0;top:0}.w{background:#e08020;width:40px;height:40px;position:absolute;left:0;top:0}.p{background:l"
    "inear-gradient(90deg,#f00 0 20px,#00f 0 60px);width:60px;height:60px;position:absolute}"
    "</style></head><body>"
    "<div class=r style=\"left:0px;top:0px\"><div class=\"m\" style=\"filter:grayscale(1)\"></div></div><div class=r style=\"left:200p"
    "x;top:0px\"><div class=\"m\" style=\"filter:grayscale(.5)\"></div></div><div class=r style=\"left:400px;top:0px\"><div class=\"m\" "
    "style=\"filter:sepia(1)\"></div></div><div class=r style=\"left:600px;top:0px\"><div class=\"m\" style=\"filter:saturate(3)\"></di"
    "v></div><div class=r style=\"left:800px;top:0px\"><div class=\"m\" style=\"filter:hue-rotate(90deg)\"></div></div><div class=r s"
    "tyle=\"left:1000px;top:0px\"><div class=\"m\" style=\"filter:invert(1)\"></div></div><div class=r style=\"left:0px;top:70px\"><div"
    " class=\"m\" style=\"filter:invert(.25)\"></div></div><div class=r style=\"left:200px;top:70px\"><div class=\"m\" style=\"filter:op"
    "acity(.5)\"></div></div><div class=r style=\"left:400px;top:70px\"><div class=\"m\" style=\"filter:brightness(1.5)\"></div></div>"
    "<div class=r style=\"left:600px;top:70px\"><div class=\"m\" style=\"filter:contrast(.5)\"></div></div><div class=r style=\"left:8"
    "00px;top:70px\"><div class=\"m\" style=\"filter:contrast(2) brightness(.5)\"></div></div><div class=r style=\"left:1000px;top:70"
    "px\"><div class=\"m\" style=\"filter:brightness(.5) contrast(2)\"></div></div><div class=r style=\"left:0px;top:140px\"><div clas"
    "s=\"m\" style=\"margin:10px;filter:blur(4px)\"></div></div><div class=r style=\"left:200px;top:140px\"><div class=\"m\" style=\"mar"
    "gin:10px;filter:blur(1px)\"></div></div><div class=r style=\"left:400px;top:140px\"><div class=\"m\" style=\"filter:drop-shadow("
    "10px 10px red)\"></div></div><div class=r style=\"left:600px;top:140px\"><div class=\"m\" style=\"filter:drop-shadow(10px 0 4px "
    "#000)\"></div></div><div class=r style=\"left:800px;top:140px\"><div class=\"m\" style=\"color:#e08020;filter:drop-shadow(50px 0"
    ")\"></div></div><div class=r style=\"left:1000px;top:140px\"><div class=\"m\" style=\"filter:invert(1);opacity:.6\"></div></div><"
    "div class=r style=\"left:0px;top:210px\"><div class=\"m\" style=\"filter:drop-shadow(10px 0 red);clip-path:inset(0 0 20px)\"></d"
    "iv></div><div class=r style=\"left:200px;top:210px\"><div class=\"m\" style=\"filter:grayscale(1)\"><div class=a style=\"left:50p"
    "x;width:20px;height:20px;background:#e08020\"></div></div></div><div class=r style=\"left:400px;top:210px\"><div class=\"m\" st"
    "yle=\"position:relative;background:none;filter:drop-shadow(0 20px #000)\"><div class=a style=\"width:20px;height:10px;backgro"
    "und:#e08020\"></div></div></div><div class=r style=\"left:600px;top:210px\"><div class=p></div><div class=a style=\"left:0;top"
    ":0;width:60px;height:30px;backdrop-filter:invert(1)\"></div></div><div class=r style=\"left:800px;top:210px\"><div class=p></"
    "div><div class=a style=\"left:10px;top:10px;width:40px;height:40px;backdrop-filter:grayscale(1);background:rgba(255,255,255"
    ",.5);border-radius:20px\"></div></div><div class=r style=\"left:1000px;top:210px\"><div class=p></div><div class=a style=\"lef"
    "t:0;top:0;width:60px;height:60px;backdrop-filter:blur(6px)\"></div></div><div class=r style=\"left:0px;top:280px\"><div class"
    "=p></div><div class=a style=\"left:0;top:0;width:60px;height:60px;opacity:.5;backdrop-filter:invert(1)\"></div></div><div cl"
    "ass=r style=\"left:200px;top:280px\"><div class=p></div><div style=\"position:relative;opacity:.99\"><div class=a style=\"left:"
    "0;top:0;width:60px;height:60px;backdrop-filter:invert(1)\"></div></div></div><div class=r style=\"left:400px;top:280px\"><div"
    " class=p></div><div class=a style=\"visibility:hidden;left:0;top:0;width:60px;height:60px;backdrop-filter:invert(1)\"></div>"
    "</div><div class=r style=\"left:600px;top:280px\"><div class=g></div><div class=w style=\"mix-blend-mode:multiply\"></div></di"
    "v><div class=r style=\"left:800px;top:280px\"><div class=g></div><div class=w style=\"mix-blend-mode:screen\"></div></div><div"
    " class=r style=\"left:1000px;top:280px\"><div class=g></div><div class=w style=\"mix-blend-mode:overlay\"></div></div><div cla"
    "ss=r style=\"left:0px;top:350px\"><div class=g></div><div class=w style=\"mix-blend-mode:darken\"></div></div><div class=r sty"
    "le=\"left:200px;top:350px\"><div class=g></div><div class=w style=\"mix-blend-mode:lighten\"></div></div><div class=r style=\"l"
    "eft:400px;top:350px\"><div class=g></div><div class=w style=\"mix-blend-mode:color-dodge\"></div></div><div class=r style=\"le"
    "ft:600px;top:350px\"><div class=g></div><div class=w style=\"mix-blend-mode:color-burn\"></div></div><div class=r style=\"left"
    ":800px;top:350px\"><div class=g></div><div class=w style=\"mix-blend-mode:hard-light\"></div></div><div class=r style=\"left:1"
    "000px;top:350px\"><div class=g></div><div class=w style=\"mix-blend-mode:soft-light\"></div></div><div class=r style=\"left:0p"
    "x;top:420px\"><div class=g></div><div class=w style=\"mix-blend-mode:difference\"></div></div><div class=r style=\"left:200px;"
    "top:420px\"><div class=g></div><div class=w style=\"mix-blend-mode:exclusion\"></div></div><div class=r style=\"left:400px;top"
    ":420px\"><div class=g></div><div class=w style=\"mix-blend-mode:hue\"></div></div><div class=r style=\"left:600px;top:420px\"><"
    "div class=g></div><div class=w style=\"mix-blend-mode:saturation\"></div></div><div class=r style=\"left:800px;top:420px\"><di"
    "v class=g></div><div class=w style=\"mix-blend-mode:color\"></div></div><div class=r style=\"left:1000px;top:420px\"><div clas"
    "s=g></div><div class=w style=\"mix-blend-mode:luminosity\"></div></div><div class=r style=\"left:0px;top:490px\"><div class=g>"
    "</div><div class=w style=\"mix-blend-mode:plus-lighter\"></div></div><div class=r style=\"left:200px;top:490px\"><div class=g>"
    "</div><div style=\"isolation:isolate;position:relative\"><div class=w style=\"mix-blend-mode:multiply\"></div></div></div><div"
    " class=r style=\"left:400px;top:490px\"><div class=g></div><div style=\"position:relative\"><div class=w style=\"mix-blend-mode"
    ":multiply\"></div></div></div><div class=r style=\"left:600px;top:490px\"><div class=g></div><div class=w style=\"mix-blend-mo"
    "de:multiply;opacity:.5\"></div></div><div class=r style=\"left:800px;top:490px\"><div class=g></div><div class=w style=\"mix-b"
    "lend-mode:difference;filter:invert(1)\"></div></div><div class=w style=\"left:1210px;top:0;mix-blend-mode:difference\"></div>"
    "<script>"
    "var P=[[[20,20]],[[220,20]],[[420,20]],[[620,20]],[[820,20]],[[1020,20]],[[20,90]],[[220,90]],[[420,90]],[[620,90]],[[820,"
    "90]],[[1020,90]],[[30,170],[10,170],[6,170],[14,170],[0,140]],[[230,170],[209,170],[210,170],[205,170]],[[420,160],[445,18"
    "5],[405,185],[455,195]],[[620,160],[650,160],[645,160],[662,160]],[[820,160],[870,160]],[[1020,160]],[[20,220],[45,220],[2"
    "0,240]],[[220,230],[260,220]],[[410,215],[410,235],[430,235]],[[610,220],[640,220],[610,260],[640,260]],[[811,221],[816,24"
    "0],[840,240],[805,240]],[[1002,240],[1020,240],[1016,240],[1026,240],[1056,240]],[[10,310],[40,310]],[[210,310],[240,310]]"
    ",[[410,310]],[[620,300]],[[820,300]],[[1020,300]],[[20,370]],[[220,370]],[[420,370]],[[620,370]],[[820,370]],[[1020,370]],"
    "[[20,440]],[[220,440]],[[420,440]],[[620,440]],[[820,440]],[[1020,440]],[[20,510]],[[220,510]],[[420,510]],[[620,510]],[[8"
    "20,510]],[[1220,10]]],U='/api/ffx/',i,j,k,e=document.body.style,q=['none','blur()','drop-shadow(1px 1px)','drop-shadow(red"
    " 1px 1px 2px)','grayscale(50%) invert()','hue-rotate(.5turn)','opacity(150%)','blur(-1px)','bogus(1)'],o=[];for(i=0;i<q.le"
    "ngth;i++){e.filter='';e.filter=q[i];o.push(e.filter+'/'+getComputedStyle(document.body).filter)}e.filter='';o.push(CSS.sup"
    "ports('backdrop-filter','blur(2px)'),CSS.supports('-webkit-filter','none'),CSS.supports('mix-blend-mode','plus-lighter'),C"
    "SS.supports('mix-blend-mode','plus-darker'));fetch(U+'text?v='+encodeURIComponent(o.join('|')));onload=function(){requestA"
    "nimationFrame(function(){setTimeout(function(){var o=[],r;for(i=0;i<P.length;i++){r=[];for(j=0;j<P[i].length;j++){k=painte"
    "dFramePixel(P[i][j][0],P[i][j][1]);r.push(k[0]+k[2]+k[4])};o.push(r.join(' '))}fetch(U+'marks?v='+encodeURIComponent(o.joi"
    "n('|')))},0)})}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
