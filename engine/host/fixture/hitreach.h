/* The hit test's reach document (`hitreach`): boxes that are hit outside the boxes that hold them, one row of the page for each way
   out of a parent, beside a subtree that the point is not in, whose size costs the hit test nothing (core/layout/hit_test.h). The
   answers are Chrome 159.0.8154.112's. One of test_forced.c's exploring documents (its TF_DOCS table).
   It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_HITREACH_H
#define ENGINE_HOST_FIXTURE_HITREACH_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_HITREACH[] =
    "<!doctype html><html><head><style>body{margin:0;height:900px}"
    ".k{height:40px;width:200px}.o{margin-left:300px;width:30px;height:20px}.z{height:0}"
    "#hrf{position:fixed;left:350px;top:4px;width:20px;height:20px}#hrb{position:absolute;left:300px;width:30px;height:20px}"
    "#hrd{transform:translateX(150px) scale(2);transform-origin:0 0;width:20px;height:10px}#hrd div{margin-left:75px;width:15px;height:10px}"
    "#hrc{contain:layout;width:50px;height:20px}"
    "#hrg{margin-top:-20px}#hrh{position:relative;left:300px;display:inline-block;width:30px;height:20px}"
    ".s{width:100px;height:40px;overflow:auto;scrollbar-width:none}.s i{display:block;height:40px}#hre{position:absolute;left:300px;width:30px;height:20px}"
    "#hry{position:sticky;top:0;height:20px}#hrl{float:left;margin-left:340px}"
    "#hr3{transform:rotateY(60deg);transform-origin:0 0;transform-style:preserve-3d;width:20px;height:20px}#hrt{transform:rotateY(-60deg);transform-origin:0 0;width:200px;height:20px}"
    "#hrm{overflow:clip;width:50px;height:20px}#hrn{width:100px;height:20px}"
    "#hrx{display:flex;width:50px}#hrx .o,#hrw .o{flex:none}#hrw{display:grid;width:50px}"
    "</style></head><body>"
    "<div class=k><div class=z><div><div class=o id=hra></div></div></div></div>"
    "<div class=k><div><div><div id=hrb></div><div id=hrf></div></div></div></div>"
    "<div class=k><div><div id=hrd><div id=hrq></div></div></div></div>"
    "<div class=k></div>"
    "<div class=k><div><div id=hrc><div class=o id=hro></div></div></div></div>"
    "<div class=k style=\"display:flow-root\"><div><div class=o id=hrg></div></div></div>"
    "<div class=k><div><span>a <span id=hrh></span></span></div></div>"
    "<div class=k><table><tr><td><div style=\"width:20px\"><div class=o id=hri></div></div></td></tr></table></div>"
    "<div class=k><div class=s id=hrj><i></i><i id=hr1></i><i id=hr2><b id=hre></b></i><i></i></div></div>"
    "<div class=k><div class=s id=hrk><div id=hry></div><i id=hr4></i><i id=hr5></i></div></div>"
    "<div class=k><div class=z><div class=o id=hrl></div></div></div>"
    "<div class=k><div><div id=hr3><div id=hrt></div></div></div></div>"
    "<div class=k><div id=hrm><div id=hrn></div></div></div>"
    "<div class=k><div id=hrx><div class=o id=hru></div></div></div>"
    "<div class=k><div id=hrw><div style=\"display:contents\"><div class=o id=hrv></div></div></div></div>"
    "<div id=hrz></div>"
    "<script>"
    "addEventListener('load', function () {"
    "  function at(x, y) { var e = document.elementFromPoint(x, y); return e === null ? 'null' : e.id || e.className || e.localName; }"
    "  function row(i, x) { return at(x, 40 * i + 10); }"
    "  document.getElementById('hrj').scrollTop = 80; document.getElementById('hrk').scrollTop = 30;"
    "  var out = row(0, 310), z = document.getElementById('hrz'), took = [];"
    "  [300, 3000].forEach(function (n) {"
    "    var t, i;"
    "    z.innerHTML = '<div>' + '<p>x</p>'.repeat(n) + '</div>';"
    "    at(5, 5);"
    "    t = performance.now();"
    "    for (i = 0; i < 40; i++) at(5, 5);"
    "    took.push(performance.now() - t);"
    "  });"
    "  var f = document.getElementById('hrf'), j = document.getElementById('hrj'), kept = [at(355, 10)];"
    "  f.style.pointerEvents = 'none'; kept.push(at(355, 10)); f.style.pointerEvents = ''; kept.push(at(355, 10));"
    "  f.style.left = '400px'; kept.push(at(355, 10)); f.style.left = ''; kept.push(at(355, 10));"
    "  kept.push(at(10, 330)); j.scrollTop = 40; kept.push(at(10, 330)); j.scrollTop = 80;"
    "  fetch('/api/hitreach?over=' + out + '&placed=' + row(1, 310) + '.' + at(355, 10) + '&transform=' + at(310, 85) +"
    "        '&contain=' + row(4, 310) + '&up=' + at(310, 185) + '&inline=' + row(6, 330) + '&cell=' + row(7, 320) +"
    "        '&scrolled=' + row(8, 10) + '.' + at(310, 405) + '&sticky=' + row(9, 10) + '.' + at(10, 385) + '&float=' + row(10, 350) +"
    "        '&three=' + row(11, 150) + '&clip=' + row(12, 40) + '.' + row(12, 60) + '&flex=' + row(13, 310) + '&grid=' + row(14, 310) +"
    "        '&none=' + row(0, 260) + '&kept=' + kept.join('.') + '&work=' + (took[1] <= took[0] * 3 + 1));"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
