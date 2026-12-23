/* The number parse document (`parsenum`): ECMA-262 §19.2.5 parseInt ( string, radix ) and §19.2.4 parseFloat
   ( string ) over a string holding the viewport's width, whose example is the display's. Each result carries the Number
   the real parse makes of the example, and three parses of one string are three values: the branch over parseInt(s)
   decides neither the one over parseFloat(s) nor the one over parseInt(s, 16). One of test_forced.c's exploring
   documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PARSENUM_H
#define ENGINE_HOST_FIXTURE_PARSENUM_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PARSENUM[] =
    "<!doctype html><html><body><script>"
    "var s=innerWidth+'.5px';"
    "fetch('/api/parsenum/value?i='+parseInt(s)+'&f='+parseFloat(s)+'&x='+parseInt(s,16));"
    "fetch('/api/parsenum/own?v='+parseInt({toString:function(){return s}}));"
    "var a=parseInt(s)===1280?'1':'0',b=parseFloat(s)===1280?'1':'0',c=parseInt(s,16)===1280?'1':'0';"
    "fetch('/api/parsenum/arms?v='+a+b+c);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
