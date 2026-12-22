/* The form control box document: HTML §15.5 "Form controls" and §15.4.1 "Embedded content"'s iframe border, each element's
   offset and client boxes under one stated font as Chrome for Testing 159.0.8154.112 answers them, for the boxes
   core/paint/native_theme.h's parts and core/layout/control_text.h's lines are placed in.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CONTROLPAINT_H
#define ENGINE_HOST_FIXTURE_CONTROLPAINT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CONTROLPAINT[] =
    "<!doctype html><html><body><style>*{font:15px Liberation Sans}body{margin:0}</style><div id=d></div><scr"
    "ipt>"
    "function bx(h){var d=document.getElementById('d'),e;d.innerHTML=h;e=d.firstChild;return[e.offsetWidth,e."
    "offsetHeight,e.clientWidth,e.clientHeight,e.clientLeft].join()}"
    "var d=document.getElementById('d');function ck(k,t){fetch('/api/cp/'+k+'?v='+t.join('_'))}"
    "ck('iframe',[bx('<iframe>'),bx('<iframe frameborder=0>'),bx('<iframe frameborder=1>'),bx('<iframe frameb"
    "order=no>'),bx('<iframe style=\"border-width:5px\">'),(bx('<iframe>'),getComputedStyle(d.firstChild).borde"
    "rTopStyle),(bx('<iframe width=100 height=50>'))]);"
    "ck('fields',[bx('<input value=a>'),bx('<input placeholder=a>'),bx('<input type=password value=abc>'),bx("
    "'<input size=5>'),bx('<textarea>abc</textarea>'),bx('<textarea rows=3 cols=5>a b c d e f g h</textarea>'"
    ")]);"
    "ck('marks',[bx('<input type=checkbox>'),bx('<input type=radio checked>'),bx('<input type=checkbox style="
    "\"width:30px;height:20px\">')]);"
    "ck('labels',[bx('<input type=submit value=Go>'),bx('<button>Go</button>'),bx('<select><option>one<option"
    ">three</select>')]);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
