/* The document of frames that lay again what was written alone (`framepatch`): over 44 animation frames one element's ink changes
 * at a time, by an animation of a property that lays nothing out or by a focus move whose rules declare such properties, and HTML
 * §8.1.7.3 update the rendering step 22 takes every other mark from the last frame it painted whole (core/paint/kept_paint.h). A
 * dev build paints some of those frames whole all the same and compares their pixels: over text in an inline box, a box behind
 * others, an opacity group and a box in one, a box on the plane of a turned one, a table's cell, a list item with its marker, an
 * atomic inline box, a border, an outline, an svg shape and one that a transform moves, a scrolled container's contents and a fixed box, with what inherits from
 * them. The box whose colour is read back is on whole pixels, so no browser value is asserted. One of test_forced.c's exploring
 * documents (its TF_DOCS table), run as the person's world with its frames shown. */
#ifndef ENGINE_HOST_FIXTURE_FRAMEPATCH_H
#define ENGINE_HOST_FIXTURE_FRAMEPATCH_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FRAMEPATCH[] =
    "<!doctype html><html><head><style>body { margin: 0; height: 2000px } #box { position: absolute; left: 600px; top: 20px;"
    "width: 60px; height: 60px; z-index: -1 } #over { position: absolute; left: 640px; top: 40px; width: 60px; height: 60px;"
    "background: #336699 } #grp { opacity: .5; width: 200px } #turn { transform: rotate(9deg); width: 120px; margin: 20px }"
    "#edge { border: 3px solid #112233; width: 90px } #out { outline: 2px solid #445566; width: 90px; margin: 9px }"
    "#scr { height: 40px; width: 160px; overflow: auto } #scr p { height: 200px; margin: 0 } #fix { position: fixed; top: 100px;"
    "left: 500px } #ib { display: inline-block; padding: 4px } td { padding: 4px }"
    "#k1:focus ~ .far b { color: #cc0000 } .in:focus-within { background: #ffeecc } #k2:focus { color: #00aa00 }</style></head>"
    "<body><div id=box></div><div id=over></div><button id=k1>one</button><button id=k3>three</button>"
    "<p class=in>within <button id=k2>two</button></p><p class=far>after <b>it</b></p>"
    "<p>text <i id=inl>slanted <u>under</u></i> and <span id=ib>atomic <b>bold</b></span> more</p>"
    "<div id=grp>group <b id=ing>member</b></div><div id=turn>turned <b id=int>inside</b></div>"
    "<table><tr><td id=cell>cell<td>other</table><ul><li id=item>item<li>next</ul><div id=edge>edge</div><div id=out>out</div>"
    "<svg width=60 height=30><g id=sg><rect width=40 height=20 /></g><circle cx=50 cy=15 r=8 />"
    "<g><path id=drop d='M2 2 L9 12' stroke='#123456' stroke-dasharray=4 /></g></svg>"
    "<div id=scr><p id=scp>scrolled <b>contents</b></p></div><div id=fix>fixed</div>"
    "<script>var C = ['color', 'rgb(0, 0, 0)', 'rgb(200, 100, 0)'], B = ['backgroundColor', 'rgb(0, 0, 0)', 'rgb(200, 100, 0)'],"
    "T = [['box'].concat(B), ['inl'].concat(C), ['grp', 'opacity', .3, .8], ['ing'].concat(C), ['int'].concat(C),"
    "['cell'].concat(B), ['item'].concat(C), ['ib'].concat(B), ['edge', 'borderTopColor'].concat(C.slice(1)),"
    "['out', 'outlineColor'].concat(C.slice(1)), ['sg', 'fill'].concat(C.slice(1)),"
    "['drop', 'transform', 'translate(0px, 0px)', 'translate(40px, 10px)'], ['drop', 'strokeDashoffset', '0px', '20px'],"
    "['scp'].concat(C), ['fix'].concat(C)],"
    "A = T.map(function (t) { var f = {}, a; f[t[1]] = [t[2], t[3]]; a = document.getElementById(t[0]).animate(f,"
    " { duration: 100, fill: 'both' }); a.pause(); return a }), K = ['k1', 'k2', 'k3'], n = 0, bad = 0, want = '000000';"
    "function hex(v) { return ('0' + v.toString(16)).slice(-2) }"
    "function step() { if (n > 1 && (paintedFramePixel(610, 30) !== want || paintedFramePixel(650, 50) !== '336699')) bad++;"
    "if (n++ === 44) { fetch('/api/framepatch?bad=' + bad); return }"
    "if (n % 5 === 0) document.getElementById(K[n % 3]).focus(); else { var i = n % A.length; A[i].currentTime = n * 2;"
    "if (i === 0) want = hex(Math.round(n * 4)) + hex(Math.round(n * 2)) + '00' }"
    "if (n === 20) document.getElementById('scr').scrollTop = 10;"
    "requestAnimationFrame(step) } onload = function () { requestAnimationFrame(step) };"
    "</script>" TF_CANVAS_INK "</body></html>";

#endif
