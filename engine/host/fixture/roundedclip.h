/* The rounded clip document: css-backgrounds-3 §4.3 "Corner Clipping" in the hit test and in the painted frame. A box
   that hides its overflow trims its content to its padding edge's curve, under a border too, and inside another such
   box; a canvas is trimmed to its content edge's curve; a box alone takes no hit outside its border edge's curve; an
   absolutely positioned box whose containing block is above the clipping box keeps its corners, as does the content of
   a box that clips one axis; and each corner has its own radius. The hits and the pixels are Chrome 159.0.8154.112's
   for this page's body, over this document's green canvas, the last pixel being the one-axis box's.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ROUNDEDCLIP_H
#define ENGINE_HOST_FIXTURE_ROUNDEDCLIP_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ROUNDEDCLIP[] =
    "<!doctype html><html><head><style>body{margin:0}div,canvas{display:block}.p{position:absolute}.h{overflow:hi"
    "dden}</style></head><body><div id=a class=\"p h\" style=\"left:10px;top:10px;width:60px;height:60px;border-r"
    "adius:30px\"><div id=a1 style=\"width:90px;height:90px;background:#0000ff\"></div></div><div id=b class=\"p "
    "h\" style=\"left:100px;top:10px;width:60px;height:60px;border:10px solid #000000;border-radius:30px\"><div i"
    "d=b1 style=\"width:90px;height:90px;background:#ff0000\"></div></div><div id=c class=\"p h\" style=\"left:20"
    "0px;top:10px;width:60px;height:60px;border-radius:20px\"><div id=d class=h style=\"margin:20px 0 0 20px;widt"
    "h:60px;height:60px;border-radius:20px 0 0 0\"><div id=d1 style=\"width:90px;height:90px;background:#008000\""
    "></div></div></div><div id=e class=p style=\"left:300px;top:10px;width:60px;height:60px;border-radius:30px;b"
    "ackground:#ffff00\"></div><canvas id=f class=p width=60 height=60 style=\"left:400px;top:10px;border-radius:"
    "50%\"></canvas><div class=p style=\"left:500px;top:10px;width:60px;height:60px;border-radius:30px;overflow-x"
    ":clip\"><div id=g style=\"width:60px;height:60px;background:#ff00ff\"></div></div><div class=p style=\"left:"
    "600px;top:10px\"><div class=h style=\"width:60px;height:60px;border-radius:30px\"><div id=k class=p style=\""
    "left:0;top:0;width:60px;height:60px;background:#00ffff\"></div></div></div><div id=m class=\"p h\" style=\"l"
    "eft:700px;top:10px;width:60px;height:60px;border-radius:30px 0 10px 0\"><div id=m1 style=\"width:90px;height"
    ":90px;background:#800080\"></div></div><script>var x=document.getElementById('f').getContext('2d'),im=new Im"
    "ageData(60,60),px=im.data;for(var k=0;k<px.length;k+=4){px[k]=255;px[k+1]=128;px[k+3]=255}x.putImageData(im,"
    "0,0);var q=[[40,40],[13,13],[22,22],[66,66],[40,11],[72,40],[102,12],[112,40],[113,23],[118,28],[130,30],[17"
    "4,40],[205,14],[222,32],[235,45],[257,67],[250,60],[303,13],[330,40],[404,14],[430,40],[457,67],[530,40],[60"
    "3,13],[703,13],[757,12],[758,68],[754,64]],hit=q.map(function(p){var e=document.elementFromPoint(p[0],p[1]);"
    "return e.id||e.nodeName}).join();fetch('/api/rcliphit?h='+(hit==='a1,HTML,a1,HTML,a1,HTML,HTML,b1,b,b1,b1,b,"
    "HTML,c,d1,HTML,d1,HTML,e,HTML,f,HTML,g,k,HTML,m1,HTML,m1'?'OK':'BAD:'+encodeURIComponent(hit)));requestAnima"
    "tionFrame(function(){setTimeout(function(){fetch('/api/rclippaint?'+q.concat([[503,13]]).map(function(p,i){r"
    "eturn'p'+i+'='+paintedFramePixel(p[0],p[1])}).join('&'))},0)});</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
