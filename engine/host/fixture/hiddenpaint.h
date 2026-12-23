/* The hidden boxes document: css-display-4 §6 "Invisibility: the visibility property". What each box of a hidden element lays:
   its background, border, outline, shadow, text and its decoration, replaced content, a control's theme, generated boxes, a
   visible descendant inside it, and the canvas of a hidden root or body. Each value is Chrome 159.0.8154.112's for this
   page's own bytes.
   - `marks`: pixels of the page's own last frame (`paintedFramePixel`), #00ff00 the page's canvas and #0000ff what stays
     visible. The points in its iframes are read first and the rest once it has removed them, since a frame that shows a
     child navigable is drawn anew for each point.
   - `computed`: `visibility` in a transition, which keeps a box visible to its end (web-animations-1 "Animation of visibility").
   - `hit`: what a point over a hidden box hits.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_HIDDENPAINT_H
#define ENGINE_HOST_FIXTURE_HIDDENPAINT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_HIDDENPAINT[] =
    "<!doctype html><html><head><style>"
    "html{background:#0f0}body{margin:0;font:20px/20px Arial}.r{position:absolute;width:200px;height:32px;overflow:clip}.t{marg"
    "in:0;font:30px/30px DejaVu Sans;color:blue}.b{width:20px;height:20px;background:blue}.v::before{content:'';float:left;widt"
    "h:20px;height:20px;background:blue;visibility:visible}.v::after{content:'';float:left;width:20px;height:20px;background:re"
    "d}"
    "</style></head><body>"
    "<div class=r style=\"left:0px;top:0px\"><div style=\"width:80px;height:30px;background:red;visibility:hidden\"></div></div><di"
    "v class=r style=\"left:200px;top:0px\"><div style=\"width:80px;height:30px;background:red;visibility:hidden\"><div style=\"widt"
    "h:20px;height:20px;background:blue;visibility:visible\"></div></div></div><div class=r style=\"left:400px;top:0px\"><div styl"
    "e=\"width:60px;height:10px;border:10px solid red;outline:4px solid red;box-shadow:12px 0 red;visibility:hidden\"></div></div"
    "><div class=r style=\"left:600px;top:0px\"><span style=\"background:red;border:5px solid red;visibility:hidden\">aaaaaaaa</spa"
    "n></div><div class=r style=\"left:0px;top:40px\"><span style=\"visibility:hidden;background:red\">aa<b style=\"visibility:visib"
    "le;display:inline-block;width:20px;height:20px;background:blue\"></b>aa</span></div><div class=r style=\"left:200px;top:40px"
    "\"><i style=\"display:inline-block;width:40px;height:20px;background:red;visibility:hidden\"><i style=\"display:inline-block;w"
    "idth:20px;height:20px;background:blue;visibility:visible\"></i></i></div><div class=r style=\"left:400px;top:40px\"><canvas w"
    "idth=40 height=20 class=c></canvas><canvas width=40 height=20 class=c style=\"visibility:hidden\"></canvas></div><div class="
    "r style=\"left:600px;top:40px\"><p class=t>&#9608;&#9608;<s style=\"visibility:hidden;text-decoration:none\">&#9608;&#9608;</s"
    "></p></div><div class=r style=\"left:0px;top:80px\"><p style=\"margin:0;height:30px;font:30px/26px DejaVu Sans;text-decoratio"
    "n:underline red\">aaa<s style=\"visibility:hidden;text-decoration:none\">aaaaaa</s></p></div><div class=r style=\"left:200px;t"
    "op:80px\"><table cellspacing=0 cellpadding=0 style=\"visibility:hidden;background:red\"><tr><td style=\"width:40px;height:20px"
    ";background:red\"><td style=\"width:40px;background:blue;visibility:visible\"></table></div><div class=r style=\"left:400px;to"
    "p:80px\"><div style=\"width:80px;height:30px;background:red;visibility:collapse\"></div></div><div class=r style=\"left:600px;"
    "top:80px\"><input type=checkbox checked style=\"margin:0;width:20px;height:20px;visibility:hidden\"><button style=\"visibility"
    ":hidden;width:60px;height:20px;background:red\">aa</button></div><div class=r style=\"left:0px;top:120px\"><div class=v style"
    "=\"visibility:hidden;height:30px\"></div></div><div class=r style=\"left:200px;top:120px\"><div style=\"opacity:.99;width:80px;"
    "height:30px;background:red;visibility:hidden\"></div></div><div class=r style=\"left:400px;top:120px\"><iframe srcdoc=\"<style"
    ">html{background:#0f0}body{margin:0}</style><svg width=80 height=30 style='display:block;background:red;visibility:hidden'"
    "><path d='M0 0h20v20h-20z' fill=red /><path d='M40 0h20v20h-20z' fill=blue visibility=visible /></svg>\" style=\"display:blo"
    "ck;border:0;width:80px;height:30px\"></iframe></div><div class=r style=\"left:600px;top:120px\"><div style=\"width:80px;height"
    ":30px;overflow:hidden;background:red;visibility:hidden\"><p style=\"margin:0;visibility:visible;width:40px;height:300px;back"
    "ground:blue\"></p></div></div><div class=r style=\"left:0px;top:160px\"><div style=\"display:grid;place-items:center;width:80p"
    "x;height:30px;background:red;position:absolute;visibility:hidden\"></div></div><div class=r style=\"left:200px;top:160px\"><u"
    "l style=\"margin:0;padding:0 0 0 30px;font:20px/30px Arial;color:red;visibility:hidden\"><li>&#9608;<li style=\"visibility:vi"
    "sible;color:blue;position:absolute;top:0;left:30px;list-style:none;width:20px;height:20px;background:blue\"></ul></div><div"
    " class=r style=\"left:400px;top:160px\"><div style=\"visibility:hidden\"><div style=\"visibility:inherit;width:80px;height:30px"
    ";background:red\"></div></div></div><div class=r style=\"left:600px;top:160px\"><iframe srcdoc=\"<html style='visibility:hidde"
    "n;background:red'>\" style=\"display:block;border:0;width:40px;height:30px\"></iframe></div><div class=r style=\"left:0px;top:"
    "200px\"><iframe srcdoc=\"<body style='visibility:hidden;background:red'>\" style=\"display:block;border:0;width:40px;height:30"
    "px\"></iframe></div><div class=r style=\"left:200px;top:200px\"><iframe srcdoc=\"<body style='background:red'>\" style=\"display"
    ":block;border:0;width:40px;height:30px;visibility:hidden\"></iframe></div><div class=r style=\"left:400px;top:200px\"><div cl"
    "ass=\"b k\" style=\"transition:visibility 100s\"></div></div><div class=r style=\"left:600px;top:200px\"><div class=\"b k\" style="
    "\"transition:visibility 0s 100s,opacity 1s\"></div></div><div class=r style=\"left:0px;top:240px\"><div class=\"b h\" style=\"tra"
    "nsition:visibility 100s;visibility:hidden\"></div></div><div class=r style=\"left:200px;top:240px\"><div class=\"b h\" style=\"t"
    "ransition:visibility 0s 100s;visibility:hidden\"></div></div><div class=r style=\"left:400px;top:240px\"><div class=\"b k\"></d"
    "iv></div><div class=r style=\"left:600px;top:240px\"><div class=b id=u></div><div id=o style=\"position:absolute;inset:0;back"
    "ground:red;visibility:hidden\"></div></div><div class=r style=\"left:0px;top:280px\"><div style=\"visibility:hidden\" id=q><div"
    " id=w style=\"visibility:visible\" class=b></div><div id=z class=b></div></div></div>"
    "<script>"
    "[].forEach.call(document.querySelectorAll('.c'),function(c){var g=c.getContext('2d');g.fillStyle='blue';g.fillRect(0,0,40,"
    "20)});var D=document,A=function(c,v){[].forEach.call(D.querySelectorAll(c),function(e){getComputedStyle(e).visibility;e.st"
    "yle.visibility=v})};A('.k','hidden');A('.h','visible');fetch('/api/visp/computed?v='+encodeURIComponent([].map.call(D.quer"
    "ySelectorAll('.k,.h'),function(e){return getComputedStyle(e).visibility}).join('|')));fetch('/api/visp/hit?v='+encodeURICo"
    "mponent([[610,250],[10,290],[10,305],[610,290]].map(function(p){var e=D.elementFromPoint(p[0],p[1]);return e.id||e.classNa"
    "me||e.tagName}).join('|')));var P=[[[40,15]],[[210,10],[260,15]],[[405,15],[440,5],[488,15]],[[603,10],[630,10]],[[5,50],["
    "27,50]],[[210,50],[230,50]],[[420,50],[460,50]],[[610,60],[670,60]],[[10,105],[60,105]],[[220,90],[260,90]],[[440,95]],[[6"
    "02,90],[650,90]],[[10,130],[30,130]],[[240,135]],[[410,130],[450,130],[475,145]],[[620,135],[660,135]],[[40,175]],[[240,17"
    "0],[233,175]],[[440,175]],[[620,175]],[[20,215]],[[220,215]],[[410,210]],[[610,210]],[[10,250]],[[210,250]],[[410,250]],[["
    "610,250]],[[10,290],[10,305]]],F=[14, 19, 20, 21],G=[],at=function(k){P.forEach(function(r,i){if(F.indexOf(i)>=0==k)G[i]=r"
    ".map(function(p){return paintedFramePixel(p[0],p[1])}).join(' ')})},N=function(f){requestAnimationFrame(function(){setTime"
    "out(f,0)})};onload=function(){N(function(){at(true);[].forEach.call(D.querySelectorAll('iframe'),function(e){e.remove()});"
    "N(function(){at(false);fetch('/api/visp/marks?v='+encodeURIComponent(G.join('|')))})})}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
