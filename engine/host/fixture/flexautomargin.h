/* The flex auto margin document (`flexautomargin`): getComputedStyle's margins of flex items with `auto`
   margins, css-flexbox-1 §9.5 "Main-Axis Alignment" step 12 and §9.6 "Cross-Axis Alignment" step 13, on the
   vertical axis of a `row` and a `column` container and the horizontal axis of a `column` one, including items
   that overflow their line. One of test_forced.c's exploring documents (its TF_DOCS table). Each row reports
   margin-top/margin-bottom/margin-left/margin-right; Chrome for Testing 155.0.8059.84 gives every value
   expected. It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FLEXAUTOMARGIN_H
#define ENGINE_HOST_FIXTURE_FLEXAUTOMARGIN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FLEXAUTOMARGIN[] =
    "<!doctype html><html><body style=\"margin:0\">"
    "<div style=\"display:flex;height:50px\"><div id=a style=\"height:10px;width:5px;margin-top:auto\"></div>"
    "<div id=b style=\"height:10px;width:5px;margin:auto 0\"></div>"
    "<div id=c style=\"height:10px;width:5px;margin-bottom:auto;margin-top:4px\"></div></div>"
    "<div style=\"display:flex;height:20px\"><div id=d style=\"height:30px;width:5px;margin:auto 0\"></div>"
    "<div id=k style=\"height:30px;width:5px;margin-top:auto;margin-bottom:3px\"></div>"
    "<div id=l style=\"height:30px;width:5px;margin-top:2px;margin-bottom:auto\"></div></div>"
    "<div style=\"display:flex;flex-direction:column;height:60px;width:30px\">"
    "<div id=e style=\"height:10px;margin-top:auto\"></div><div id=f style=\"height:10px;margin-bottom:auto\"></div>"
    "<div id=m style=\"height:5px;width:40px;margin-left:auto\"></div>"
    "<div id=n style=\"height:5px;width:10px;margin:0 auto\"></div></div>"
    "<script>"
    "function M(i){var s=getComputedStyle(document.getElementById(i));"
    "return s.marginTop+'/'+s.marginBottom+'/'+s.marginLeft+'/'+s.marginRight;}"
    "fetch('/api/flexautomargin?a='+M('a')+'&b='+M('b')+'&c='+M('c')+'&d='+M('d')+'&k='+M('k')+'&l='+M('l')"
    "+'&e='+M('e')+'&f='+M('f')+'&m='+M('m')+'&n='+M('n'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
