/* The CSS clip document: css-masking-1 "Appendix A: The deprecated clip property", read through the grammar
   (CSS.supports, the inline specified value) and getComputedStyle on an absolutely positioned element and a
   static one, then its effect: getBoundingClientRect and the offset and client sizes ignore it, elementFromPoint
   sees only what is inside it for the clipped box, its in-flow child (painted inside the box's CSS 2.1 §E.2
   pseudo-context), its absolutely positioned child and its `position: fixed` child, and so does the painted
   frame. The expected string and the hit letters are
   Chrome for Testing 155.0.8059.84's for this page's own bytes, with fetch mocked, and the sampled pixels are
   that Chrome's screenshot of it.
   The geometry and hits are reported apart from the encoded grammar string, as OK or BAD, since layout values
   carry environment facts. The fork paragraph runs first, before any read that forks on the device pixel ratio
   (a border width snaps to device pixels), and branches on a storage read the page never stored, so the value is
   unknown and the branch forks exactly two worlds: one clips a box, one sets `auto`, and each reports W or A where
   its computed value is its own arm's, and BAD otherwise.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CSSCLIP_H
#define ENGINE_HOST_FIXTURE_CSSCLIP_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CSSCLIP[] =
    "<!doctype html><html><head></head><body style=\"margin:0\"><div id=a style=\"position:absolute;left:10px;top"
    ":20px;width:100px;height:50px;border:2px solid;padding:3px\"></div><div id=s style=\"width:10px\"></div><div"
    " id=p style=\"position:absolute;left:200px;top:0;width:60px;height:60px;background:#ff0000;clip:rect(10px,40"
    "px,40px,10px)\"><div id=c style=\"height:30px;background:#0000ff\"></div><div id=q style=\"position:absolute"
    ";left:0;top:30px;width:60px;height:30px;background:#ffff00\"></div><div id=f style=\"position:fixed;left:300"
    "px;top:0;width:20px;height:20px;background:#ff00ff\"></div></div><div id=k style=\"position:absolute;left:34"
    "0px;top:0;width:20px;height:20px\"></div><script>var k = document.getElementById('k'), kv = localStorage.get"
    "Item('clip'); if (kv === 'w') k.style.clip = 'rect(0px, 10px, 10px, 0px)'; else k.style.clip = 'auto'; var k"
    "r = getComputedStyle(k).clip; fetch('/api/cssclipfork?r=' + (kr === 'rect(0px, 10px, 10px, 0px)' ? 'W' : kr "
    "=== 'auto' ? 'A' : 'BAD')); var o = [], a = document.getElementById('a'), s = document.getElementById('s'); "
    "['auto', 'rect(1px, 2px, 3px, 4px)', 'rect(1px 2px 3px 4px)', 'rect(1px,2px,3px,4px)', 'rect(auto, auto, aut"
    "o, auto)', 'rect(auto 5px auto 6px)', 'rect(1px, 2px 3px, 4px)', 'rect(-1px, 2em, 0, 4pt)', 'rect(1px, 2px, "
    "3px)', 'rect(1%, 2px, 3px, 4px)', 'rect(calc(1px + 2px), 2px, 3px, 4px)', 'RECT(1PX, 2PX, 3PX, 4PX)', 'rect("
    " 1px , 2px , 3px , 4px )', 'inherit', 'rect(1, 2px, 3px, 4px)', 'inset(1px)', 'rect(0, 0, 0, 0)', 'rect(0px "
    "0 0 0)', 'rect(1px,, 2px, 3px)', 'rect(1px, 2px, 3px, 4px) auto', 'rect (1px, 2px, 3px, 4px)'].forEach(funct"
    "ion (v) { a.style.clip = ''; a.style.setProperty('clip', v); s.style.clip = ''; s.style.setProperty('clip', "
    "v); o.push(v + ';' + CSS.supports('clip', v) + ';' + a.style.clip + ';' + getComputedStyle(a).clip + ';' + g"
    "etComputedStyle(s).clip); }); a.style.clip = 'rect(5px, 40px, 30px, 10px)'; var r = a.getBoundingClientRect("
    "), g = []; g.push(r.left + ',' + r.top + ',' + r.width + 'x' + r.height + ',' + a.offsetWidth + 'x' + a.offs"
    "etHeight + ',' + a.clientWidth); g.push((document.elementFromPoint(30, 30) === a) + ',' + (document.elementF"
    "romPoint(70, 30) === a) + ',' + (document.elementFromPoint(30, 22) === a)); a.style.display = 'none'; var c "
    "= document.getElementById('c'), q = document.getElementById('q'), f = document.getElementById('f'), p = docu"
    "ment.getElementById('p'); function hit(x, y) { var e = document.elementFromPoint(x, y); return e === c ? 'c'"
    " : e === q ? 'q' : e === f ? 'f' : e === p ? 'p' : 'n'; } g.push(hit(205, 5) + hit(220, 20) + hit(220, 35) +"
    " hit(235, 45) + hit(250, 50) + hit(310, 10)); var cv = o.join('|'), gv = g.join('|'); fetch('/api/cssclip?v="
    "' + (cv === 'auto;true;auto;auto;auto|rect(1px, 2px, 3px, 4px);true;rect(1px, 2px, 3px, 4px);rect(1px, 2px, "
    "3px, 4px);rect(1px, 2px, 3px, 4px)|rect(1px 2px 3px 4px);true;rect(1px, 2px, 3px, 4px);rect(1px, 2px, 3px, 4"
    "px);rect(1px, 2px, 3px, 4px)|rect(1px,2px,3px,4px);true;rect(1px, 2px, 3px, 4px);rect(1px, 2px, 3px, 4px);re"
    "ct(1px, 2px, 3px, 4px)|rect(auto, auto, auto, auto);true;rect(auto, auto, auto, auto);rect(auto, auto, auto,"
    " auto);rect(auto, auto, auto, auto)|rect(auto 5px auto 6px);true;rect(auto, 5px, auto, 6px);rect(auto, 5px, "
    "auto, 6px);rect(auto, 5px, auto, 6px)|rect(1px, 2px 3px, 4px);false;;auto;auto|rect(-1px, 2em, 0, 4pt);true;"
    "rect(-1px, 2em, 0px, 4pt);rect(-1px, 32px, 0px, 5.33333px);rect(-1px, 32px, 0px, 5.33333px)|rect(1px, 2px, 3"
    "px);false;;auto;auto|rect(1%, 2px, 3px, 4px);false;;auto;auto|rect(calc(1px + 2px), 2px, 3px, 4px);true;rect"
    "(calc(3px), 2px, 3px, 4px);rect(3px, 2px, 3px, 4px);rect(3px, 2px, 3px, 4px)|RECT(1PX, 2PX, 3PX, 4PX);true;r"
    "ect(1px, 2px, 3px, 4px);rect(1px, 2px, 3px, 4px);rect(1px, 2px, 3px, 4px)|rect( 1px , 2px , 3px , 4px );true"
    ";rect(1px, 2px, 3px, 4px);rect(1px, 2px, 3px, 4px);rect(1px, 2px, 3px, 4px)|inherit;true;inherit;auto;auto|r"
    "ect(1, 2px, 3px, 4px);false;;auto;auto|inset(1px);false;;auto;auto|rect(0, 0, 0, 0);true;rect(0px, 0px, 0px,"
    " 0px);rect(0px, 0px, 0px, 0px);rect(0px, 0px, 0px, 0px)|rect(0px 0 0 0);true;rect(0px, 0px, 0px, 0px);rect(0"
    "px, 0px, 0px, 0px);rect(0px, 0px, 0px, 0px)|rect(1px,, 2px, 3px);false;;auto;auto|rect(1px, 2px, 3px, 4px) a"
    "uto;false;;auto;auto|rect (1px, 2px, 3px, 4px);false;;auto;auto' ? 'CSSCLIPOK' : 'CSSCLIPBAD:' + encodeURICo"
    "mponent(cv))); fetch('/api/cssclipgeom?g=' + (gv === '10,20,110x60,110x60,106|true,false,false|ncqnnn' ? 'OK"
    "' : 'BAD')); req"
    "uestAnimationFrame(function () { setTimeout(function () { var q = [[205, 5], [220, 20], [220, 35], [235, 45]"
    ", [310, 10], [210, 10], [209, 10], [239, 39], [240, 39], [239, 40]]; fetch('/api/cssclippaint?' + q.map(func"
    "tion (p, i) { return 'p' + i + '=' + paintedFramePixel(p[0], p[1]); }).join('&')); }, 0); });</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
