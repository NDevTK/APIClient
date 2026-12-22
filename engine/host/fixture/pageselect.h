/* The page selection document: what a person selects in a page's own text with the mouse and the keys, and what they copy of
   it. Each case states after each act the document's selection, by the ids of its points' elements and their offsets, its
   text and the events; a paste after a copy states what the clipboard holds. The values are Chrome 159.0.8154.112's for this
   page's own bytes under the same acts.
   One of test_forced.c's exploring documents (its TF_DOCS table), run as the person's world. It ends with TF_CANVAS_INK,
   which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PAGESELECT_H
#define ENGINE_HOST_FIXTURE_PAGESELECT_H
#include "fixture/person_keys.h"
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PAGESELECT[] =
    "<!doctype html><html><meta charset=utf-8><style>body{margin:0;font:16px/20px Arial}p,ul{margin:0}#c{margin:10px 0}"
    "#d{width:100px}</style><body>"
    "<p id=a>one two <b id=bb>bold</b> three</p><p id=c>line one<br>line   two is long &amp; x</p>"
    "<div id=d>aaa bbb ccc ddd eee fff</div><div id=u style='user-select:none'>nosel</div>"
    "<ul id=l><li id=l1>it1<li id=l2>it2</ul><p><a id=k href='#x'>link text</a> <button id=bt>Btn</button></p>"
    "<pre id=q style='margin:0;font:16px/20px Arial'>pre  1\n pre2</pre><p id=z>last</p>"
    "<script>"
    "var D='MouseDown ',M='MouseMove ',U='MouseUp ',S='Shift+',C='Control+',psL={},psO=[],psN=0,psC=0,psK=["
    "[D+'30,10',U+'30,10'],[D+'70,10',U+'70,10'],[D+'300,10',U+'300,10'],"
    "[D+'40,10',U+'40,10',D+'40,10,2',U+'40,10',D+'40,10,3',U+'40,10',C+'c',C+'v'],[D+'300,10',U+'300,10',D+'300,10,2',U+'300,10'],"
    "[D+'20,40',U+'20,40',D+'20,40,2',U+'20,40',D+'20,40,3',U+'20,40'],"
    "[D+'30,10',M+'60,10',M+'40,62',U+'40,62',C+'c',C+'v'],[D+'40,62',M+'60,10',M+'30,10',U+'30,10'],"
    "[D+'30,10',M+'60,10',M+'40,115',U+'40,115',C+'c',C+'v'],[D+'30,10',M+'60,10',M+'20,270',U+'20,270',C+'c',C+'v'],"
    "[D+'40,10',U+'40,10',D+'40,10,2',M+'60,10',M+'100,10',U+'100,10'],"
    "[D+'40,10',U+'40,10',D+'40,10,2',U+'40,10',D+'40,10,3',M+'40,62',U+'40,62',C+'c',C+'v'],"
    "[C+'a',C+'c',C+'v'],[D+'30,10',U+'30,10',S+D+'100,10',S+U+'100,10',S+'ArrowRight',C+S+'ArrowRight',S+'ArrowLeft',C+S+'ArrowLeft'],"
    "[D+'30,10',M+'60,10',M+'100,10',U+'100,10',D+'60,10',U+'60,10'],[D+'10,140',U+'10,140'],[D+'10,193',U+'10,193'],[D+'80,193',U+'80,193'],"
    "[D+'20,250',U+'20,250',D+'20,250,2',U+'20,250',D+'20,250,3',U+'20,250'],"
    "[D+'100,40',M+'60,44',M+'60,60',U+'60,60',S+'ArrowLeft',S+'ArrowLeft'],"
    "[D+'59,10',M+'90,10',U+'90,10'],[D+'90,10',M+'59,10',U+'59,10'],[D+'10,210',M+'60,230',U+'60,230',C+'c',C+'v']];"
    "'select selectionchange selectstart copy paste'.split(' ').forEach(function(t){addEventListener(t,function(e){"
    "psL[t+'@'+(e.target.nodeType===3?'#':'')+(psI(e.target))+(t==='paste'?'='+e.clipboardData.getData('text'):'')]=1},true)});"
    "function psI(n){return n===document?'doc':n.id||(n.nodeType===3?psI(n.parentNode):n.nodeName)}"
    "function psS(){var s=getSelection();if(!s.anchorNode)return 'none';return [s.anchorNode,s.focusNode].map(function(n,i){"
    "return (n.nodeType===3?'#'+[].indexOf.call(n.parentNode.childNodes,n):'')+psI(n)+(i?s.focusOffset:s.anchorOffset)}).join('-')+"
    "s.direction[0]}"
    "function psGo(){getSelection().removeAllRanges();psO=[];psN=0;setTimeout(function(){psL={};tfNext()},40)}"
    "function psOn(e){if(e.key==='Shift'||e.key==='Control')return;setTimeout(function(){"
    "psO.push(psS()+Object.keys(psL).sort().map(function(t){return '.'+t}).join(''));psL={};if(++psN<psK[psC].length)return tfNext();"
    "fetch('/api/ps/'+psC+'?v='+encodeURIComponent(psO.join('_')));if(++psC<psK.length)psGo()},40)}"
    "'keyup mousedown mousemove mouseup'.split(' ').forEach(function(t){addEventListener(t,psOn,true)});"
    TF_PERSON_KEYS_JS("ps")
    "addEventListener('load',psGo);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The keys of the page's list, in its order. */
static const char *const PAGESELECT_ACTS[] = {
    "MouseDown 30,10", "MouseUp 30,10", "MouseDown 70,10", "MouseUp 70,10", "MouseDown 300,10", "MouseUp 300,10",
    "MouseDown 40,10", "MouseUp 40,10", "MouseDown 40,10,2", "MouseUp 40,10", "MouseDown 40,10,3", "MouseUp 40,10",
    "Control+c", "Control+v", "MouseDown 300,10", "MouseUp 300,10", "MouseDown 300,10,2", "MouseUp 300,10",
    "MouseDown 20,40", "MouseUp 20,40", "MouseDown 20,40,2", "MouseUp 20,40", "MouseDown 20,40,3", "MouseUp 20,40",
    "MouseDown 30,10", "MouseMove 60,10", "MouseMove 40,62", "MouseUp 40,62", "Control+c", "Control+v",
    "MouseDown 40,62", "MouseMove 60,10", "MouseMove 30,10", "MouseUp 30,10", "MouseDown 30,10", "MouseMove 60,10",
    "MouseMove 40,115", "MouseUp 40,115", "Control+c", "Control+v", "MouseDown 30,10", "MouseMove 60,10",
    "MouseMove 20,270", "MouseUp 20,270", "Control+c", "Control+v", "MouseDown 40,10", "MouseUp 40,10",
    "MouseDown 40,10,2", "MouseMove 60,10", "MouseMove 100,10", "MouseUp 100,10", "MouseDown 40,10", "MouseUp 40,10",
    "MouseDown 40,10,2", "MouseUp 40,10", "MouseDown 40,10,3", "MouseMove 40,62", "MouseUp 40,62", "Control+c",
    "Control+v", "Control+a", "Control+c", "Control+v", "MouseDown 30,10", "MouseUp 30,10", "Shift+MouseDown 100,10",
    "Shift+MouseUp 100,10", "Shift+ArrowRight", "Control+Shift+ArrowRight", "Shift+ArrowLeft",
    "Control+Shift+ArrowLeft", "MouseDown 30,10", "MouseMove 60,10", "MouseMove 100,10", "MouseUp 100,10",
    "MouseDown 60,10", "MouseUp 60,10", "MouseDown 10,140", "MouseUp 10,140", "MouseDown 10,193", "MouseUp 10,193",
    "MouseDown 80,193", "MouseUp 80,193", "MouseDown 20,250", "MouseUp 20,250", "MouseDown 20,250,2",
    "MouseUp 20,250", "MouseDown 20,250,3", "MouseUp 20,250", "MouseDown 100,40", "MouseMove 60,44",
    "MouseMove 60,60", "MouseUp 60,60", "Shift+ArrowLeft", "Shift+ArrowLeft", "MouseDown 59,10", "MouseMove 90,10",
    "MouseUp 90,10", "MouseDown 90,10", "MouseMove 59,10", "MouseUp 59,10", "MouseDown 10,210", "MouseMove 60,230",
    "MouseUp 60,230", "Control+c", "Control+v",
};

#endif
