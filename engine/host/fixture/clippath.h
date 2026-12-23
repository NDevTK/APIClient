/* The clip-path document: css-masking-1 §5 "Clipping Paths" over css-shapes-1 §3.1's shapes, with Appendix A's `clip` beside it.
   Each value is Chrome 159.0.8154.112's for this page's own bytes.
   - `marks`: pixels of the page's own last frame (`paintedFramePixel`) for each shape, the reference boxes, a descendant outside
     its box, opacity, an image, and text hidden from the screen. Four bits of each component, 0f0 the page's canvas.
   - `hit`: elementFromPoint() inside and outside the shapes; `support`: CSS.supports().
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CLIPPATH_H
#define ENGINE_HOST_FIXTURE_CLIPPATH_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CLIPPATH[] =
    "<!doctype html><html><head><style>"
    "html{background:#0f0}body{margin:0;font:20px/20px Arial}.r{position:absolute;width:200px;height:44px;overflow:clip}.m{widt"
    "h:40px;height:40px;background:blue}.a{position:absolute}"
    "</style></head><body>"
    "<div class=r style=\"left:0px;top:0px\"><div class=\"m\" style=\"clip-path:inset(10px)\"></div></div><div class=r style=\"left:20"
    "0px;top:0px\"><div class=\"m\" style=\"clip-path:inset(50%)\"></div></div><div class=r style=\"left:400px;top:0px\"><div class=\"m"
    "\" style=\"clip-path:inset(0 0 50% round 20px)\"></div></div><div class=r style=\"left:600px;top:0px\"><div class=\"m\" style=\"cl"
    "ip-path:circle()\"></div></div><div class=r style=\"left:800px;top:0px\"><div class=\"m\" style=\"clip-path:circle(10px at 10px "
    "10px)\"></div></div><div class=r style=\"left:1000px;top:0px\"><div class=\"m\" style=\"clip-path:circle(farthest-side at 0 0)\">"
    "</div></div><div class=r style=\"left:0px;top:48px\"><div class=\"m\" style=\"clip-path:ellipse(20px 10px)\"></div></div><div cl"
    "ass=r style=\"left:200px;top:48px\"><div class=\"m\" style=\"clip-path:ellipse(closest-side 10px at 10px 20px)\"></div></div><di"
    "v class=r style=\"left:400px;top:48px\"><div class=\"m\" style=\"clip-path:polygon(0 0,100% 0,0 100%)\"></div></div><div class=r"
    " style=\"left:600px;top:48px\"><div class=\"m\" style=\"clip-path:polygon(evenodd,0 0,40px 0,40px 40px,0 40px,0 0,10px 10px,30p"
    "x 10px,30px 30px,10px 30px,10px 10px)\"></div></div><div class=r style=\"left:800px;top:48px\"><div class=\"m\" style=\"clip-pat"
    "h:path('M0 0h20v40h-20z')\"></div></div><div class=r style=\"left:1000px;top:48px\"><div class=\"m\" style=\"width:20px;height:2"
    "0px;padding:10px;clip-path:content-box\"></div></div><div class=r style=\"left:0px;top:96px\"><div class=\"m\" style=\"width:20p"
    "x;height:20px;padding:10px;clip-path:circle(50%) content-box\"></div></div><div class=r style=\"left:200px;top:96px\"><div cl"
    "ass=\"m\" style=\"clip-path:xywh(10px 10px 20px 20px)\"></div></div><div class=r style=\"left:400px;top:96px\"><div class=\"m\" st"
    "yle=\"clip-path:rect(auto 20px 30px 0)\"></div></div><div class=r style=\"left:600px;top:96px\"><div class=\"m\" style=\"clip-pat"
    "h:inset(0)\"><div class=a style=\"width:80px;height:20px;background:red\"></div></div></div><div class=r style=\"left:800px;to"
    "p:96px\"><div class=\"m\" style=\"clip-path:inset(0 20px 0 0);opacity:.2\"></div></div><div class=r style=\"left:1000px;top:96px"
    "\"><div class=\"m\" style=\"-webkit-clip-path:inset(20px 0 0)\"></div></div><div class=r style=\"left:0px;top:144px\"><div class="
    "\"m a\" style=\"clip:rect(0,20px,20px,0)\"></div></div><div class=r style=\"left:200px;top:144px\"><div class=\"m a\" style=\"width"
    ":1px;height:1px;overflow:hidden;clip:rect(0,0,0,0)\"><b style=\"background:red\">xxxx</b></div></div><div class=r style=\"left"
    ":400px;top:144px\"><img src=\"data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='40' height='40'%3E%3Crect "
    "width='40' height='40' fill='blue'/%3E%3C/svg%3E\" style=\"display:block;clip-path:circle(50%)\"></div><div class=r style=\"le"
    "ft:600px;top:144px\"><div class=\"m\" style=\"border-radius:20px;clip-path:border-box\"></div></div><div class=r style=\"left:80"
    "0px;top:144px\"><div class=\"m\" style=\"margin:10px 0 0 10px;clip-path:inset(0 0 20px 20px) margin-box\"></div></div><div clas"
    "s=r style=\"left:1000px;top:144px\"><div class=\"m\" style=\"position:relative;clip-path:inset(0 0 20px)\"><span style=\"color:tr"
    "ansparent;background:red\">ab</span></div></div>"
    "<script>"
    "var D=document,P=[[[5,20],[20,20],[35,20]],[[220,20],[205,5]],[[401,1],[420,10],[420,30]],[[602,2],[620,20],[620,2]],[[810"
    ",10],[801,1],[830,10]],[[1010,30],[1035,35]],[[4,68],[20,53],[20,68]],[[201,53],[215,68],[222,68]],[[405,53],[430,78],[430"
    ",53]],[[605,53],[620,68]],[[810,78],[830,78]],[[1005,53],[1020,68]],[[5,116],[20,116]],[[205,116],[220,116],[235,116]],[[4"
    "10,101],[410,131],[430,101]],[[610,106],[660,106],[610,126]],[[810,116],[830,116]],[[1010,106],[1010,126]],[[10,154],[30,1"
    "54],[10,174]],[[200,144],[210,154]],[[402,146],[420,164]],[[602,146],[620,164]],[[815,164],[835,164],[835,184]],[[1005,154"
    "],[1005,174]]],H=[[20,20],[5,20],[210,10],[602,2],[620,20],[230,78],[205,78],[620,68],[605,53],[660,106],[610,106],[210,15"
    "4],[230,154],[410,202],[402,202]],U='/api/cpa/',o=[],i,j,k;for(i=0;i<H.length;i++){k=D.elementFromPoint(H[i][0],H[i][1]);o"
    ".push(k.className||k.tagName)}fetch(U+'hit?v='+encodeURIComponent(o.join('|')));o=[CSS.supports('clip-path','circle()'),CS"
    "S.supports('(-webkit-clip-path:inset(1px))'),CSS.supports('clip-path','ellipse(1px)'),CSS.supports('clip-path','circle(clo"
    "sest-corner)')];fetch(U+'support?v='+encodeURIComponent(o.join()));onload=function(){requestAnimationFrame(function(){setT"
    "imeout(function(){var o=[],r;for(i=0;i<P.length;i++){r=[];for(j=0;j<P[i].length;j++){k=paintedFramePixel(P[i][j][0],P[i][j"
    "][1]);r.push(k[0]+k[2]+k[4])};o.push(r.join(' '))}fetch(U+'marks?v='+encodeURIComponent(o.join('|')))},0)})}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
