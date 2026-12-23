/* The page past the window's edges (`scrollahead`): what core/paint/display_list_raster.h's display_list_raster_ahead draws at
   one scroll position, its layers moved to another by their movers, is what the frame painted there shows, over a sticky
   header, a sticky box its containing block lets go of, one held to the bottom, a fixed box, an opacity group, a scrolled
   container, a sticky box a wrapper that scrolls away cuts, with a masked box in it, and text; and it is refused of a page
   with a background fixed to the window. Two boxes hold a wheel: the container with somewhere to go and the child navigable,
   and not the one that clips alone nor the one with nothing past its edge. One of test_forced.c's exploring documents (its
   TF_DOCS table), run as the person's world with its frames shown. */
#ifndef ENGINE_HOST_FIXTURE_SCROLLAHEAD_H
#define ENGINE_HOST_FIXTURE_SCROLLAHEAD_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SCROLLAHEAD[] =
    "<!doctype html><html><head><style>body { margin: 0; background: #f4f0e8 } p { margin: 0 0 90px 220px } header { "
    "position: sticky;top: 0; height: 40px; background: rgba(0, 60, 120, 0.7) } #side { position: absolute; top: 200px; "
    "left: 10px; width: 180px;height: 900px; background: #ddeeff } #side > div { position: sticky; top: 60px; height: "
    "120px; background: #cc3300 }#low { position: sticky; bottom: 10px; margin-left: 700px; width: 90px; height: 30px; "
    "background: #228844 }#fix { position: fixed; right: 20px; top: 200px; width: 50px; height: 50px; background: #550088 "
    "} #dim { opacity: 0.5 }#in, #cut, #fits { margin-left: 220px; width: 200px; height: 60px; background: #ffffff } #in { "
    "overflow: auto } #cut { overflow:hidden } #fits { overflow: auto; height: 90px } #in > div, #cut > div { height: "
    "300px; background: linear-gradient(#ffffff,#000000) } #wrap { overflow: clip; margin-left: 500px; width: 120px; "
    "height: 700px; background: #eeddcc } #wrap > div { position: sticky; top:300px; width: 200px; height: 60px; "
    "background: #113300 } #wrap u { display: block; width: 90px; height: 20px; background: #ffaa00; mask-image: "
    "linear-gradient(90deg, #000000, transparent) } iframe { margin-left: 220px; width: 100px; height: 50px; border: 0 "
    "}</style></head><body><div style='height: 90px'>before</div><header>stuck</header><div id=fix></div><div "
    "id=side><div>aside</div></div><div id=in><div>in</div></div><div id=cut><div>cut</div></div><div "
    "id=fits>fits</div><iframe srcdoc='<body style=\"background:#ffee00\">child'></iframe><p>one<div id=wrap><div>cut "
    "wide<u></u></div></div><p id=dim>two<p>three<p>four<p>five<p>six<p>seven<p>eight<div "
    "id=low></div><p>nine<p>ten<p>eleven<p>twelve<p>thirteen<p>fourteen<p>fifteen"
    "<script>var TO = [0, 30, 95, 400, 690, 0, 60, 500, 900, 400], AT = [0, 400], bad = [], held = [], i = 0;"
    "function next(f) { requestAnimationFrame(function () { setTimeout(f, 0) }) }"
    "function step() { if (i > 0) bad.push(paintedFrameAheadDiffers() || 'ok');"
    "if (i === TO.length) { document.body.style.background = 'linear-gradient(#ffffff, #aabbcc) fixed'; next(function () {"
    "fetch('/api/scrollahead?bad=' + bad.join() + '&held=' + held.join() + '&fixed=' + paintedFrameAhead(700)) }); return }"
    "if (i === 0) { document.getElementById('in').scrollTop = 20; scrollTo(0, 0); next(hold); return } go() }"
    "function hold() { held.push(paintedFrameAhead(700)); go() }"
    "function go() { var at = i++; if (at === 5) { scrollTo(0, AT[1]); next(function () { held.push(paintedFrameAhead(700));"
    "scrollTo(0, TO[at]); next(step) }); return } scrollTo(0, TO[at]); next(step) }"
    "onload = function () { next(step) };</script>" TF_CANVAS_INK "</body></html>";

#endif
