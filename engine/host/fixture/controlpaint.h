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
    "var d=document.getElementById('d');function ck(k,t){var b=[],i;for(i=0;i<t.length;i+=2)if(t[i]!==t[i+1])"
    "b.push(i/2+'@'+t[i]+'=>'+t[i+1]);fetch('/api/cp/'+k+'?v='+(b.length?'BAD:'+b.join(';'):'OK'+t.length/2))"
    "}"
    "ck('iframe',[bx('<iframe>'),'304,154,300,150,2',bx('<iframe frameborder=0>'),'300,150,300,150,0',bx('<if"
    "rame frameborder=1>'),'304,154,300,150,2',bx('<iframe frameborder=no>'),'300,150,300,150,0',bx('<iframe "
    "style=\"border-width:5px\">'),'310,160,300,150,5',(bx('<iframe>'),getComputedStyle(d.firstChild).borderTop"
    "Style),'inset',(bx('<iframe width=100 height=50>')),'104,54,100,50,2']);"
    "ck('fields',[bx('<input value=a>'),'207,23,199,19,4',bx('<input placeholder=a>'),'207,23,199,19,4',bx('<"
    "input type=password value=abc>'),'207,23,199,19,4',bx('<input size=5>'),'72,23,64,19,4',bx('<textarea>ab"
    "c</textarea>'),'201,40,199,38,1',bx('<textarea rows=3 cols=5>a b c d e f g h</textarea>'),'66,57,64,55,1"
    "']);"
    "ck('marks',[bx('<input type=checkbox>'),'13,13,13,13,0',bx('<input type=radio checked>'),'13,13,13,13,0'"
    ",bx('<input type=checkbox style=\"width:30px;height:20px\">'),'30,20,30,20,0']);"
    "ck('labels',[bx('<input type=submit value=Go>'),'36,23,32,19,2',bx('<button>Go</button>'),'36,23,32,19,2"
    "',bx('<select><option>one<option>three</select>'),'57,21,55,19,1']);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
