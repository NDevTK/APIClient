/* The until-found document (`untilfound`): HTML §15.3.1 "Hidden elements"' `hidden=until-found`, whose elements keep their boxes and
   skip their contents (core/layout/containment.h): none of them has the size of what is in it, in block, grid and max-content
   layout. The answers are Chrome 159.0.8154.112's. One of test_forced.c's exploring documents (its TF_DOCS table).
   It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_UNTILFOUND_H
#define ENGINE_HOST_FIXTURE_UNTILFOUND_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_UNTILFOUND[] =
    "<!doctype html><html><head><style>body{margin:0;width:400px}p{margin:0;height:900px}.g{display:grid}</style></head><body>"
    "<div id=a hidden=until-found><p>one</p></div><div id=b hidden=UNTIL-FOUND class=g><p>two</p></div>"
    "<div id=c hidden=until-found style=\"height:40px;border:1px solid\"><p>three</p></div><div style=\"width:max-content\"><div id=d hidden=until-found><p style=\"width:80px\">w</p></div></div>"
    "<div class=g style=\"grid-template-columns:auto auto\"><div id=e hidden=until-found class=g style=\"grid-column:1/3;grid-template-columns:subgrid\"><p>x</p><p>y</p></div></div>"
    "<div id=z style=\"height:10px\">end</div>"
    "<script>onload=()=>{const $=(i)=>document.getElementById(i),h=(i)=>$(i).offsetHeight;const at=document.elementFromPoint(10,300);\n"
    "const s='a='+h('a')+'&b='+h('b')+'&c='+h('c')+'&d='+$('d').offsetWidth+'&e='+h('e')+'&z='+$('z').offsetTop+'&s='+document.body.offsetHeight+'&at='+at.tagName;$('a').hidden=false;"
    "fetch('/api/untilfound?'+s+'&n='+h('a'))}</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
