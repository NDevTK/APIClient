/* The kept layout documents (core/layout/layout_job.h): a hundred reads of one box's getBoundingClientRect() below sixty
   5px rows in one task, with no write between them (`keptread`) and with one before each, its margin (`keptwrite`), and
   ten such reads each in a task of its own (`keptstep`), which the person's world runs. The box is at 300px, so the reads
   sum to 30000, to 30000 and 0 + 1 + ... + 99, and to 3000. Three of test_forced.c's exploring documents (its TF_DOCS
   table). */
#ifndef ENGINE_HOST_FIXTURE_KEPTLAYOUT_H
#define ENGINE_HOST_FIXTURE_KEPTLAYOUT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

#define KL_4(x) x x x x
#define KL_ROW "<p style=\"margin:0;height:5px\"></p>"
#define KL_DOC(script)                                                                                             \
    "<!doctype html><html><body style=\"margin:0\">" KL_4(KL_ROW KL_ROW KL_ROW KL_ROW KL_ROW) KL_4(KL_ROW KL_ROW   \
    KL_ROW KL_ROW KL_ROW) KL_4(KL_ROW KL_ROW KL_ROW KL_ROW KL_ROW) "<div id=e style=\"height:10px\"></div>"        \
    "<script>var e = document.getElementById('e'), s = 0, i = 0;" script "</script>" TF_CANVAS_INK "</body></html>"
static const char HTML_KEPTREAD[] = KL_DOC(
    "for (; i < 100; i++) s += e.getBoundingClientRect().top;"
    "fetch('/api/keptread?s=' + s);");
static const char HTML_KEPTWRITE[] = KL_DOC(
    "for (; i < 100; i++) { e.style.marginTop = i + 'px'; s += e.getBoundingClientRect().top; }"
    "fetch('/api/keptwrite?s=' + s);");
static const char HTML_KEPTSTEP[] = KL_DOC(
    "(function next() {"
    "  s += e.getBoundingClientRect().top;"
    "  if (++i < 10) setTimeout(next, 0); else fetch('/api/keptstep?s=' + s);"
    "})();");
/* keptstate: each focus() moves the state three rules read. `#k1:focus` declares ink, so its box is read off the layout kept
   and its colour is the new one; `#k2` is under no rule but one that asks an ancestor of a class none has; `#k3:focus ~ #e` moves the box. */
static const char HTML_KEPTSTATE[] =
    "<style>button{position:absolute;color:rgb(0,0,255)} body>#k1:focus{color:rgb(255,0,0)} .none:hover,.none:focus{height:9px}"
    ".gone>:focus,.gone *:hover :focus{margin-top:9px}"
    "#k3:focus ~ #e{margin-top:10px}</style><button id=k1>1</button><button id=k2>2</button><button id=k3>3</button>"
    KL_DOC("var k = [1, 2, 3].map(function(n) { return document.getElementById('k' + n); }), c = 0, t;"
           "for (; i < 20; i++) {"
           "  k[0].focus(); s += e.getBoundingClientRect().top;"
           "  c += getComputedStyle(k[0]).color === 'rgb(255, 0, 0)' ? 1 : 0;"
           "  k[1].focus(); s += e.getBoundingClientRect().top;"
           "  c += getComputedStyle(k[0]).color === 'rgb(0, 0, 255)' ? 1 : 0;"
           "}"
           "k[2].focus(); t = e.getBoundingClientRect().top; k[1].focus();"
           "fetch('/api/keptstate?s=' + s + '&c=' + c + '&t=' + t + '&u=' + e.getBoundingClientRect().top);");
/* keptanim: an animation of a colour is moved on twenty times, and the box is read off the layout kept while the element and what
   inherits from it have the new colour each time; then one of a margin moves the box. */
static const char HTML_KEPTANIM[] =
    "<div id=k style='position:absolute'><i id=in>1</i></div>"
    KL_DOC("var k = document.getElementById('k'), n = document.getElementById('in'), c = 0, t, a, b;"
           "a = k.animate([{ color: 'rgb(0, 0, 0)' }, { color: 'rgb(200, 0, 0)' }], { duration: 100, fill: 'both' }); a.pause();"
           "for (; i < 20; i++) {"
           "  a.currentTime = i * 5; s += e.getBoundingClientRect().top;"
           "  c += getComputedStyle(n).color === 'rgb(' + i * 10 + ', 0, 0)' ? 1 : 0;"
           "  c += getComputedStyle(k).color === 'rgb(' + i * 10 + ', 0, 0)' ? 1 : 0;"
           "}"
           "b = e.animate([{ marginTop: '0px' }, { marginTop: '40px' }], { duration: 100, fill: 'both' }); b.pause();"
           "b.currentTime = 50; t = e.getBoundingClientRect().top; b.cancel(); a.cancel();"
           "c += getComputedStyle(n).color === 'rgb(0, 0, 0)' ? 1 : 0;"
           "fetch('/api/keptanim?s=' + s + '&c=' + c + '&t=' + t + '&u=' + e.getBoundingClientRect().top);");
/* keptclass: writes of `class`, `data-*` and `style` whose rules declare ink, on the element, on what is below it and on what is
   after it, leave the layout, and each colour is the new one; an attribute selector whose answer a class leaves as it was moves
   nothing; then a class that moves the box by its own rule, by one of an ancestor's and by one of a sibling's. */
static const char HTML_KEPTCLASS[] =
    "<style>.a{color:rgb(1,0,0)} .o .d{color:rgb(2,0,0)} .o ~ .s{color:rgb(3,0,0)} [data-k=v]{color:rgb(4,0,0)}"
    ".p:not(.o):is(.q,.r){color:rgb(5,0,0)} [class*=nope]{margin-top:7px} div:has(> .h){color:rgb(6,0,0)}"
    ".w ~ #e{margin-top:10px} #e.m{margin-top:20px} .up #e{margin-top:30px}</style>"
    "<div id=x style='position:absolute'><i id=in class=d>1</i></div><b id=s class=s style='position:absolute'>2</b>"
    KL_DOC("function $(i) { return document.getElementById(i) } var x = $('x'), n = $('in'), a = $('s'), c = 0, m = [];"
           "function is(el, r) { c += getComputedStyle(el).color === 'rgb(' + r + ', 0, 0)' ? 1 : 0;"
           "  s += e.getBoundingClientRect().top }"
           "for (; i < 5; i++) {"
           "  x.className = 'a'; is(x, 1); is(n, 1); x.className = 'o'; is(n, 2); is(a, 3); is(x, 0);"
           "  x.className = ''; x.dataset.k = 'v'; is(x, 4); delete x.dataset.k; x.className = 'p r'; is(n, 5);"
           "  x.className = 'p o r'; is(x, 0); x.className = 'z'; x.style.color = 'rgb(7, 0, 0)'; is(n, 7);"
           "  x.style.color = ''; n.className = 'h'; is(x, 6); n.className = 'd'; is(x, 0);"
           "}"
           "x.className = 'w'; m.push(e.getBoundingClientRect().top); e.className = 'm';"
           "m.push(e.getBoundingClientRect().top); document.body.className = 'up'; m.push(e.getBoundingClientRect().top);"
           "document.body.className = e.className = x.className = ''; m.push(e.getBoundingClientRect().top);"
           "fetch('/api/keptclass?s=' + s + '&c=' + c + '&m=' + m);");
/* keptcontain: a box above an absolutely positioned one comes to establish its containing block and ceases to, by a class of
   its own that sets `position`, `transform`, `will-change` or `contain`, and by one of an ancestor's. The box reads 8 or 58. */
static const char HTML_KEPTCONTAIN[] =
    "<style>.p,.up #b{position:relative}.t{transform:translateX(0)}.h{will-change:transform}.k{contain:layout}</style>"
    "<div id=g style='position:relative;margin-left:5px'><div id=b style='margin-left:50px'><div>"
    "<i id=in style='position:absolute;left:3px'>1</i></div></div></div>"
    KL_DOC("function left() { m.push(document.getElementById('in').getBoundingClientRect().left) }"
           "var b = document.getElementById('b'), g = document.getElementById('g'), m = []; left();"
           "['p', 't', 'h', 'k'].forEach(function (c) { b.className = c; left(); b.className = ''; left() });"
           "g.className = 'up'; left(); g.className = ''; left();"
           "fetch('/api/keptcontain?m=' + m);");
/* keptbox: a page of blocks, inline boxes, floats, a table, a flex and a grid container, a list and an absolutely positioned box, on
   which forty classes that lay out are put on and off boxes an arithmetic sequence picks. After each, every box's rectangle is read
   off the layout kept, and again off a new one: `title` is an attribute that is not weighed, so its write drops the first. */
#define KL_BOXES                                                                                                               \
    "<div id=a1><div id=a2><p id=a3>one <b id=a4>two</b> three</p><p id=a5>four <i id=a6><em id=a7>five</em> six</i></p></div>" \
    "<div id=a8>text before<div id=a9>a block</div>text after</div></div>"                                                     \
    "<div id=b1><div id=b2 class=f>float</div><p id=b3>beside the float <span id=b4>run on</span></p><p id=b5>below</p></div>"  \
    "<table id=t1><tr id=t2><td id=t3>a<td id=t4><p id=t5>b</p><tr id=t6><td id=t7>c c c<td id=t8>d</table>"                    \
    "<div id=x1 class=x><div id=x2>one</div><div id=x3><p id=x4>two</p></div>three</div>"                                       \
    "<div id=g1 class=g><div id=g2>one</div><div id=g3><p id=g4>two</p></div><div id=g5>three</div></div>"                      \
    "<ul id=l1><li id=l2>one<li id=l3><p id=l4>two</p></ul>"                                                                   \
    "<div id=p1 class=r><div id=p2><i id=p3 class=o>placed</i></div></div><div id=z1>last</div>"
static const char HTML_KEPTBOX[] =
    "<!doctype html><html><style>body{margin:4px;width:300px}.f{float:left;width:30%}.x{display:flex}.r{position:relative}"
    ".g{display:grid;grid-template-columns:1fr 2fr}.o{position:absolute;top:1px}"
    ".c0{margin-top:7px}.c1{width:60%}.c2{padding:3px 5px}.c3{display:none}.c4{height:30px}.c5{font-size:20px}"
    ".c6{position:relative;left:3px;top:2px}.c7{border:2px solid}.c8{text-align:center}.c9{overflow:hidden}"
    ".c10 p{margin:1px}.c11+*{margin-left:9px}</style><body>" KL_BOXES
    "<script>var E = [].slice.call(document.querySelectorAll('[id]')), r = 1, bad = [], n = 0;"
    "function pick(k) { r = r * 48271 % 2147483647; return r % k }"
    "function all() { return E.map(function (e) { var q = e.getBoundingClientRect();"
    "  return e.id + ' ' + [q.left, q.top, q.width, q.height] }) }"
    "function step(el, c) { var kept, now; el.classList.toggle(c); kept = all(); document.body.title = n++; now = all();"
    "  now.forEach(function (w, k) { if (w !== kept[k]) bad.push(n + ' ' + el.id + '.' + c + ' ' + kept[k] + ' not ' + w) }) }"
    "for (var i = 0; i < 40; i++) step(E[pick(E.length)], 'c' + pick(12));"
    "fetch('/api/keptbox?n=' + n + '&c=' + bad.length + '&bad=' + bad.slice(0, 3));</script>" TF_CANVAS_INK "</body></html>";
#undef KL_BOXES
#undef KL_DOC
#undef KL_ROW
#undef KL_4

#endif
