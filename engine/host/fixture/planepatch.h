/* The document of frames that lay a transformed box again where its transform puts it (`planepatch`): over 56 animation frames one
 * transform at a time is written, by an animation or by script, and update the rendering step 22 takes every mark but the box's, what
 * is in it and what is above it from the last frame painted whole (core/paint/kept_paint.h). A dev build paints some of those frames
 * whole all the same and compares their pixels: over a box that moves, a turned one with a fixed and a sticky box in it, one in an
 * opacity group, an svg, one that is given a transform and loses it over what covers it, one that goes past the edge of a box with a
 * scroll bar and one past the page's end, whose frames are painted whole, with the page scrolled in between.
 * What reads a transform from outside is asked in each frame: the boxes' places, the hit test, the fixed and the sticky box, how far
 * the box and the window scroll and an IntersectionObserver. The sums are those of Chrome 159.0.8154.112. One of test_forced.c's
 * exploring documents (its TF_DOCS table), run as the person's world with its frames shown. */
#ifndef ENGINE_HOST_FIXTURE_PLANEPATCH_H
#define ENGINE_HOST_FIXTURE_PLANEPATCH_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PLANEPATCH[] =
    "<!doctype html><html><head><style>body { margin: 0; height: 2000px; font: 16px/20px sans-serif } div { box-sizing: border-box }"
    "#m, #r, #g, #s, #w, #e, #o { width: 60px; height: 40px } #m { background: #336699 } #r { width: 120px; height: 100px;"
    "background: #ffeecc; overflow: auto; margin: 20px } #r p { height: 300px; margin: 0 } #f { position: fixed; left: 70px;"
    "top: 10px; width: 20px; height: 20px; background: #cc0000 } #t { position: sticky; top: 5px; width: 20px; height: 20px;"
    "background: #00aa00 } #op { opacity: .5; width: 200px } #g { background: #000088 } #s { background: #880088 }"
    "#c { margin-top: -20px; width: 100px; height: 30px; background: #888800 } #x { width: 200px; height: 60px; overflow: auto;"
    "background: #eeeeff } #w { background: #008888; width: 30px } #io { height: 60px; width: 100px; overflow: hidden }"
    "#o { background: #444444 } svg { display: block }</style></head><body>"
    "<div id=m>m</div><div id=r><div id=f></div><div id=t></div><p>turned text</p></div><div id=op>group<div id=g>g</div></div>"
    "<svg id=v width=60 height=30><g id=vg><rect width=40 height=20 /></g><circle cx=50 cy=15 r=8 /></svg>"
    "<div id=s>s</div><div id=c>covers</div><div id=x><div id=w>w</div>words that go to the edge of the box</div>"
    "<div id=io><div id=o>o</div></div><div id=e>e</div><p>the last words</p>"
    "<script>var $ = function (id) { return document.getElementById(id) }, all = [0, 0, 0, 0, 0, 0, 0, 0], seen = '', n = 0;"
    "function an(id, p, a, b) { var f = {}, x; f[p] = [a, b]; x = $(id).animate(f, { duration: 100, fill: 'both' }); x.pause();"
    " return x }"
    "var A = [an('m', 'transform', 'translateX(0px)', 'translateX(200px)'), an('r', 'rotate', '0deg', '90deg'),"
    "an('g', 'scale', '1', '3'), an('v', 'transform', 'rotate(0deg)', 'rotate(180deg)'),"
    "an('vg', 'transform', 'translate(0px, 0px)', 'translate(20px, 10px)')],"
    "W = an('w', 'translate', '0px 0px', '0px 200px'), O = an('o', 'translate', '0px 0px', '0px 100px'),"
    "E = an('e', 'transform', 'translateY(0px)', 'translateY(2000px)');"
    "new IntersectionObserver(function (l) { l.forEach(function (x) { seen += x.isIntersecting ? 1 : 0 }) }, { root: $('io') })"
    " .observe($('o'));"
    "function at(id) { return $(id).getBoundingClientRect() }"
    "function step() { var i = n % 8, h; if (n % 24 === 23) scrollTo(0, n === 23 ? 20 : 0);"
    "if (n === 56) { fetch('/api/planepatch?v=' + all.map(Math.round).join('_') + '&io=' + seen); return }"
    "if (i < 5) A[i].currentTime = n; else if (i === 5) $('s').style.transform = n % 16 < 8 ? 'translate(' + n + 'px, 5px)' : '';"
    "else if (i === 6) W.currentTime = n % 16 < 8 ? 100 : 0; else { O.currentTime = n % 16 < 8 ? 100 : 0;"
    " E.currentTime = n > 40 ? 100 : 0 } n++;"
    "all[0] += at('m').left; h = document.elementFromPoint(at('m').left + 5, 10); all[1] += h && h.id === 'm' ? 1 : 0;"
    "all[2] += Math.round(at('f').left) + Math.round(at('f').top); all[3] += Math.round(at('t').left) + Math.round(at('t').top);"
    "all[4] += $('x').clientWidth; all[5] += $('x').scrollHeight; all[6] += document.documentElement.scrollHeight;"
    "all[7] += Math.round(at('g').width) + Math.round(at('v').left); requestAnimationFrame(step) }"
    "$('r').scrollTop = 40; onload = function () { requestAnimationFrame(step) };"
    "</script>" TF_CANVAS_INK "</body></html>";

#endif
