/* Text in a font that is not its box's first (core/layout/line_box.c's lb_line_walk_face): how high its line is and where the
   baseline stands, by an image of a pixel at the end of the text. Under `line-height: normal` and stated ones, in spans of other
   sizes and alignments, wrapped, in one line of two and in a flex item. U+2764 is DejaVu Sans's, not Liberation Serif's.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_LINEFACE_H
#define ENGINE_HOST_FIXTURE_LINEFACE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_LINEFACE[] =
    "<!doctype html><html><head><style>body{margin:8px;font:16px Liberation Serif,DejaVu Sans}p{margin:0;width:300px}"
    "img{width:1px;height:1px}</style></head><body><div><p style=\"\">a<img></p></div><div><p style=\"\">a&#x2764;<im"
    "g></p></div><div><p style=\"\">&#x2764;<img></p></div><div><p style=\"font-size:24px\">a&#x2764;<img></p></div><"
    "div><p style=\"font-size:40px\">a&#x2764;<img></p></div><div><p style=\"font-size:13px\">a&#x2764;<img></p></div"
    "><div><p style=\"line-height:1.2\">a&#x2764;<img></p></div><div><p style=\"line-height:20px\">a&#x2764;<img></p>"
    "</div><div><p style=\"\">a<span style=\"font-size:10px\">&#x2764;</span><img></p></div><div><p style=\"\">a<span"
    " style=\"font-size:24px\">b&#x2764;</span>c<img></p></div><div><p style=\"line-height:20px\">a<span style=\"line"
    "-height:normal\">&#x2764;</span><img></p></div><div><p style=\"\">a<span style=\"line-height:10px\">&#x2764;</sp"
    "an><img></p></div><div><p style=\"\">a<sub>&#x2764;</sub><img></p></div><div><p style=\"\">a<span style=\"vertic"
    "al-align:top\">&#x2764;</span><img></p></div><div><p style=\"\">a<span style=\"vertical-align:-3px\">&#x2764;</s"
    "pan><img></p></div><div><p style=\"width:60px\">aaaa bbbb cc&#x2764; dddd<img></p></div><div><p style=\"\">a<spa"
    "n style=\"display:inline-block\">&#x2764;</span><img></p></div><div><p style=\"\"><b>a&#x2764;</b><i>&#x2764;</i"
    "><img></p></div><div><p style=\"font-family:DejaVu Sans,Liberation Serif\">a&#x2764;<img></p></div><div><p style"
    "=\"font-family:Liberation Mono,DejaVu Sans,Liberation Serif\">a&#x2764;<img></p></div><div><p style=\"white-spac"
    "e:pre\">a&#x2764;<br>b<img></p></div><div><p style=\"font-variant:small-caps\">a&#x2764;<img></p></div><div><p s"
    "tyle=\"display:flex\">a&#x2764;<img></p></div><div><p style=\"display:contents\">a&#x2764;<img></p></div><script"
    ">addEventListener('load',function(){var r=[].map.call(document.querySelectorAll('div'),function(d){var a=d.getBo"
    "undingClientRect(),b=d.querySelector('img').getBoundingClientRect();return Math.round(a.height*100)/100+'/'+Math"
    ".round((b.bottom-a.top)*100)/100});for(var i=0;i<r.length;i+=6)fetch('/api/lineface/'+i/6+'?v='+r.slice(i,i+6).j"
    "oin())})</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
