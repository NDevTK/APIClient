/* The scrolled boxes' frame document (`framescroll`): the window, a scroll container and one inside it scroll in turn over 40
   animation frames and nothing else changes, so HTML §8.1.7.3 update the rendering step 22 draws the frame it has with each
   box where its containing block's scroll positions take it (core/paint/paint_property_tree_builder.h): the contents of both
   containers inside their clips, an absolutely positioned box that leaves a container it is written in, and a fixed one. A dev
   build paints some of those frames all the same and compares their pixels, over a rounded clip, a clip on one axis, a list
   marker, a textarea, an opacity group that holds a container, a box beside it and a fixed one, a `clip` that cuts a fixed
   box, a gradient that scrolls with its container, a container on the plane of a scaled box, a turned box inside one, and sticky
   boxes in the window and in containers, one in another. Every edge is on a whole pixel, so no browser value is asserted. One of
   test_forced.c's exploring documents (its TF_DOCS table), run as the person's world with its frames shown. */
#ifndef ENGINE_HOST_FIXTURE_FRAMESCROLL_H
#define ENGINE_HOST_FIXTURE_FRAMESCROLL_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FRAMESCROLL[] =
    "<!doctype html><html><head><style>body { margin: 0; height: 3000px } #a { position: absolute; top: 100px; left: 20px;"
    "width: 200px; height: 150px; overflow: auto; border-radius: 12px; background: #eeeeee } #a > p { height: 900px }"
    "#r { position: absolute; top: 60px; left: 20px; width: 30px; height: 300px; background: #ff0000 }"
    "#b { position: absolute; top: 20px; left: 80px; width: 80px; height: 100px; overflow: auto }"
    "#q { margin: 30px 0 500px; height: 40px; background: #00ff00 }"
    "#c { position: static; margin: 300px 0 0 20px; width: 200px; height: 80px; overflow: auto; background: #dddddd }"
    "#c > p { height: 600px } #e { position: absolute; top: 320px; left: 300px; width: 40px; height: 40px;"
    "background: #ff00ff } #f { position: fixed; top: 10px; left: 400px; width: 40px; height: 40px; background: #0000ff }"
    "#g { opacity: 0.5; width: 300px } #g > ul { height: 60px; overflow: auto; margin: 0 }"
    "#x { overflow-x: clip; width: 90px; white-space: nowrap } #k { position: absolute; top: 500px; left: 20px; width: 100px;"
    "height: 60px; clip: rect(0, 90px, 50px, 0); background: #ccddee } #k > i { position: fixed; top: 520px; left: 40px }"
    "#t { height: 40px } #l { height: 60px; overflow: auto; background: linear-gradient(#abcdef, #fedcba) }"
    "#l > div { height: 400px; background: linear-gradient(#123456, #654321) } #z { position: absolute; top: 300px;"
    "left: 500px; width: 60px; height: 50px; transform: scale(2); background: linear-gradient(#ffeedd, #ddeeff) }"
    "#v { width: 50px; height: 40px; overflow: auto } #v > p { height: 300px } #y { width: 60px; margin: 9px;"
    "transform: rotate(20deg); background: #ffcc00 } .h { position: sticky; top: 5px; height: 20px; background: #008080 }</style></head><body>"
    "<div class=h style='margin: 0 0 -20px 600px'>top</div><div id=a><p>held</p><div class=h style='width: 25px; margin: -400px 0 0 120px'>"
    "</div><div id=r></div><div id=b><div id=q>inner</div></div></div>"
    "<div id=z><div id=v><p>scaled</p></div></div><div id=c><p id=y>turned</p><p>contents</p><div id=e></div><div id=f></div></div>"
    "<div id=g><ul id=u><li>one<li>two<li>three<li>four<li>five<li>six</ul>beside<i style='position: fixed; top: 60px;"
    "left: 400px'>fixed</i></div><div id=x>cut off on one axis</div><div id=k>cut<i>fixed</i></div>"
    "<textarea id=t>1\n2\n3\n4\n5\n6\n7\n8\n9</textarea><div id=l><div>shade<div class=h><b class=h>in</b></div></div></div>"
    "<div class=h style='top: auto; bottom: 7px; margin: 900px 0 0 700px'>end</div>"
    "<script>var n = 0, bad = 0, N = ['a', 'b', 'c', 'u', 't', 'l', 'v'], el = N.map(function (i) { return"
    " document.getElementById(i) }), a = el[0], b = el[1];"
    "function at(x, y, c, top, bottom) { if ((paintedFramePixel(x, y) === c) !== (y >= top && y < bottom)) bad++ }"
    "function step() { var s = scrollY, A = 100 - s, r = 160 - s - a.scrollTop, B = 120 - s - a.scrollTop,"
    "q = B + 30 - b.scrollTop, y; if (n) { for (y = 115 - s; y < 240 - s; y += 9) {"
    "at(50, y, 'ff0000', Math.max(A, r), Math.min(A + 150, r + 300));"
    "at(175, y, '00ff00', Math.max(A, B, q), Math.min(A + 150, B + 100, q + 40)) }"
    "at(320, 325, 'ff00ff', 320 - s, 360 - s); at(320, 270, 'ff00ff', 320 - s, 360 - s);"
    "at(420, 30, '0000ff', 10, 50); at(420, 55, '0000ff', 10, 50) }"
    "if (n++ === 40) { fetch('/api/framescroll?bad=' + bad + '&at=' + [s, a.scrollTop, b.scrollTop]); return }"
    "if (n % 3 === 0) scrollTo(0, n); else el[n % 7].scrollTop = n * 2; if (n % 5 === 0) { a.scrollTop = n; b.scrollTop = n }"
    "requestAnimationFrame(step) } onload = function () { requestAnimationFrame(step) };"
    "</script>" TF_CANVAS_INK "</body></html>";

#endif
