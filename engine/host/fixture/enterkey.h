/* The enter key document: what Enter and Space do to the focused control. Each case focuses an element, takes the keys the
   host hands and asks for its address with the events they made. HTML §4.10.22.2 Implicit submission and §6.6.4 Processing
   model's `change` are read, and the clicks a platform's keys make. The values are Chrome 159.0.8154.112's for this page's
   own bytes under the same keys.
   One of test_forced.c's exploring documents (its TF_DOCS table), run as the person's world. It ends with TF_CANVAS_INK,
   which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ENTERKEY_H
#define ENGINE_HOST_FIXTURE_ENTERKEY_H
#include "fixture/person_keys.h"
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ENTERKEY[] =
    "<!doctype html><html><body>"
    "<form><input id=a><button id=ab>x</button></form><form><input id=b></form><form><input id=c><input></form>"
    "<form><input id=d><button disabled>x</button><button>y</button></form>"
    "<form><input id=e type=checkbox><button disabled>x</button><button id=eb>y</button></form>"
    "<form><input id=f readonly><button id=fb>x</button></form>"
    "<form><input id=g required><button id=gb>x</button></form>"
    "<form><input id=h type=search></form><button id=i>b</button><a id=j href='#q'>l</a>"
    "<details><summary id=k>s</summary>t</details><input id=l><input id=m><textarea id=n></textarea>"
    "<input id=o type=radio name=r checked>"
    "<script>"
    "var ekL=[],ekN=0,ekC=0,"
    "ekK=[['a','x','Enter'],['b','Enter'],['c','Enter'],['d','Enter'],['e','Enter'],['e','Space'],['f','Enter'],['g','Enter'],"
    "['h','x','Enter'],['i','Enter'],['i','Space'],['j','Enter'],['k','Space'],['l','x','Backspace','Enter'],['m','x','Tab'],"
    "['n','x','Enter','Tab'],['o','Space']];"
    "'keypress beforeinput input change click submit invalid search blur'.split(' ').forEach(function(t){"
    "addEventListener(t,function(e){var v=t+'@'+(e.target.id||e.target.nodeName);"
    "if(t==='click')v+='.'+[e.constructor.name,e.isTrusted,e.detail,e.pointerId].join('.');"
    "if(t==='submit'){v+='.'+(e.submitter&&e.submitter.id);e.preventDefault()}"
    "if(e.inputType)v+='.'+e.inputType;ekL.push(v)},true)});"
    "function ekGo(){ekN=0;document.getElementById(ekK[ekC][0]).focus();ekL=[]}"
    TF_PERSON_KEYS_JS("ek")
    "addEventListener('keyup',function(){setTimeout(function(){if(++ekN>=ekK[ekC].length-1){"
    "fetch('/api/ek/'+ekC+'?v='+ekL.join('_'));if(++ekC<ekK.length)ekGo()}tfNext()},40)});"
    "addEventListener('load',function(){ekGo();tfNext()});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The keys of the page's list, in its order. */
static const char *const ENTERKEY_KEYS[] = {
    "x", "Enter", "Enter", "Enter", "Enter", "Enter", "Space", "Enter", "Enter", "x", "Enter", "Enter", "Space", "Enter",
    "Space", "x", "Backspace", "Enter", "x", "Tab", "x", "Enter", "Tab", "Space",
};

#endif
