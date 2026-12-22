/* The document of the inputs made of parts (core/layout/input_part_size.h): each control's width and height and its baseline
   from its top border edge, under one stated font and in the states that change them, as Chrome for Testing
   159.0.8154.112 answers them.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_INPUTPARTS_H
#define ENGINE_HOST_FIXTURE_INPUTPARTS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_INPUTPARTS[] =
    "<!doctype html><html><body><style>*{font:15px/20px Liberation Sans}body{margin:0}</style><div id=d></div"
    "><script>"
    "function bx(h){var d=document.getElementById('d'),e,r,b;d.innerHTML='<span style=\"display:inline-block;w"
    "idth:5px;height:0\"></span>'+h;e=d.lastChild;r=e.getBoundingClientRect();b=d.firstChild.getBoundingClient"
    "Rect().bottom;return[r.width,r.height,b-r.top].join()}"
    "var d=document.getElementById('d');function ck(k,t){fetch('/api/ipart/'+k+'?v='+t.join('_'))}"
    "ck('plain',[bx('<input type=range>'),bx('<input type=color>'),bx('<input type=file>'),bx('<input type=da"
    "te>'),bx('<input type=time>'),bx('<input type=datetime-local>'),bx('<input type=month>'),bx('<input type"
    "=week>')]);"
    "ck('tall',[bx('<input type=range style=\"height:60px\">'),bx('<input type=color style=\"height:60px\">'),bx("
    "'<input type=file style=\"height:60px\">'),bx('<input type=date style=\"height:60px\">'),bx('<input type=tim"
    "e style=\"height:60px\">'),bx('<input type=datetime-local style=\"height:60px\">'),bx('<input type=month sty"
    "le=\"height:60px\">'),bx('<input type=week style=\"height:60px\">')]);"
    "ck('big',[bx('<input type=range style=\"font-size:30px\">'),bx('<input type=color style=\"font-size:30px\">'"
    "),bx('<input type=file style=\"font-size:30px\">'),bx('<input type=date style=\"font-size:30px\">'),bx('<inp"
    "ut type=time style=\"font-size:30px\">'),bx('<input type=datetime-local style=\"font-size:30px\">'),bx('<inp"
    "ut type=month style=\"font-size:30px\">'),bx('<input type=week style=\"font-size:30px\">')]);"
    "ck('line',[bx('<input type=range style=\"line-height:40px\">'),bx('<input type=color style=\"line-height:40"
    "px\">'),bx('<input type=file style=\"line-height:40px\">'),bx('<input type=date style=\"line-height:40px\">')"
    ",bx('<input type=time style=\"line-height:40px\">'),bx('<input type=datetime-local style=\"line-height:40px"
    "\">'),bx('<input type=month style=\"line-height:40px\">'),bx('<input type=week style=\"line-height:40px\">')]"
    ");"
    "ck('own',[bx('<input type=range style=\"font:13.333px monospace\">'),bx('<input type=color style=\"font:13."
    "333px monospace\">'),bx('<input type=file style=\"font:13.333px monospace\">'),bx('<input type=date style=\""
    "font:13.333px monospace\">'),bx('<input type=time style=\"font:13.333px monospace\">'),bx('<input type=date"
    "time-local style=\"font:13.333px monospace\">'),bx('<input type=month style=\"font:13.333px monospace\">'),b"
    "x('<input type=week style=\"font:13.333px monospace\">')]);"
    "ck('width',[bx('<input type=range style=\"width:80px\">'),bx('<input type=color style=\"width:80px\">'),bx('"
    "<input type=file style=\"width:80px\">'),bx('<input type=color style=\"width:auto;height:auto\">')]);"
    "ck('step',[bx('<input type=time step=1>'),bx('<input type=time step=30>'),bx('<input type=time step=60>'"
    "),bx('<input type=time step=.5>'),bx('<input type=time step=any>'),bx('<input type=time min=00:00:01>'),"
    "bx('<input type=time value=10:00:05>'),bx('<input type=time value=10:00:05.5>'),bx('<input type=time val"
    "ue=10:00>'),bx('<input type=datetime-local value=2020-01-01T10:00:05>')]);"
    "ck('year',[bx('<input type=date max=2020-12-30>'),bx('<input type=month max=2020-12>'),bx('<input type=d"
    "ate value=2020-01-01>')]);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
