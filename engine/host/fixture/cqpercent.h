/* Percentage heights whose rule a query container gives, below flex and grid items (core/layout/percentage_height.h): the
 * container's own size is what its flex lines compute, so sizing them reads nothing below it, and the layout that follows
 * resolves the percentages (css-flexbox-1 §9.8 "Definite and Indefinite Sizes", CSS Conditional 5 §5.1 "Creating Query
 * Containers: the container-type property"). Chrome 159.0.8154.112's offsets, widths and heights in tenths.
 * One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
 * before including it. */
#ifndef ENGINE_HOST_FIXTURE_CQPERCENT_H
#define ENGINE_HOST_FIXTURE_CQPERCENT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CQPERCENT[] =
    "<!doctype html><html><head><style>body{margin:0;font:16px/20px serif}.r{display:flex}.c{display:flex;flex-direction:co"
    "lumn}.g{display:grid}.x{width:300px;margin-bottom:5px}.q{container-type:inline-size}.s{container-type:size}i,b{display"
    ":block;width:20px}i{height:10px}b{height:7px}@container (width>50px){i{height:100%;width:30px}}@container (height>25px"
    "){b{height:50%;width:40px}}</style></head><body><div class=\"r x\" id=a1><div class=q style=\"flex:1\"><i>t</i></div><"
    "div style=\"width:100px;height:45px\"></div></div><div class=\"r x\" id=a2><div style=\"flex:1\"><div class=q style=\""
    "height:100%\"><i>t</i></div></div><div style=\"width:100px;height:45px\"></div></div><div class=\"r x\" id=a3 style=\""
    "height:60px\"><div class=q style=\"flex:1\"><i></i></div><div class=q style=\"flex:1\"><div style=\"height:50%\"></div"
    "></div></div><div class=\"c x\" id=a4 style=\"height:90px\"><div>h</div><div class=q style=\"flex:1\"><i></i></div></d"
    "iv><div class=\"c x\" id=a5><div>h</div><div class=q style=\"flex:1\"><i>t</i></div></div><div class=\"r x\" id=a6 sty"
    "le=\"height:60px\"><div class=s style=\"flex:1\"><b></b><i></i></div><div style=\"width:40px\"></div></div><div class="
    "\"c x\" id=a7 style=\"height:60px\"><div class=s style=\"flex:1\"><b></b><i></i></div><div style=\"height:10px\"></div"
    "></div><div class=\"r x\" id=a8 style=\"flex-wrap:wrap\"><div class=q style=\"width:200px\"><i>t</i></div><div style="
    "\"width:100px;height:45px\"></div><div class=q style=\"flex:1\"><i>u</i></div></div><div class=\"c x\" id=a9 style=\"h"
    "eight:80px\"><div class=r style=\"flex:1\"><div class=c style=\"flex:1\"><div class=q style=\"flex:1\"><i></i></div></"
    "div><div class=s style=\"width:60px\"><b></b></div></div></div><div class=\"r x\" id=b1><div class=g style=\"flex:1\">"
    "<div class=q><i>t</i></div></div><div style=\"height:45px\"></div></div><div class=\"g x\" id=b2 style=\"grid-template"
    "-columns:1fr 1fr\"><div class=q><i>t</i></div><div style=\"height:30px\"></div></div><div class=\"c x\" id=b3 style=\""
    "align-items:center;height:70px\"><div class=q style=\"width:50%;flex:1\"><i></i></div></div><div class=\"r x\" id=b4 s"
    "tyle=\"width:fit-content\"><div class=q style=\"min-width:80px\"><i>t</i></div><div style=\"width:20px;height:40px\"><"
    "/div></div><div class=\"r x\" id=b5><div class=q style=\"flex:1\"><img width=10 height=10 style=\"height:100%\"></div>"
    "<div style=\"height:45px\"></div></div><div class=\"r x\" id=b6 style=\"align-items:flex-end;height:50px\"><div class="
    "q style=\"flex:2\"><i>t</i></div><div class=q style=\"flex:1;align-self:stretch\"><i></i></div></div>"
    "<script>"
    "var U='/api/cqp/';function r(v){return Math.round(v*10)/10}document.querySelectorAll('.x').forEach(function(x){var t=x"
    ".getBoundingClientRect().top;fetch(U+x.id+'?v='+encodeURIComponent([x].concat([].slice.call(x.querySelectorAll('*')))."
    "map(function(e){var q=e.getBoundingClientRect();return e.localName+[r(q.top-t),r(q.width),r(q.height)].join(',')}).joi"
    "n(' ')))});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
