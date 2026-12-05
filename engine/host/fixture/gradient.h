/* The gradient document (`gradient`): css-images-4 §3's computed `background-image` read back through
   getComputedStyle against Chrome 155's own strings (paint3-chrome/gradient-computed-chrome155.txt and
   paint4-chrome/grad2-, grad3- and alpha-chrome155.txt, measured with tools/computed.cjs). Each div is `display: none`,
   so it lays out and paints nothing; `#c` has a lab() `color` for a currentcolor stop. The document fetches
   /api/gradient with `n`, the rows compared, and `bad`, the indices whose value differs, as `i:value`, or `none`.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_GRADIENT_H
#define ENGINE_HOST_FIXTURE_GRADIENT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_GRADIENT[] =
    "<!doctype html><html><head><style>div{display:none;font-size:10px}</style></head><body>"
    "<div data-want=\"linear-gradient(rgb(255, 0, 0), rgb(0, 0, 255))\" style=\"background-image:linear-gradient(red, blue)\"></div>"
    "<div data-want=\"linear-gradient(to right, rgb(255, 0, 0) 10%, rgb(0, 255, 0) 20px, rgba(0, 0, 0, 0))\" style=\"background-image:linear-gradient(to right, #f00 10%, hsl(120 100% 50%) 2em, transparent)\"></div>"
    "<div data-want=\"linear-gradient(45deg, rgba(0, 0, 0, 0.5), rgb(0, 0, 0) 50px)\" style=\"background-image:linear-gradient(45deg, rgba(0,0,0,.5), currentcolor 50px)\"></div>"
    "<div data-want=\"linear-gradient(in oklab, rgb(255, 0, 0), rgb(0, 0, 255))\" style=\"background-image:linear-gradient(in oklab, red, blue)\"></div>"
    "<div data-want=\"linear-gradient(90deg, rgb(255, 0, 0) 0px, rgb(255, 0, 0) 20%, rgb(0, 0, 255) calc(20% + 10px))\" style=\"background-image:linear-gradient(0.25turn, red 0 20%, blue calc(10px + 20%))\"></div>"
    "<div data-want=\"repeating-linear-gradient(rgb(255, 0, 0) 0px, rgb(0, 0, 255) 10px)\" style=\"background-image:repeating-linear-gradient(red 0, blue 10px)\"></div>"
    "<div data-want=\"radial-gradient(circle, rgb(255, 0, 0), rgb(0, 0, 255))\" style=\"background-image:radial-gradient(circle, red, blue)\"></div>"
    "<div data-want=\"radial-gradient(20px 30px at 10% 0%, rgb(255, 0, 0), rgb(0, 0, 255))\" style=\"background-image:radial-gradient(ellipse 20px 3em at 10% top, red, blue)\"></div>"
    "<div data-want=\"radial-gradient(closest-side, rgb(255, 0, 0) 10px, rgb(0, 0, 255))\" style=\"background-image:radial-gradient(closest-side at center, red 1em, blue)\"></div>"
    "<div data-want=\"repeating-radial-gradient(rgb(255, 0, 0), rgb(0, 0, 255) 20%)\" style=\"background-image:repeating-radial-gradient(red, blue 20%)\"></div>"
    "<div data-want=\"conic-gradient(from 90deg at 25% 50%, rgb(255, 0, 0), rgb(0, 0, 255))\" style=\"background-image:conic-gradient(from 90deg at 25% 50%, red, blue)\"></div>"
    "<div data-want=\"linear-gradient(rgb(255, 0, 0), 30%, rgb(0, 0, 255))\" style=\"background-image:linear-gradient(red, 30%, blue)\"></div>"
    "<div data-want=\"linear-gradient(lab(50 20 30), color(srgb 1 0 0))\" style=\"background-image:linear-gradient(lab(50 20 30), color(srgb 1 0 0))\"></div>"
    "<div data-want=\"radial-gradient(at calc(100% - 10px) 80%, rgb(255, 0, 0), rgb(0, 0, 255))\" style=\"background-image:radial-gradient(at right 10px bottom 20%, red, blue)\"></div>"
    "<div data-want=\"radial-gradient(10px, rgb(255, 0, 0), rgb(0, 0, 255))\" style=\"background-image:radial-gradient(circle 10px, red, blue)\"></div>"
    "<div data-want=\"radial-gradient(circle, rgb(255, 0, 0), rgb(0, 0, 255))\" style=\"background-image:radial-gradient(circle farthest-corner, red, blue)\"></div>"
    "<div data-want=\"radial-gradient(rgb(255, 0, 0), rgb(0, 0, 255))\" style=\"background-image:radial-gradient(ellipse farthest-corner at 50% 50%, red, blue)\"></div>"
    "<div data-want=\"radial-gradient(circle farthest-side at 0% 50%, rgb(255, 0, 0), rgb(0, 0, 255))\" style=\"background-image:radial-gradient(farthest-side circle at left, red, blue)\"></div>"
    "<div data-want=\"conic-gradient(from 180deg, rgb(255, 0, 0), rgb(0, 0, 255) 50%, rgb(0, 128, 0) 46deg)\" style=\"background-image:conic-gradient(from 0.5turn at center, red, blue 50%, green calc(10deg + 10%))\"></div>"
    "<div data-want=\"conic-gradient(rgb(255, 0, 0) 0deg, rgb(0, 0, 255) 90deg)\" style=\"background-image:conic-gradient(red 0, blue 0.25turn)\"></div>"
    "<div data-want=\"linear-gradient(rgb(255, 0, 0), rgb(0, 0, 255))\" style=\"background-image:linear-gradient(180deg, red, blue)\"></div>"
    "<div data-want=\"linear-gradient(rgb(255, 0, 0), rgb(0, 0, 255))\" style=\"background-image:linear-gradient(to bottom, red, blue)\"></div>"
    "<div data-want=\"linear-gradient(rgb(255, 0, 0), rgb(0, 0, 255))\" style=\"background-image:linear-gradient(in srgb, red, blue)\"></div>"
    "<div data-want=\"linear-gradient(in oklch longer hue, rgb(255, 0, 0), rgb(0, 0, 255))\" style=\"background-image:linear-gradient(in oklch longer hue, red, blue)\"></div>"
    "<div data-want=\"linear-gradient(in hsl, rgb(255, 0, 0), rgb(0, 0, 255))\" style=\"background-image:linear-gradient(in hsl shorter hue, red, blue)\"></div>"
    "<div data-want=\"linear-gradient(lab(50 20 30), rgb(255, 0, 0))\" style=\"background-image:linear-gradient(in oklab, lab(50 20 30), red)\"></div>"
    "<div data-want=\"linear-gradient(270deg, rgb(255, 0, 0), rgb(0, 0, 255))\" style=\"background-image:linear-gradient(calc(90deg + 0.5turn), red, blue)\"></div>"
    "<div data-want=\"linear-gradient(to left top, rgb(255, 0, 0) 10px, rgb(0, 0, 255) 15px)\" style=\"background-image:linear-gradient(to top left, red 1em, blue calc(1em + 5px))\"></div>"
    "<div data-want=\"radial-gradient(10% 20px, rgb(255, 0, 0), rgb(0, 0, 255))\" style=\"background-image:radial-gradient(10% 2em, red, blue)\"></div>"
    "<div data-want=\"linear-gradient(0deg, rgb(255, 0, 0), rgb(0, 0, 255))\" style=\"background-image:linear-gradient(0, red, blue)\"></div>"
    "<div data-want=\"repeating-conic-gradient(rgb(255, 0, 0) 0deg, rgb(255, 0, 0) 10%, rgb(0, 0, 255) 10%, rgb(0, 0, 255) 20%)\" style=\"background-image:repeating-conic-gradient(red 0deg 10%, blue 10% 20%)\"></div>"
    "<div data-want=\"radial-gradient(at 50% 0%, rgb(255, 0, 0), rgb(0, 0, 255))\" style=\"background-image:radial-gradient(ellipse at top, red, blue)\"></div>"
    "<div data-want=\"radial-gradient(at 10px 50%, rgb(255, 0, 0), rgb(0, 0, 255))\" style=\"background-image:radial-gradient(at 10px 50%, red, blue)\"></div>"
    "<div data-want=\"linear-gradient(rgb(255, 0, 0))\" style=\"background-image:linear-gradient(red)\"></div>"
    "<div data-want=\"none\" style=\"background-image:radial-gradient(circle 10px 20px, red, blue)\"></div>"
    "<div data-want=\"none\" style=\"background-image:radial-gradient(ellipse 10px, red, blue)\"></div>"
    "<div data-want=\"none\" style=\"background-image:radial-gradient(circle 10%, red, blue)\"></div>"
    "<div data-want=\"none\" style=\"background-image:radial-gradient(closest-side farthest-side, red, blue)\"></div>"
    "<div data-want=\"none\" style=\"background-image:linear-gradient(red 10px 20px 30px, blue)\"></div>"
    "<div data-want=\"none\" style=\"background-image:conic-gradient(at 10% 20% from 30deg, red, blue)\"></div>"
    "<div data-want=\"none\" style=\"background-image:linear-gradient(red, 10%, 20%, blue)\"></div>"
    "<div data-want=\"none\" style=\"background-image:linear-gradient(red 0%, blue 1turn)\"></div>"
    "<div data-want=\"conic-gradient(rgb(255, 0, 0), 10%, rgb(0, 0, 255))\" style=\"background-image:conic-gradient(red, 10%, blue)\"></div>"
    "<div data-want=\"radial-gradient(circle, rgb(255, 0, 0), rgb(0, 0, 255))\" style=\"background-image:radial-gradient(in srgb circle, red, blue)\"></div>"
    "<div data-want=\"linear-gradient(45deg in srgb-linear, rgb(255, 0, 0), rgb(0, 0, 255))\" style=\"background-image:linear-gradient(45deg in srgb-linear, red, blue)\"></div>"
    "<div data-want=\"none\" style=\"background-image:radial-gradient(-10px 10px, red, blue)\"></div>"
    "<div data-want=\"radial-gradient(0px 10px, rgb(255, 0, 0), rgb(0, 0, 255))\" style=\"background-image:radial-gradient(calc(-10px) 10px, red, blue)\"></div>"
    "<div data-want=\"linear-gradient(rgb(255, 0, 0) 30px, rgb(0, 0, 255))\" style=\"background-image:linear-gradient(red calc(10px + 2em), blue)\"></div>"
    "<div data-want=\"none, linear-gradient(rgb(255, 0, 0), rgba(0, 0, 0, 0))\" style=\"background-image:none, linear-gradient(red, transparent)\"></div>"
    "<div data-want=\"linear-gradient(lab(50 20 30), rgb(255, 0, 0))\" style=\"color:lab(50 20 30);background-image:linear-gradient(currentcolor, red)\"></div>"
    "<div data-want=\"linear-gradient(rgba(0, 0, 255, 0.533), rgba(0, 0, 0, 0.12), rgba(0, 0, 0, 0.5), rgba(0, 0, 0, 0.93), rgba(0, 0, 0, 0.925), rgba(0, 0, 0, 0.925), rgba(0, 0, 0, 0))\" style=\"background-image:linear-gradient(#00f8, rgba(0,0,0,0.123), rgba(0,0,0,0.5), rgb(0 0 0 / 93%), #000000ec, rgba(0,0,0,0.9254), rgba(0,0,0,0.001))\"></div>"
    "<script>"
    "var bad = [], ds = document.querySelectorAll('div');"
    "for (var i = 0; i < ds.length; i++) {"
    "  var got = getComputedStyle(ds[i]).backgroundImage;"
    "  if (got !== ds[i].getAttribute('data-want')) bad.push(i + ':' + got.replace(/ /g, '_'));"
    "}"
    "fetch('/api/gradient?n=' + ds.length + '&bad=' + encodeURIComponent(bad.length ? bad.join('~') : 'none'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
