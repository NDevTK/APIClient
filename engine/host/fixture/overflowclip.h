/* The overflow clip document: css-overflow-3 §3.1 "Managing Overflow: the overflow-x, overflow-y, and overflow
   properties"' clip in the hit test and in the painted frame. Nested clips; an absolutely positioned box and a fixed
   one whose containing block is above the clipping box, which escape it, beside a relatively positioned one, which does
   not; an absolutely positioned box the clipping box contains; `overflow: clip` on one axis; an inline-block; a clip at
   the padding edge under a border; and a scrolled box. The hits and the pixels are Chrome 159.0.8154.112's for this
   page's body, over this document's green canvas. The fork paragraph runs first: the storage read is unknown, so one world clips #w and the other does not,
   and each reports whether a point over the overflow hits the child.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_OVERFLOWCLIP_H
#define ENGINE_HOST_FIXTURE_OVERFLOWCLIP_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_OVERFLOWCLIP[] =
    "<!doctype html><html><head><style>body{margin:0}div,span{font-size:0;line-height:0}.p{position:absolute}.h{o"
    "verflow:hidden}</style></head><body><div id=a class=\"p h\" style=\"left:10px;top:10px;width:60px;height:60p"
    "x\"><div id=a1 style=\"width:120px;height:20px;background:#ff0000\"></div><div id=b style=\"width:40px;heigh"
    "t:20px;margin-top:30px;overflow:hidden\"><div id=b1 style=\"width:200px;height:200px;background:#0000ff\"></"
    "div></div></div><div class=p style=\"left:150px;top:10px\"><div class=h style=\"width:40px;height:40px;backg"
    "round:#cccccc\"><div id=e class=p style=\"left:20px;top:10px;width:50px;height:10px;background:#00ff00\"></d"
    "iv><div id=f style=\"position:fixed;left:180px;top:60px;width:20px;height:20px;background:#ff00ff\"></div><d"
    "iv id=g style=\"position:relative;left:30px;top:30px;width:40px;height:40px;background:#ffff00\"></div></div"
    "></div><div class=\"p h\" style=\"left:250px;top:10px;width:40px;height:40px\"><div id=k class=p style=\"lef"
    "t:20px;top:10px;width:50px;height:10px;background:#00ffff\"></div></div><div class=p style=\"left:350px;top:"
    "10px;width:40px;height:40px;overflow-x:clip;overflow-y:visible\"><div id=x style=\"width:80px;height:80px;ba"
    "ckground:#ff8000\"></div></div><div class=p style=\"left:450px;top:10px;width:200px;height:60px\"><span id=i"
    " class=h style=\"display:inline-block;width:40px;height:40px;background:#cccccc\"><span id=i1 style=\"displa"
    "y:block;width:80px;height:20px;background:#008000\"></span></span></div><div id=m class=\"p h\" style=\"left"
    ":550px;top:10px;width:40px;height:40px;border:5px solid #000000\"><div id=m1 style=\"margin:-5px;width:80px;"
    "height:80px;background:#800080\"></div></div><div id=s class=p style=\"left:650px;top:10px;width:40px;height"
    ":40px;overflow:hidden\"><div id=s1 style=\"height:40px;background:#808000\"></div><div id=s2 style=\"height:"
    "80px;width:400px;background:#008080\"></div></div><div id=w class=p style=\"left:750px;top:10px;width:40px;h"
    "eight:40px\"><div id=w1 style=\"width:80px;height:20px;background:#c00000\"></div></div><script>var w=docume"
    "nt.getElementById('w');if(localStorage.getItem('oc')==='h')w.style.overflow='hidden';fetch('/api/oclipfork?r"
    "='+(w.style.overflow||'v')+'.'+(document.elementFromPoint(795,15)===document.getElementById('w1')?'over':'cu"
    "t'));document.getElementById('s').scrollTop=30;var q=[[15,15],[75,15],[15,65],[55,65],[69,29],[70,29],[175,2"
    "5],[210,25],[185,65],[185,45],[195,55],[255,25],[275,25],[295,25],[355,75],[395,15],[389,15],[455,15],[495,1"
    "5],[560,20],[592,20],[655,15],[655,25],[695,25]],hit=q.map(function(p){var e=document.elementFromPoint(p[0],"
    "p[1]);return e.id||e.nodeName}).join();fetch('/api/ocliphit?h='+(hit==='a1,HTML,b1,a,a1,HTML,e,e,f,g,HTML,DI"
    "V,k,HTML,x,HTML,x,i1,DIV,m1,m1,s1,s2,HTML'?'OK':'BAD:'+encodeURIComponent(hit)));requestAnimationFrame(funct"
    "ion(){setTimeout(function(){fetch('/api/oclippaint?'+q.concat([[552,12],[597,20]]).map(function(p,i){return'"
    "p'+i+'='+paintedFramePixel(p[0],p[1])}).join('&'))},0)});</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
