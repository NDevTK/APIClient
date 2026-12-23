/* The moved frame document (`framemoves`): the window scrolls in each of 40 animation frames and nothing else changes, so
   HTML §8.1.7.3 update the rendering step 22 draws the frame it has at the new place (`_paintFramesMoved`): a box of the page
   under the pixel it is asked at, and a fixed one where it was. A dev build paints some of those frames all the same and
   compares their pixels, over a text, a rounded clip, a shadow, a gradient and an opacity group. It states no geometry a
   browser rounds, so no browser value is asserted. One of test_forced.c's exploring documents (its TF_DOCS table), run as
   the person's world with its frames shown. */
#ifndef ENGINE_HOST_FIXTURE_FRAMEMOVES_H
#define ENGINE_HOST_FIXTURE_FRAMEMOVES_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FRAMEMOVES[] =
    "<!doctype html><html><head><style>body { margin: 0; height: 3000px } #r { position: absolute; top: 200px; left: 80px;"
    "width: 100px; height: 200px; background: #ff0000 } #f { position: fixed; top: 0; left: 0; width: 50px; height: 50px;"
    "background: #0000ff } #m { padding: 60px 200px } #g { opacity: 0.5 } #h { overflow: hidden; border-radius: 9px;"
    "height: 30px } #s { box-shadow: 0 2px 6px #123456; background: linear-gradient(#abcdef, #fedcba) }</style></head><body>"
    "<div id=m><p id=g>half <b>there</b></p><div id=h>clipped<br>text</div><p id=s>shade</p></div><div id=r></div><div id=f>f"
    "</div><script>var n = 0, bad = 0; function at(x, y, c, is) { if ((paintedFramePixel(x, y) === c) !== is) bad++ }"
    "function step() { var s = scrollY; if (n) { at(100, 145, 'ff0000', s > 55); at(100, 345, 'ff0000', s <= 55);"
    "at(40, 40, '0000ff', true) } if (n++ === 40) { fetch('/api/framemoves?bad=' + bad); return }"
    "scrollTo(0, n * 3); requestAnimationFrame(step) } onload = function () { requestAnimationFrame(step) };"
    "</script>" TF_CANVAS_INK "</body></html>";

#endif
