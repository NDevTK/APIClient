/* The colour functions of CSS Color 4 §4.1 with math functions, `none` and mixed components, and their relative forms
 * (css-color-5 §4.1 "Relative Color Syntax"): the value as the page wrote it, its specified form (`-` where it holds another
 * colour, whose text css_color.h's residual covers) and its computed one. Chrome 159.0.8154.112's values. One of
 * test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before
 * including it. */
#ifndef ENGINE_HOST_FIXTURE_MATHCOLOR_H
#define ENGINE_HOST_FIXTURE_MATHCOLOR_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_MATHCOLOR[] =
    "<!doctype html><html><head><style>:root{--h:210;--s:50%;--c:12 34 56;--a:.5;--r:10}p{color:rgb(1,2,3)}</style></head><"
    "body><p id=p></p>"
    "<script>"
    "var k=getComputedStyle(p),n=0;['rgb(calc(1) calc(2) calc(3))','rgb(calc(1)calc(2)calc(3)/calc(.5))','rgb(calc(100% / 3"
    ") 0% 0%)','rgba(calc(255 * .5),0,0,calc(1 / 4))','rgb(var(--c) / var(--a))','rgb(var(--c) / calc(var(--a) * .5))','rgb"
    "(calc(var(--r) * 2), 0, 0)','rgb(calc(1px) 0 0)','rgb(calc(infinity) calc(-infinity) calc(0/0))','rgb(calc(1.6) 1.4 2."
    "5)','rgb(max(10, 20) min(1, 2) clamp(1, 5, 3))','rgb(calc(51) none 102)','hsl(calc(var(--h) + 10) 50% 50%)','hsl(calc("
    "var(--h) * 1deg) var(--s) 50%)','hsl(calc(var(--h) + 10),50%,calc(50% - 10%))','hsl(calc(.5turn) 50% 50% / calc(50%))'"
    ",'hsla(var(--h),var(--s),calc(var(--s) * .5),var(--a))','hsl(var(--h) 50 calc(25 + 25))','hsl(calc(infinity * 1deg) 50"
    "% 50%)','hsl(210,calc(50),50%)','hwb(calc(200 + 10) calc(10%) 20%)','lab(calc(50) calc(20 * 2) 0)','lab(calc(50%) 20 c"
    "alc(10%))','lch(50 calc(30 + 1) calc(10deg * 2))','oklab(calc(.5) .1 calc(-.1))','oklch(calc(50% + 10%) calc(.1 * 2) c"
    "alc(180 + 30) / calc(1 - .5))','color(srgb calc(.5) calc(50%) 0 / calc(.25))','color(display-p3 calc(1) 0 0)','rgb(fro"
    "m red r g b)','rgb(from red calc(r - 55) g b / 50%)','rgb(from rgb(51 102 153 / .4) b g r / alpha)','rgb(from red r g "
    "b / calc(alpha * .5))','hsl(from red calc(h + 120) s l)','hsl(from hsl(210 50% 50%) h s calc(l * .5))','hsl(from #08f "
    "h s calc(l + 10) / .5)','hwb(from red h w b)','lab(from lab(50 20 30) l a b)','lch(from lch(50 30 40) calc(l * .8) c h"
    ")','oklab(from oklab(.5 .1 -.1) l a b)','oklch(from oklch(.5 .1 120) l c calc(h + 90))','oklch(from var(--none, oklch("
    ".5 .1 120)) calc(l + .1) c h)','color(from red srgb r g b)','color(from color(display-p3 .5 .25 .75) display-p3 r g ca"
    "lc(b + .1))','color(from color(xyz .25 .5 .75) xyz x y z)','rgb(from currentcolor r g calc(b + 100))','rgb(from color("
    "srgb 1.2 0 0) r g b)','rgb(from red none g b)','rgb(from rgb(none 51 102) r g b)','rgb(from red 0 g b,1)','rgb(from re"
    "d r g x)','hsl(from red h s)','rgb(from color-mix(in srgb,red,blue) r g b)','rgb(from light-dark(red,blue) r g b)','rg"
    "b(from red r r r)','hsl(from red h 50% 50%)','rgb(from red 50% 51 b)','color-mix(in srgb,red calc(10% * 2),blue)','col"
    "or-mix(in oklch,oklch(calc(.5) .2 100),oklch(.5 .1 200) calc(50%))','light-dark(rgb(calc(9) 0 0),red)','color-mix(in s"
    "rgb,red calc(20 * 1),blue)','color(from red --x r g b)','rgb(from red r g b / none)','device-cmyk(0 1 0 0)','rgb(sign("
    "1px) 0 0)','hsl(from red none s l)','hsl(from gray calc(h + 200) 50% l)','hwb(from rgb(51 102 102 / none) h w b)','okl"
    "ch(from oklch(.5 .1 30) calc(l * 3) calc(c * -1) h)','rgb(50% 51 none)','rgb(1 2 3 / 200%)','rgb(1,2%,3)','hwb(1,2%,3%"
    ")','rgb(from rgb(from rgb(51 102 153) b g r) r g b)','color-mix(in srgb,rgb(from red b g r),red)','rgb(from color(srgb"
    " .5 .5 .5 / .2) r g b / calc(alpha + .1))','color(from hsl(120 100% 50%) srgb g r b / 30%)','hsl(from red calc(h + 1tu"
    "rn) s l)','hsl(from red calc(h * 1deg + 1turn) s l)','rgb(1 2 3 4)','rgb(1 2)'].forEach(function(v){p.style.color='';p"
    ".style.color=v;var f=/from|mix|dark/.test(v)&&p.style.color?'-':p.style.color;fetch('/api/mcl/'+(n++)+'?v='+encodeURIC"
    "omponent(v+'|'+f+'|'+k.color))});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
