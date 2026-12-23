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
   and its colour is the new one; `#k2` is under no rule; `#k3:focus ~ #e` moves the box. */
static const char HTML_KEPTSTATE[] =
    "<style>button{position:absolute;color:rgb(0,0,255)} #k1:focus{color:rgb(255,0,0)} .none:hover,.none:focus{height:9px}"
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
#undef KL_DOC
#undef KL_ROW
#undef KL_4

#endif
