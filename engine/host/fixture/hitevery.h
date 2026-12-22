/* The hit-list document (`hitevery`): CSSOM View §5's elementsFromPoint over stacked boxes, one no pointer event
   reaches, an inline in a block, a z-index of -1, a generated box, a shadow tree seen from the document and from
   its own root, and a box under a rounded overflow clip, whose point the curve or the edge cuts away. The answers are Chrome 159.0.8154.112's. One of test_forced.c's exploring documents (its TF_DOCS table).
   It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_HITEVERY_H
#define ENGINE_HOST_FIXTURE_HITEVERY_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_HITEVERY[] =
    "<!doctype html><html><head><style>body{margin:0;height:300px}"
    "#hea,#heb,#hec{position:absolute;left:0;top:0;width:100px;height:100px}#heb{z-index:2}#hec{pointer-events:none;z-index:3}"
    "#hea::after{content:'x';position:absolute;left:0;top:0;width:50px;height:50px}"
    "#heo,#heh,#hez{position:absolute;left:400px;top:0;width:50px;height:50px}#heh{left:300px}#hez{left:500px}"
    "#hei{position:relative;width:50px;height:50px}#hen{position:relative;z-index:-1;width:50px;height:50px}"
    "#hez::before{content:'';position:absolute;left:0;top:0;width:50px;height:50px;z-index:-1}"
    "#hcu,#hcr{position:absolute;left:600px;top:0;width:80px;height:80px}#hcr{width:60px;height:60px;overflow:hidden;border-radius:30px}"
    "#hcc{width:90px;height:90px}"
    "</style></head><body>"
    "<div id=hea></div><div id=heb></div><div id=hec></div>"
    "<div id=heo><div id=hei><div id=hen></div></div></div><div id=heh></div><div id=hez></div>"
    "<div id=hcu></div><div id=hcr><div id=hcc></div></div>"
    "<script>"
    "addEventListener('load', function () {"
    "  function names(l) { return l.map(function (e) { return e.id || e.localName; }).join('.'); }"
    "  var root = document.getElementById('heh').attachShadow({ mode: 'closed' });"
    "  root.innerHTML = '<div id=hes style=\"width:50px;height:50px\"></div>';"
    "  fetch('/api/hitevery?over=' + names(document.elementsFromPoint(10, 10)) +"
    "        '&under=' + names(document.elementsFromPoint(410, 10)) + '&gen=' + names(document.elementsFromPoint(510, 10)) +"
    "        '&doc=' + names(document.elementsFromPoint(310, 10)) + '&own=' + names(root.elementsFromPoint(310, 10)) +"
    "        '&clip=' + [names(document.elementsFromPoint(603, 3)), names(document.elementsFromPoint(630, 30)),"
    "                    names(document.elementsFromPoint(665, 30))].join() +"
    "        '&one=' + document.elementFromPoint(310, 10).id + root.elementFromPoint(310, 10).id +"
    "        '&page=' + names(document.elementsFromPoint(5, 310)) + '&none=' + document.elementsFromPoint(-1, 5).length);"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
