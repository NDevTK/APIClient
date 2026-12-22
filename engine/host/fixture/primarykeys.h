/* The PRIMARY document: what a person selects with the mouse and the keys goes to X11's PRIMARY, and the middle button puts it
   in where it is pressed; and where a press of the other two buttons leaves the caret. Each case states after each act the
   active element, the fields' values and selections, the host's markup, the document's selection and the events. The values are
   Chrome 159.0.8154.112's for this page's own bytes under the same acts.
   One of test_forced.c's exploring documents (its TF_DOCS table), run as the person's world. It ends with TF_CANVAS_INK,
   which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PRIMARYKEYS_H
#define ENGINE_HOST_FIXTURE_PRIMARYKEYS_H
#include "fixture/person_keys.h"
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* A function of a case's list is run where it stands between two acts. */
static const char HTML_PRIMARYKEYS[] =
    "<!doctype html><html><meta charset=utf-8><style>body{margin:0;font:16px/20px Arial}#t{height:20px}"
    "#h>*{box-sizing:border-box;position:absolute;left:0;width:200px;height:24px;font:16px Arial}#i{top:40px}#a{top:80px;height:60px}"
    "#e{top:160px}#r{top:200px}#l{top:240px}#p{top:280px}</style><body><div id=t>hello world text</div><div id=h></div>"
    "<script>var M='<input id=i value=\"abcdef ghi\"><textarea id=a>one two</textarea><div id=e contenteditable>rich</div>"
    "<input id=r readonly value=ro><a id=l href=\"#z\">link</a><input id=p type=password value=secret>';"
    "var I=function(k){return document.getElementById(k)},pkL=[],pkO=[],pkN=0,pkC=0,"
    "pkD=['MouseDown 0,10','MouseMove 20,10','MouseMove 38,10','MouseUp 38,10'],"
    "pkM=function(x,y){return ['MiddleDown '+x+','+y,'MiddleUp '+x+','+y]},pkR=function(x,y){return ['RightDown '+x+','+y,'RightUp '+x+','+y]},"
    "pkF=function(t){return function(){addEventListener(t,function(e){e.preventDefault()},{once:true})}},pkK=["
    "pkD.concat(pkM(30,52)),pkD.concat(pkM(30,95)),pkD.concat(pkM(150,170)),pkD.concat(pkM(5,212)),pkD.concat(pkM(300,300)),"
    "pkD.concat(pkM(5,250)),pkD.concat([function(){I('i').focus();I('i').setSelectionRange(1,3)}],pkM(30,95)),"
    "[function(){I('a').focus()},'End','Shift+ArrowLeft','Shift+ArrowLeft'].concat(pkM(30,52)),"
    "['MouseDown 20,10','MouseUp 20,10','MouseDown 20,10,2','MouseUp 20,10'].concat(pkM(30,52)),"
    "[function(){I('i').focus()},'Control+a'].concat(pkM(30,95)),pkD.concat([function(){I('p').focus()},'Control+a'],pkM(30,52)),"
    "pkD.concat([pkF('mouseup')],pkM(30,52)),pkD.concat([pkF('mousedown')],pkM(30,52)),pkD.concat([pkF('auxclick')],pkM(30,52)),"
    "pkD.concat(pkM(20,10)),pkR(50,10),pkR(30,52),pkR(30,170),pkR(5,250),pkD.concat(pkR(20,10),pkR(100,10)),"
    "[function(){I('i').select()}].concat(pkR(30,52))];"
    "'mousedown mouseup auxclick contextmenu focus select selectstart selectionchange beforeinput input paste'.split(' ').forEach("
    "function(t){addEventListener(t,function(e){if(t==='contextmenu')e.preventDefault();"
    "pkL[t+'@'+pkI(e.target)+(t==='paste'?'='+e.clipboardData.getData('text'):e.inputType?'.'+e.inputType:'')]=1},true)});"
    "function pkI(n){return n===document?'doc':n.id||(n.nodeType===3?'#'+pkI(n.parentNode):n.nodeName)}"
    "function pkS(){var s=getSelection(),i=I('i'),a=I('a');return document.activeElement.id+'!'+i.value+'.'+i.selectionStart+'-'+i.selectionEnd+"
    "'!'+a.value+'.'+a.selectionStart+'-'+a.selectionEnd+'!'+I('e').innerHTML+'!'+(s.anchorNode?pkI(s.anchorNode)+s.anchorOffset+'-'+s.focusOffset:'none')}"
    "function pkGo(){I('h').innerHTML=M;getSelection().removeAllRanges();if(document.activeElement)document.activeElement.blur();"
    "pkO=[];pkN=0;setTimeout(function(){pkL={};pkNext()},40)}"
    "function pkNext(){var k=pkK[pkC];if(typeof k[pkN]==='function'){k[pkN++]();return setTimeout(function(){pkL={};pkNext()},40)}"
    "if(pkN<k.length)return tfNext();fetch('/api/primary/'+pkC+'?v='+encodeURIComponent(pkO.join('_')));if(++pkC<pkK.length)pkGo()}"
    "function pkOn(e){var m=/(Down|Move|Up) (\\d+)/.exec(pkK[pkC]&&pkK[pkC][pkN]);if(e.type!==(m?'mouse'+m[1].toLowerCase():'keyup')||"
    "(m&&e.clientX!==+m[2])||e.key==='Shift'||e.key==='Control')return;setTimeout(function(){"
    "pkO.push(pkS()+Object.keys(pkL).sort().map(function(t){return '|'+t}).join(''));pkL={};pkN++;pkNext()},60)}"
    "'keyup mousedown mousemove mouseup'.split(' ').forEach(function(t){addEventListener(t,pkOn,true)});"
    TF_PERSON_KEYS_JS("primary")
    "addEventListener('load',pkGo);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The keys of the page's list, in its order. */
static const char *const PRIMARYKEYS_ACTS[] = {
    "MouseDown 0,10", "MouseMove 20,10", "MouseMove 38,10", "MouseUp 38,10", "MiddleDown 30,52", "MiddleUp 30,52",
    "MouseDown 0,10", "MouseMove 20,10", "MouseMove 38,10", "MouseUp 38,10", "MiddleDown 30,95", "MiddleUp 30,95",
    "MouseDown 0,10", "MouseMove 20,10", "MouseMove 38,10", "MouseUp 38,10", "MiddleDown 150,170", "MiddleUp 150,170",
    "MouseDown 0,10", "MouseMove 20,10", "MouseMove 38,10", "MouseUp 38,10", "MiddleDown 5,212", "MiddleUp 5,212",
    "MouseDown 0,10", "MouseMove 20,10", "MouseMove 38,10", "MouseUp 38,10", "MiddleDown 300,300", "MiddleUp 300,300",
    "MouseDown 0,10", "MouseMove 20,10", "MouseMove 38,10", "MouseUp 38,10", "MiddleDown 5,250", "MiddleUp 5,250",
    "MouseDown 0,10", "MouseMove 20,10", "MouseMove 38,10", "MouseUp 38,10", "MiddleDown 30,95", "MiddleUp 30,95",
    "End", "Shift+ArrowLeft", "Shift+ArrowLeft", "MiddleDown 30,52", "MiddleUp 30,52", "MouseDown 20,10",
    "MouseUp 20,10", "MouseDown 20,10,2", "MouseUp 20,10", "MiddleDown 30,52", "MiddleUp 30,52", "Control+a",
    "MiddleDown 30,95", "MiddleUp 30,95", "MouseDown 0,10", "MouseMove 20,10", "MouseMove 38,10", "MouseUp 38,10",
    "Control+a", "MiddleDown 30,52", "MiddleUp 30,52", "MouseDown 0,10", "MouseMove 20,10", "MouseMove 38,10",
    "MouseUp 38,10", "MiddleDown 30,52", "MiddleUp 30,52", "MouseDown 0,10", "MouseMove 20,10", "MouseMove 38,10",
    "MouseUp 38,10", "MiddleDown 30,52", "MiddleUp 30,52", "MouseDown 0,10", "MouseMove 20,10", "MouseMove 38,10",
    "MouseUp 38,10", "MiddleDown 30,52", "MiddleUp 30,52", "MouseDown 0,10", "MouseMove 20,10", "MouseMove 38,10",
    "MouseUp 38,10", "MiddleDown 20,10", "MiddleUp 20,10", "RightDown 50,10", "RightUp 50,10", "RightDown 30,52",
    "RightUp 30,52", "RightDown 30,170", "RightUp 30,170", "RightDown 5,250", "RightUp 5,250", "MouseDown 0,10",
    "MouseMove 20,10", "MouseMove 38,10", "MouseUp 38,10", "RightDown 20,10", "RightUp 20,10", "RightDown 100,10",
    "RightUp 100,10", "RightDown 30,52", "RightUp 30,52",
};

#endif
