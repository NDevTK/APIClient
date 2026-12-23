/* The document of css-flexbox-1 §9.8's definite sizes and css-sizing-3 §5.2.1 on the block axis
   (core/layout/percentage_height.h): the boxes of percentage heights below stretched row items, flexed column items, both
   nested in each other, items of a wrapping container and a grid's areas, where the container's height is declared, comes
   from another item or stays indefinite. Chrome 159.0.8154.112's offsets, widths and heights in tenths.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PERCENTHEIGHT_H
#define ENGINE_HOST_FIXTURE_PERCENTHEIGHT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PERCENTHEIGHT[] =
    "<!doctype html><html><head><style>body{margin:0;font:16px/20px serif}.r{display:flex}.c{display:flex;flex-direction:colu"
    "mn}.g{display:grid}i{display:block;height:100%;width:20px}b{display:block;height:50%}.x{width:300px;margin-bottom:5px}</"
    "style></head><body><div class=\"r x\" id=a1 style=\"\"><div><i></i></div><div style=\"height:40px\">k</div></div><div class=\"r"
    " x\" id=a2 style=\"height:60px\"><div><i></i></div><div><b></b></div></div><div class=\"c x\" id=a3 style=\"height:60px\"><div>"
    "h</div><div style=\"flex:1\"><i></i></div></div><div class=\"c x\" id=a4 style=\"\"><div>h</div><div style=\"flex:1\"><i>t</i></"
    "div></div><div class=\"c x\" id=a5 style=\"min-height:60px\"><div>h</div><div style=\"flex:1\"><i>t</i></div></div><div class="
    "\"c x\" id=a6 style=\"height:80px\"><div>h</div><div class=c style=\"flex:1\"><div style=\"flex:1\"><i></i></div></div></div><di"
    "v class=\"c x\" id=a7 style=\"height:80px\"><div>h</div><div class=r style=\"flex:1\"><div><i></i></div></div></div><div class"
    "=\"g x\" id=a8 style=\"\"><div><i>t</i></div><div style=\"height:30px\"></div></div><div class=\"g x\" id=a9 style=\"grid-templat"
    "e-columns:1fr 1fr\"><div><i>t</i></div><div style=\"height:30px\"></div></div><div class=\"r x\" id=b1 style=\"flex-wrap:wrap\""
    "><div style=\"width:200px\"><i></i></div><div style=\"height:40px;width:200px\"></div><div><i></i></div><div style=\"height:3"
    "0px\"></div></div><div class=\"r x\" id=b2 style=\"align-items:center;height:50px\"><div><i>t</i></div></div><div class=\"r x\""
    " id=b3 style=\"\"><div><div style=\"min-height:100%\">m</div></div><div style=\"height:45px\"></div></div><div class=\"r x\" id="
    "b4 style=\"\"><div style=\"align-self:flex-start\"><i>t</i></div><div style=\"height:45px\"></div></div><div class=\"r x\" id=b5"
    " style=\"\"><div class=r><div><i></i></div></div><div style=\"height:45px\"></div></div><div class=\"r x\" id=b6 style=\"\"><div"
    " class=c><div>t</div><div style=\"flex:1\"><i></i></div></div><div style=\"height:45px\"></div></div><div class=\"r x\" id=b7 "
    "style=\"\"><div><i><u style=\"display:block;height:50%\"></u></i></div><div style=\"height:45px\"></div></div><div class=\"c x\""
    " id=b8 style=\"height:60px\"><div style=\"height:30px\"><i></i></div><div style=\"flex:0 0 20px\"><i></i></div></div><div clas"
    "s=\"c x\" id=b9 style=\"\"><div style=\"flex:0 0 20px\"><i></i></div></div><div class=\"r x\" id=c1 style=\"\"><div><img width=10 "
    "height=10 style=\"height:100%\"></div><div style=\"height:45px\"></div></div><div class=\"r x\" id=c2 style=\"\"><div><span><i>q"
    "</i></span></div><div style=\"height:45px\"></div></div><div class=\"g x\" id=c3 style=\"height:70px;grid-template-rows:20px "
    "1fr\"><div><i></i></div><div class=r><div><i></i></div></div></div><div class=\"r x\" id=c4 style=\"\"><div style=\"padding:5p"
    "x;border:1px solid\"><i style=\"overflow:auto\"></i></div><div style=\"height:45px\"></div></div><div class=\"r x\" id=c5 style"
    "=\"height:50px\"><div style=\"display:contents\"><div><i></i></div></div></div><div class=\"c x\" id=c6 style=\"\"><div style=\"h"
    "eight:30px\"><i></i></div></div><div class=\"r x\" id=c7 style=\"\"><div><i style=\"max-height:50%\">t<br>t</i></div><div style"
    "=\"height:45px\"></div></div><div class=\"r x\" id=c8 style=\"\"><div><div style=\"float:left;height:100%\">f</div></div><div st"
    "yle=\"height:45px\"></div></div><div class=x id=c9 style=\"position:relative;height:40px\"><div class=c style=\"position:abso"
    "lute;top:0;bottom:0\"><div style=\"flex:1\"><i></i></div></div></div>"
    "<script>"
    "var o=[],U='/api/pch/';function r(v){return Math.round(v*10)/10}document.querySelectorAll('.x').forEach(function(x){var "
    "t=x.getBoundingClientRect().top;fetch(U+x.id+'?v='+encodeURIComponent([x].concat([].slice.call(x.querySelectorAll('*')))"
    ".map(function(e){var q=e.getBoundingClientRect();return e.localName+[r(q.top-t),r(q.width),r(q.height)].join(',')}).join"
    "(' ')))});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
