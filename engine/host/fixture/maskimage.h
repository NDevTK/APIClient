/* The mask document: css-masking-1 §7 "Positioned Masks". Each value is Chrome 159.0.8154.112's for this page's own bytes.
   - `marks`: pixels of the page's own last frame (`paintedFramePixel`) for boxes masked by gradients and bitmaps: their size,
     place, repeat, boxes, layers and operators, luminance, a descendant outside its box, an image that failed to load, opacity
     beside a mask, and the boxes of an image, an inline block and a pseudo-element. Four bits of each component, 0f0 the page's canvas.
   - `values`: the grammar and computed value of each longhand and of `mask`, and of the terms `background` shares with it.
   - `parts`: a longhand declared after its shorthand, the prefixed attribute and the initial values.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_MASKIMAGE_H
#define ENGINE_HOST_FIXTURE_MASKIMAGE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_MASKIMAGE[] =
    "<!doctype html><html><head><style>"
    "html{background:#0f0}body{margin:0;font:20px/20px Arial}.r{position:absolute;width:200px;height:44px;overflow:clip}.m{widt"
    "h:40px;height:40px;background:blue}:root{--h:url(data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAoAAAAKCAYAAACNMs+9AAAAFUl"
    "EQVR42mNgYGD4jwVjBaMK6agQAI1OMc9Btf2fAAAAAElFTkSuQmCC);--l:url(data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAoAAAAKCAYAA"
    "ACNMs+9AAAAFUlEQVR42mP4jwUwMDBg4lGF9FUIAALa+Qe1prkLAAAAAElFTkSuQmCC);--g:linear-gradient(90deg,#000 50%,transparent 0)}.v:"
    ":before{content:'';display:block;width:40px;height:40px;background:blue;mask:var(--h) 0 0/100% 100%}"
    "</style></head><body>"
    "<div class=r style=\"left:0px;top:0px\"><div class=m style=\"mask-image:var(--g)\"></div></div><div class=r style=\"left:200px;"
    "top:0px\"><div class=m style=\"-webkit-mask-image:var(--h);-webkit-mask-size:100% 100%\"></div></div><div class=r style=\"left"
    ":400px;top:0px\"><div class=m style=\"mask:var(--h) no-repeat\"></div></div><div class=r style=\"left:600px;top:0px\"><div clas"
    "s=m style=\"mask:var(--h)\"></div></div><div class=r style=\"left:800px;top:0px\"><div class=m style=\"mask:var(--h) center/20p"
    "x 20px no-repeat\"></div></div><div class=r style=\"left:1000px;top:0px\"><div class=m style=\"mask:var(--h) right bottom/cont"
    "ain no-repeat\"></div></div><div class=r style=\"left:0px;top:48px\"><div class=m style=\"box-sizing:border-box;border:10px so"
    "lid blue;mask:linear-gradient(#000,#000) content-box\"></div></div><div class=r style=\"left:200px;top:48px\"><div class=m st"
    "yle=\"box-sizing:border-box;border:10px solid blue;mask:linear-gradient(#000 0 0) content-box exclude,linear-gradient(#000 "
    "0 0)\"></div></div><div class=r style=\"left:400px;top:48px\"><div class=m style=\"box-sizing:border-box;border:10px solid blu"
    "e;-webkit-mask:linear-gradient(#000 0 0) content-box,linear-gradient(#000 0 0);-webkit-mask-composite:xor\"></div></div><di"
    "v class=r style=\"left:600px;top:48px\"><div class=m style=\"mask:var(--g),linear-gradient(#000 50%,transparent 0);mask-compo"
    "site:intersect\"></div></div><div class=r style=\"left:800px;top:48px\"><div class=m style=\"mask:var(--g),linear-gradient(#00"
    "0 50%,transparent 0);mask-composite:subtract\"></div></div><div class=r style=\"left:1000px;top:48px\"><div class=m style=\"ma"
    "sk:var(--g),linear-gradient(#000 50%,transparent 0)\"></div></div><div class=r style=\"left:0px;top:96px\"><div class=m style"
    "=\"mask:var(--l) 0 0/100% 100% luminance\"></div></div><div class=r style=\"left:200px;top:96px\"><div class=m style=\"mask:var"
    "(--l) 0 0/100% 100%\"></div></div><div class=r style=\"left:400px;top:96px\"><div class=m style=\"mask-image:linear-gradient(r"
    "gba(0,0,0,.5),rgba(0,0,0,.5))\"></div></div><div class=r style=\"left:600px;top:96px\"><div class=m style=\"mask-image:linear-"
    "gradient(red,red);mask-mode:luminance\"></div></div><div class=r style=\"left:800px;top:96px\"><div class=m style=\"mask-image"
    ":var(--g)\"><div style=\"width:80px;height:20px;background:red;position:relative;left:-5px\"></div></div></div><div class=r s"
    "tyle=\"left:1000px;top:96px\"><div class=m style=\"mask-image:none,none\"></div></div><div class=r style=\"left:0px;top:144px\">"
    "<div class=m style=\"mask-image:none,var(--g)\"></div></div><div class=r style=\"left:200px;top:144px\"><div class=m style=\"ma"
    "sk-image:url(data:,)\"></div></div><div class=r style=\"left:400px;top:144px\"><div class=m style=\"mask-image:var(--g);opacit"
    "y:.2\"></div></div><div class=r style=\"left:600px;top:144px\"><div class=m style=\"mask-image:var(--g);mask-clip:no-clip\"><di"
    "v style=\"width:80px;height:20px;background:red\"></div></div></div><div class=r style=\"left:800px;top:144px\"><div class=m s"
    "tyle=\"mask-image:var(--g);mask-repeat:no-repeat;mask-clip:no-clip\"><div style=\"width:80px;height:20px;background:red\"></di"
    "v></div></div><div class=r style=\"left:1000px;top:144px\"><i style=\"display:inline-block;width:40px;height:40px;background:"
    "blue;mask-image:var(--g)\"></i></div><div class=r style=\"left:0px;top:192px\"><img src=\"data:image/png;base64,iVBORw0KGgoAAA"
    "ANSUhEUgAAAAoAAAAKCAYAAACNMs+9AAAAFUlEQVR42mP4jwUwMDBg4lGF9FUIAALa+Qe1prkLAAAAAElFTkSuQmCC\" style=\"width:40px;height:40px;"
    "mask-image:linear-gradient(#000 50%,transparent 0)\"></div><div class=r style=\"left:200px;top:192px\"><p class=v style=\"marg"
    "in:0\"></p></div><div class=r style=\"left:400px;top:192px\"><div class=m style=\"mask-image:var(--g);visibility:hidden\"><div "
    "style=\"visibility:visible;width:40px;height:10px;background:red\"></div></div></div><div class=r style=\"left:600px;top:192p"
    "x\"><div class=m style=\"width:43px;mask:var(--h) 0 0/10px 10px space\"></div></div>"
    "<script>"
    "var D=document,P=[[[10,20],[30,20]],[[210,20],[230,20]],[[402,5],[407,5],[402,15],[430,30]],[[602,5],[607,5],[622,35],[627"
    ",35]],[[805,20],[815,20],[825,20]],[[1005,20],[1035,20]],[[5,53],[20,68]],[[205,53],[220,68]],[[405,53],[420,68]],[[610,58"
    "],[630,58],[610,78],[630,78]],[[810,58],[830,58],[810,78],[830,78]],[[1010,58],[1030,58],[1010,78],[1030,78]],[[10,116],[3"
    "0,116]],[[210,116],[230,116]],[[410,116]],[[610,116]],[[810,106],[830,106],[860,106],[810,126]],[[1010,116]],[[10,164],[30"
    ",164]],[[210,164]],[[410,164],[430,164]],[[610,154],[630,154],[650,154],[670,154]],[[810,154],[830,154],[850,154]],[[1010,"
    "164],[1030,164]],[[5,202],[30,202],[10,222]],[[210,212],[230,212]],[[410,197],[410,212],[430,197]],[[602,197],[607,197],[6"
    "12,197],[624,197]]],V=[[\"mask-image\",\"none,url(https://x.test/a)\"],[\"mask-position\",\"0\"],[\"mask-position\",\"right 3px botto"
    "m 4px\"],[\"mask-size\",\"10px\"],[\"mask-size\",\"auto auto\"],[\"mask-size\",\"-1px\"],[\"mask-repeat\",\"repeat no-repeat\"],[\"mask-repe"
    "at\",\"space space\"],[\"mask-origin\",\"no-clip\"],[\"mask-clip\",\"no-clip\"],[\"mask-composite\",\"add,exclude\"],[\"mask-mode\",\"lumina"
    "nce\"],[\"-webkit-mask-composite\",\"source-in\"],[\"-webkit-mask-composite\",\"xor\"],[\"-webkit-mask-clip\",\"content\"],[\"-webkit-ma"
    "sk-image\",\"linear-gradient(red, blue)\"],[\"mask\",\"none\"],[\"mask\",\"url(https://x.test/a) center/cover\"],[\"mask\",\"url(https:/"
    "/x.test/a) content-box no-clip\"],[\"mask\",\"url(https://x.test/a) border-box\"],[\"mask\",\"url(https://x.test/a) alpha intersec"
    "t,url(https://x.test/b)\"],[\"mask\",\"url(https://x.test/a) 0 0/10px 10px repeat-x border-box luminance add\"],[\"mask\",\"red\"],"
    "[\"mask\",\"url(https://x.test/a) view-box\"],[\"mask\",\"no-repeat\"],[\"mask\",\"inherit\"],[\"-webkit-mask\",\"url(https://x.test/a) c"
    "enter/20px no-repeat\"],[\"background-size\",\"auto\"],[\"background-size\",\"10px\"],[\"background-repeat\",\"no-repeat repeat\"]],U='"
    "/api/msk/',O=[],R=D.body,e=D.createElement('p'),i=D.createElement('div'),j,k,c,t;i.hidden=true;R.appendChild(i);i.appendCh"
    "ild(e);for(i=0;i<V.length;i++){e.style.cssText='';e.style.setProperty(V[i][0],V[i][1]);c=getComputedStyle(e).getPropertyVa"
    "lue(V[i][0]);O.push(e.style.cssText+'#'+c)}fetch(U+'values?v='+encodeURIComponent(O.join('|')));e.style.cssText='mask:url("
    "a);mask-size:3px';t=[e.style.cssText,e.style.maskClip,e.style.webkitMask];O=[];k=['mask','mask-image','mask-clip','mask-mo"
    "de'];for(i=0;i<4;i++)O.push(getComputedStyle(R).getPropertyValue(k[i]));t.push(O.join());fetch(U+'parts?v='+encodeURICompo"
    "nent(t.join('|')));onload=function(){requestAnimationFrame(function(){setTimeout(function(){var o=[],r;for(i=0;i<P.length;"
    "i++){r=[];for(j=0;j<P[i].length;j++){k=paintedFramePixel(P[i][j][0],P[i][j][1]);r.push(k[0]+k[2]+k[4])};o.push(r.join(' ')"
    ")}fetch(U+'marks?v='+encodeURIComponent(o.join('|')))},0)})}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
