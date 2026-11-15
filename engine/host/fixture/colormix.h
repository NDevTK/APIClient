/* The colour mixing document (`colormix`): CSS Color 5 §3 "Mixing Colors: the color-mix() Function" read back
   through getComputedStyle's `border-top-color`. `#a` two colours declared directly; `#v` openlibrary's
   shape, a `var()` at 8% with white; `#t` a mix with `transparent`, which §13.5's premultiplication keeps
   blue; `#l` two 30%s, whose leftover becomes alpha; `#c` a `currentcolor` argument; `#n` a nested mix; `#s`
   one item; `#x` a 120% argument, which is invalid, so its border colour is its own blue `color`. `cm` reports
   those as rounded 0-255 components and an alpha. The `k`, `h` and `o` divs are mixes in the Lab family and
   the cylindrical spaces, and colours resolved in their own space (CSS Color 4 §15), with `#r` srgb-linear;
   `cs` reports each serialization with its numbers at three significant figures, spaces as `_`, " / " as
   `_a_` and `%` as `pc`. `cv` is a canvas fill style's round trip. With no border style the mixes paint
   nothing, which the paint selftests over the active document require. One of test_forced.c's exploring
   documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_COLORMIX_H
#define ENGINE_HOST_FIXTURE_COLORMIX_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_COLORMIX[] =
    "<!doctype html><html><body>"
    "<div id=a style=\"border-top-color:color-mix(in srgb, red, blue)\"></div>"
    "<div id=v style=\"--accent:#0376b8;border-top-color:color-mix(in srgb, var(--accent) 8%, #fff)\"></div>"
    "<div id=t style=\"border-top-color:color-mix(in srgb, #00f 40%, transparent)\"></div>"
    "<div id=l style=\"border-top-color:color-mix(in srgb, red 30%, blue 30%)\"></div>"
    "<div id=c style=\"color:#00ff00;border-top-color:color-mix(in srgb, currentcolor 75%, red)\"></div>"
    "<div id=n style=\"border-top-color:color-mix(in srgb, color-mix(in srgb, red, blue), white)\"></div>"
    "<div id=s style=\"border-top-color:color-mix(in srgb, red 50%)\"></div>"
    "<div id=r style=\"border-top-color:color-mix(in srgb-linear, red, blue)\"></div>"
#define CM_DIV(id, v) "<div id=" id " style=\"border-top-color:" v "\"></div>"
    CM_DIV("k1", "color-mix(oklab(0.1 0.2 0.3), oklab(0.5 0.6 0.7))")
    CM_DIV("k2", "color-mix(in oklab, white, blue)")
    CM_DIV("k3", "color-mix(in lab, white, blue)")
    CM_DIV("k4", "color-mix(in lch, white, blue)")
    CM_DIV("k5", "color-mix(in oklch, white, blue)")
    CM_DIV("k6", "color-mix(in lch, lab(50 0 0), black)")
    CM_DIV("k7", "color-mix(in lch, lch(10 20 none), lch(50 60 70deg))")
    CM_DIV("k8", "color-mix(in oklch, oklab(0.1 none none), oklch(0.3 0.2 90deg))")
    CM_DIV("k9", "color-mix(in oklch, oklab(0.1 none 0.3), oklch(0.3 0.2 0deg))")
    CM_DIV("h1", "color-mix(in hsl, white, blue)")
    CM_DIV("h2", "color-mix(in hwb, white, blue)")
    CM_DIV("h3", "color-mix(in hsl longer hue, hsl(40deg 50% 50%), hsl(60deg 50% 50%))")
    CM_DIV("h4", "color-mix(in hsl increasing hue, hsl(60deg 50% 50%), hsl(40deg 50% 50%))")
    CM_DIV("h5", "color-mix(in hsl decreasing hue, hsl(40deg 50% 50%), hsl(60deg 50% 50%))")
    CM_DIV("h6", "color-mix(in lch, lch(100 0 50deg), lch(100 0 330deg))")
    CM_DIV("h7", "color-mix(in hsl, hsl(none none none), hsl(30deg 40% 80%))")
    CM_DIV("h8", "color-mix(in hsl, hsl(120deg 40% 40% / none), hsl(0deg 40% 40% / none))")
    CM_DIV("h9", "color-mix(in lch, lch(10 20 30deg / none), lch(50 60 70deg / none))")
    CM_DIV("o1", "lab(29% 39 20)")
    CM_DIV("o2", "oklch(40% 0.1 400)")
    CM_DIV("o3", "hsl(none 50% 50%)")
    CM_DIV("o4", "color(display-p3 1 0 0)")
#undef CM_DIV
    "<div id=x style=\"color:#0000ff;border-top-color:color-mix(in srgb, red 120%, blue)\"></div>"
    "<script>"
    "function cm(id) {"
    "  var s = getComputedStyle(document.getElementById(id)).borderTopColor, n = s.match(/[0-9.]+/g);"
    "  var k = /^color\\(srgb /.test(s) ? 255 : /^rgba?\\(/.test(s) ? 1 : 0;"
    "  if (!k || !n || n.length < 3) return 'raw:' + s.replace(/ /g, '_');"
    "  return [Math.round(n[0] * k), Math.round(n[1] * k), Math.round(n[2] * k),"
    "          n.length > 3 ? Math.round(n[3] * 100) / 100 : 1].join('_');"
    "}"
    "function cs(id) {"
    "  var s = getComputedStyle(document.getElementById(id)).borderTopColor;"
    "  return s.replace(/-?[0-9.]+/g, function (n) { return String(Number(Number(n).toPrecision(3))); })"
    "          .replace(/ \\/ /g, '_a_').replace(/%/g, 'pc').replace(/ /g, '_');"
    "}"
    "var q = '/api/colormix?a=' + cm('a') + '&v=' + cm('v') + '&t=' + cm('t') + '&l=' + cm('l') + '&c=' + cm('c') +"
    "        '&n=' + cm('n') + '&s=' + cm('s') + '&x=' + cm('x') + '&r=' + cs('r');"
    "['k1','k2','k3','k4','k5','k6','k7','k8','k9','h1','h2','h3','h4','h5','h6','h7','h8','h9',"
    " 'o1','o2','o3','o4'].forEach(function (id) { q += '&' + id + '=' + cs(id); });"
    "var cx = document.createElement('canvas').getContext('2d');"
    "cx.fillStyle = 'lab(29% 39 20)';"
    "q += '&cv=' + cx.fillStyle.replace(/ /g, '_');"
    "fetch(q);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
