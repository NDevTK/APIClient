/* The mouse selection document: the caret and the selection a person's mouse makes in a text control. A press places the
   caret, a drag selects by characters, by words after a second click and by lines after a third, Shift extends, a press on
   the selection waits for its release, and a caret moved past the edge of its control is brought into view. Each case
   focuses a control at an offset and states after each act the selection and the events it made. The values are Chrome
   159.0.8154.112's for this page's own bytes under the same acts.
   One of test_forced.c's exploring documents (its TF_DOCS table), run as the person's world. It ends with TF_CANVAS_INK,
   which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_MOUSESELECT_H
#define ENGINE_HOST_FIXTURE_MOUSESELECT_H
#include "fixture/person_keys.h"
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_MOUSESELECT[] =
    "<!doctype html><html><meta charset=utf-8><style>input,textarea{position:absolute;box-sizing:border-box;left:0;width:200px;"
    "margin:0;border:1px solid;padding:4px;font:16px/20px Arial}</style><body>"
    "<textarea id=t style='top:0;height:90px;overflow:hidden'></textarea><input id=i style='top:100px;height:30px'>"
    "<input id=p type=password style='top:140px;height:30px'><input id=n type=number style='top:180px;height:30px'>"
    "<input id=c style='top:220px;height:30px;transform:translateX(20px)'>"
    "<script>"
    "var D='MouseDown ',M='MouseMove ',U='MouseUp ',S='Shift+',W='foo-bar  baz@x.org tail',L='ab, cd\\n\\nhello world.\\nx';"
    "var G='abcdefghijklmnopqrstuvwxyz0123456789',T='1\\n2\\n3\\n4\\n5\\n6\\n7\\n8\\n9';"
    "var msL={},msO=[],msN=0,msC=0,msK=["
    "['i',W,0,D+'32,115',U+'32,115'],['i',W,0,D+'190,115',U+'190,115'],['i',W,0,D+'32,102',U+'32,102'],"
    "['i',W,0,D+'20,115',M+'40,115',M+'60,115',U+'60,115'],['i',W,0,D+'60,115',M+'40,115',M+'14,115',U+'14,115'],"
    "['i',W,0,D+'40,115',M+'60,115',M+'60,95',U+'60,95'],['i',W,0,D+'40,115',M+'60,115',M+'60,136',U+'60,136'],"
    "['i',W,3,S+D+'90,115',S+U+'90,115',S+D+'14,115',S+U+'14,115'],"
    "['i',W,0,D+'14,115',U+'14,115',D+'14,115,2',U+'14,115',D+'14,115,3',U+'14,115'],"
    "['i',W,0,D+'70,115',U+'70,115',D+'70,115,2',M+'50,115',M+'14,115',M+'120,115',U+'120,115'],"
    "['i',W,0,D+'14,115',U+'14,115',D+'14,115,2',U+'14,115',D+'20,115',U+'20,115'],"
    "['i',W,0,D+'190,115',U+'190,115',D+'190,115,2',U+'190,115'],"
    "['t',L,0,D+'22,15',M+'22,30',M+'22,55',U+'22,55'],['t',L,0,D+'22,55',M+'100,30',M+'30,15',U+'30,15'],"
    "['t',L,0,D+'22,55',U+'22,55',D+'22,55,2',M+'70,55',M+'14,15',U+'14,15'],"
    "['t',L,0,D+'22,55',U+'22,55',D+'22,55,2',U+'22,55',D+'22,55,3',M+'30,40',M+'14,15',U+'14,15'],"
    "['t',L,0,D+'150,15',U+'150,15',D+'150,15,2',U+'150,15',D+'150,15,3',U+'150,15'],"
    "['t',L,0,D+'22,2',U+'22,2'],['t','ab\\ncd',0,D+'8,80',U+'8,80'],['t','',0,D+'22,15',M+'40,15',U+'40,15'],"
    "['p','ab cd ef',0,D+'14,155',U+'14,155',D+'14,155,2',U+'14,155'],['n','12345',0,D+'20,195',U+'20,195','9'],"
    "['i',G,0,'End',D+'8,115',U+'8,115'],['i',G,0,'End',D+'150,115',M+'100,115',M+'40,115',U+'40,115'],"
    "['t',T,0,'Control+End',D+'8,15',U+'8,15'],['c',W,0,D+'52,235',U+'52,235'],"
    "['i',W,2,'ArrowRight','Shift+ArrowRight','End','End']];"
    "'select selectionchange selectstart'.split(' ').forEach(function(t){addEventListener(t,function(e){msL[t]=1},true)});"
    "function msGo(){var k=msK[msC],e=document.getElementById(k[0]);e.blur();e.value=k[1];e.focus();"
    "if(k[0]!=='n')e.setSelectionRange(k[2],k[2]);msO=[];msN=0;setTimeout(function(){msL={};tfNext()},40)}"
    "function msOn(e){if(e.key==='Shift'||e.key==='Control')return;setTimeout(function(){"
    "var k=msK[msC],e=document.getElementById(k[0]);msO.push((k[0]==='n'?e.value:e.selectionStart+'-'+e.selectionEnd+"
    "e.selectionDirection[0])+Object.keys(msL).sort().map(function(t){return '.'+t}).join(''));"
    "msL={};if(++msN<k.length-3)return tfNext();"
    "fetch('/api/ms/'+msC+'?v='+msO.join('_'));if(++msC<msK.length)msGo()},40)}"
    "'keyup mousedown mousemove mouseup'.split(' ').forEach(function(t){addEventListener(t,msOn,true)});"
    TF_PERSON_KEYS_JS("ms")
    "addEventListener('load',msGo);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The acts of the page's list, in its order. */
static const char *const MOUSESELECT_ACTS[] = {
    "MouseDown 32,115", "MouseUp 32,115", "MouseDown 190,115", "MouseUp 190,115", "MouseDown 32,102",
    "MouseUp 32,102", "MouseDown 20,115", "MouseMove 40,115", "MouseMove 60,115", "MouseUp 60,115",
    "MouseDown 60,115", "MouseMove 40,115", "MouseMove 14,115", "MouseUp 14,115", "MouseDown 40,115",
    "MouseMove 60,115", "MouseMove 60,95", "MouseUp 60,95", "MouseDown 40,115", "MouseMove 60,115",
    "MouseMove 60,136", "MouseUp 60,136", "Shift+MouseDown 90,115", "Shift+MouseUp 90,115", "Shift+MouseDown 14,115",
    "Shift+MouseUp 14,115", "MouseDown 14,115", "MouseUp 14,115", "MouseDown 14,115,2", "MouseUp 14,115",
    "MouseDown 14,115,3", "MouseUp 14,115", "MouseDown 70,115", "MouseUp 70,115", "MouseDown 70,115,2",
    "MouseMove 50,115", "MouseMove 14,115", "MouseMove 120,115", "MouseUp 120,115", "MouseDown 14,115",
    "MouseUp 14,115", "MouseDown 14,115,2", "MouseUp 14,115", "MouseDown 20,115", "MouseUp 20,115",
    "MouseDown 190,115", "MouseUp 190,115", "MouseDown 190,115,2", "MouseUp 190,115", "MouseDown 22,15",
    "MouseMove 22,30", "MouseMove 22,55", "MouseUp 22,55", "MouseDown 22,55", "MouseMove 100,30", "MouseMove 30,15",
    "MouseUp 30,15", "MouseDown 22,55", "MouseUp 22,55", "MouseDown 22,55,2", "MouseMove 70,55", "MouseMove 14,15",
    "MouseUp 14,15", "MouseDown 22,55", "MouseUp 22,55", "MouseDown 22,55,2", "MouseUp 22,55", "MouseDown 22,55,3",
    "MouseMove 30,40", "MouseMove 14,15", "MouseUp 14,15", "MouseDown 150,15", "MouseUp 150,15", "MouseDown 150,15,2",
    "MouseUp 150,15", "MouseDown 150,15,3", "MouseUp 150,15", "MouseDown 22,2", "MouseUp 22,2", "MouseDown 8,80",
    "MouseUp 8,80", "MouseDown 22,15", "MouseMove 40,15", "MouseUp 40,15", "MouseDown 14,155", "MouseUp 14,155",
    "MouseDown 14,155,2", "MouseUp 14,155", "MouseDown 20,195", "MouseUp 20,195", "9", "End", "MouseDown 8,115",
    "MouseUp 8,115", "End", "MouseDown 150,115", "MouseMove 100,115", "MouseMove 40,115", "MouseUp 40,115",
    "Control+End", "MouseDown 8,15", "MouseUp 8,15", "MouseDown 52,235", "MouseUp 52,235", "ArrowRight",
    "Shift+ArrowRight", "End", "End",
};

#endif
