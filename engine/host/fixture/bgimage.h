/* The document of css-backgrounds-3 §2's url() layers, their paint and their fetch (core/css/style_image.h). Boxes in one
   tile image of four colours: each repeat keyword, position, size, origin, clip and attachment, layers over one another, a
   radius, an image that does not decode, an empty url and a ::before; the painted frame is sampled at points where Chrome
   159.0.8154.112's screenshot is one colour for a pixel round. The addresses under /api/bgr are asked for where Chrome asks:
   not for an element that is not rendered, a declaration that lost, a ::after without content, or a value a script replaced
   before any style was read.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_BGIMAGE_H
#define ENGINE_HOST_FIXTURE_BGIMAGE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_BGIMAGE[] =
    "<!doctype html><html><head><style>:root{--t:url(data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAwAAAAICA"
    "IAAABChommAAAAHUlEQVR42mP4z8CAhhgWYCA6K8JU9v8OAxqisyIAOENrWaFldxgAAAAASUVORK5CYII=)}body{margin:0;backgr"
    "ound:#00ff00}.b{position:absolute;width:64px;height:44px;box-sizing:border-box}#ps::before{content:'';po"
    "sition:absolute;left:0;top:0;width:24px;height:16px;background:var(--t)}#rq div{height:1px}.lost{backgro"
    "und-image:url(/api/bgr/lost)}#rq p::after{content:none;background:url(/api/bgr/pseudo-none)}#ps::after{c"
    "ontent:'x';background:url(/api/bgr/pseudo)}</style></head><body><div id=rq style=\"position:absolute;top:"
    "600px\"><div style=\";background-image:url(/api/bgr/shown)\"></div><div style=\"position:absolute;top:9000px"
    ";background-image:url(/api/bgr/far)\"></div><div style=\"visibility:hidden;background-image:url(/api/bgr/h"
    "idden)\"></div><div style=\"opacity:0;background-image:url(/api/bgr/clear)\"></div><div style=\"display:cont"
    "ents;background-image:url(/api/bgr/contents)\"></div><div style=\"display:none;background-image:url(/api/b"
    "gr/none)\"></div><div style=\"display:none\"><div style=\"background-image:url(/api/bgr/child)\"></div></div>"
    "<div class=lost style=\"background-image:url(/api/bgr/won)\"></div><p id=late></p><p id=read></p></div><di"
    "v id=ps style=\"position:absolute;left:10px;top:200px\"></div><div class=b id=b0 style=\"left:10px;top:10px"
    ";background:var(--t)\"></div><div class=b id=b1 style=\"left:90px;top:10px;background:var(--t) 5px 3px\"></"
    "div><div class=b id=b2 style=\"left:170px;top:10px;background:var(--t) no-repeat center\"></div><div class"
    "=b id=b3 style=\"left:250px;top:10px;background:var(--t) repeat-x 0 100%\"></div><div class=b id=b4 style="
    "\"left:330px;top:10px;background:var(--t) repeat-y right\"></div><div class=b id=b5 style=\"left:410px;top:"
    "10px;background:var(--t) space\"></div><div class=b id=b6 style=\"left:490px;top:10px;background:var(--t) "
    "round\"></div><div class=b id=b7 style=\"left:570px;top:10px;background:var(--t) round no-repeat\"></div><d"
    "iv class=b id=b8 style=\"left:650px;top:10px;background:var(--t) no-repeat 0 0/cover\"></div><div class=b "
    "id=b9 style=\"left:10px;top:70px;background:var(--t) no-repeat 50% 50%/contain\"></div><div class=b id=b10"
    " style=\"left:90px;top:70px;background:var(--t) 0 0/30px auto\"></div><div class=b id=b11 style=\"left:170p"
    "x;top:70px;background:var(--t) 0 0/auto 50%\"></div><div class=b id=b12 style=\"left:250px;top:70px;backgr"
    "ound:var(--t) no-repeat right 5px bottom 3px/24px 16px\"></div><div class=b id=b13 style=\"left:330px;top:"
    "70px;background:var(--t) no-repeat 0 0,linear-gradient(#0ff,#0ff) no-repeat 20px 0/10px 10px,var(--t) no"
    "-repeat 100% 100%/24px 16px,#ccc\"></div><div class=b id=b14 style=\"left:410px;top:70px;background:var(--"
    "t) fixed\"></div><div class=b id=b15 style=\"left:490px;top:70px;background:#ccc var(--t) no-repeat 0 0/0 "
    "0\"></div><div class=b id=b16 style=\"left:570px;top:70px;background:var(--t) space/28px 20px\"></div><div "
    "class=b id=b17 style=\"left:650px;top:70px;background:url(data:image/png;base64,AAAA),#0a0a0a\"></div><div"
    " class=b id=b18 style=\"left:10px;top:130px;background:var(--t) 0 0/50% 50%\"></div><div class=b id=b19 st"
    "yle=\"left:90px;top:130px;background:url(),var(--t)\"></div><div class=b id=b20 style=\"left:170px;top:130p"
    "x;background:var(--t) round auto/14px auto\"></div><div class=b id=b21 style=\"left:250px;top:130px;paddin"
    "g:6px;border:3px solid #888;background:var(--t);background-origin:content-box;background-clip:padding-bo"
    "x\"></div><div class=b id=b22 style=\"left:330px;top:130px;border-radius:20px;background:var(--t) 0 0/12px"
    " 8px\"></div><div class=b id=b23 style=\"left:410px;top:130px;overflow:hidden;background:var(--t) local\"><"
    "div style=\"height:200px\"></div></div><div class=b id=b24 style=\"left:490px;top:130px;border:4px solid #8"
    "88;background:var(--t) border-box\"></div><div class=b id=b25 style=\"left:570px;top:130px;background:var("
    "--t);background-position:-3px -2px;box-shadow:inset 0 0 0 4px #000\"></div><script>document.getElementByI"
    "d('b23').scrollTop=5;var L=document.getElementById('late');L.style.backgroundImage='url(/api/bgr/overwri"
    "tten)';L.style.backgroundImage='url(/api/bgr/final)';var R=document.getElementById('read');R.style.backg"
    "roundImage='url(/api/bgr/flushed)';R.offsetWidth;R.style.backgroundImage='url(/api/bgr/after)';addEventL"
    "istener('load',function(){requestAnimationFrame(function(){setTimeout(function(){var P='146,42,0000ff 14"
    "6,18,0000ff 146,50,0000ff 146,18,0000ff 146,34,0000ff 146,14,ff0000 146,38,ff0000 146,50,0000ff 146,30,f"
    "f0000 146,26,0000ff|170,14,00ff00 170,42,00ff00 170,50,00ff00 170,18,00ff00 170,18,00ff00 226,38,00ff00 "
    "170,26,00ff00 170,38,00ff00 170,22,00ff00 226,22,00ff00 170,50,00ff00 170,18,00ff00|250,30,00ff00 250,18"
    ",00ff00 250,38,00ff00 250,38,00ff00 250,10,00ff00 250,14,00ff00 250,42,00ff00 250,38,00ff00 250,42,00ff0"
    "0 250,30,00ff00 250,18,00ff00 250,34,00ff00|330,10,00ff00 330,46,00ff00 330,34,00ff00 330,50,00ff00 330,"
    "34,00ff00 330,42,00ff00 330,14,00ff00 330,18,00ff00 330,30,00ff00 330,42,00ff00 330,26,00ff00 330,42,00f"
    "f00|466,42,0000ff 466,38,ff0000 466,30,ff0000|570,50,00ff00 570,50,00ff00 570,34,00ff00 570,38,00ff00 57"
    "0,34,00ff00 627,22,00ff00 570,46,00ff00 570,30,00ff00 570,34,00ff00 570,34,00ff00 570,26,00ff00 570,50,0"
    "0ff00|706,26,00a000 707,46,ffdc00 706,26,00a000 706,46,ffdc00 706,22,00a000 706,50,ffdc00 706,18,00a000 "
    "706,38,ffdc00|66,82,00a000 66,102,ffdc00 66,102,ffdc00 66,98,ffdc00 67,110,ffdc00 66,98,ffdc00 66,110,ff"
    "dc00 66,98,ffdc00 66,78,00a000 67,86,00a000 67,82,00a000 66,78,00a000|122,102,0000ff 146,87,ffdc00 146,1"
    "02,ffdc00 146,82,ffdc00 146,74,00a000 146,106,ffdc00 146,74,00a000 146,82,ffdc00|226,110,ffdc00 226,78,0"
    "0a000 226,110,ffdc00 226,110,ffdc00 226,106,ffdc00 226,86,ffdc00 226,106,ffdc00|250,82,00ff00 250,74,00f"
    "f00 250,94,00ff00 250,82,00ff00 250,106,00ff00 306,90,00ff00 307,70,00ff00 250,94,00ff00 250,94,00ff00 2"
    "50,70,00ff00 250,78,00ff00 250,94,00ff00|386,82,cccccc 386,110,ffdc00 386,102,00a000 386,94,cccccc 386,1"
    "02,00a000 386,86,cccccc|466,74,00a000 466,94,ffdc00 442,82,00a000 466,102,ffdc00 466,110,ffdc00 466,94,f"
    "fdc00 466,82,00a000|546,90,cccccc 547,90,cccccc 547,82,cccccc 522,98,cccccc 546,82,cccccc 547,102,cccccc"
    " 546,98,cccccc 546,90,cccccc 546,110,cccccc|570,110,00ff00 570,74,00ff00 570,78,00ff00 570,86,00ff00 570"
    ",102,00ff00 570,86,00ff00 570,70,00ff00 570,74,00ff00 570,106,00ff00 570,102,00ff00 570,74,00ff00 570,70"
    ",00ff00|706,106,0a0a0a 706,90,0a0a0a 706,110,0a0a0a 706,74,0a0a0a 706,110,0a0a0a 706,102,0a0a0a 682,74,0"
    "a0a0a 706,94,0a0a0a 706,110,0a0a0a 706,98,0a0a0a 706,94,0a0a0a 706,98,0a0a0a|66,154,00a000 66,138,00a000"
    " 66,134,00a000 66,134,00a000 66,158,00a000 66,134,00a000 66,170,ffdc00|170,166,00ff00 170,154,00ff00 170"
    ",158,00ff00 170,130,00ff00 170,146,00ff00 170,138,00ff00 170,170,00ff00 170,154,00ff00 170,162,00ff00 17"
    "0,134,00ff00 170,146,00ff00 170,138,00ff00|330,134,00ff00 330,134,00ff00 330,166,00ff00 330,170,00ff00 3"
    "30,170,00ff00 330,130,00ff00 386,130,00ff00 330,130,00ff00 330,134,00ff00 330,134,00ff00 330,166,00ff00 "
    "330,134,00ff00|466,158,00a000 466,154,ffdc00 466,150,00a000 466,134,00a000 466,170,ffdc00 466,166,00a000"
    " 466,166,00a000 467,154,ffdc00 466,154,ffdc00 466,162,ffdc00 466,134,00a000 466,158,00a000|42,200,00ff00"
    " 66,200,00ff00 66,200,00ff00 66,200,00ff00 42,200,00ff00 66,200,00ff00 66,200,00ff00 66,200,00ff00 66,20"
    "0,00ff00 66,200,00ff00 66,200,00ff00 66,200,00ff00'.split('|'),b=[];P.forEach(function(g,i){g.split(' ')"
    ".forEach(function(t){var v=t.split(','),c=paintedFramePixel(+v[0],+v[1]);if(c!==v[2])b.push(i+':'+v[0]+'"
    ",'+v[1]+':'+c+'=>'+v[2])})});fetch('/api/bgimage?v='+(b.length?'BAD'+b.length+':'+b.slice(0,20).join(';'"
    "):'OK'))},0)})})</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
