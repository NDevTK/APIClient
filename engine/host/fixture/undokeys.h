/* The undo document: what a person's Control+Z takes back and Control+Shift+Z or Control+Y brings again in text controls,
   and what a script between the edits leaves of it. Each case focuses a control, selects in it and states after each key the
   active element, the value, the selection and the events. The values are Chrome 159.0.8154.112's for this page's own bytes
   under the same keys.
   One of test_forced.c's exploring documents (its TF_DOCS table), run as the person's world. It ends with TF_CANVAS_INK,
   which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_UNDOKEYS_H
#define ENGINE_HOST_FIXTURE_UNDOKEYS_H
#include "fixture/person_keys.h"
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* The page makes its controls anew for each case, and runs a function of a case's list where it stands between two keys. */
static const char HTML_UNDOKEYS[] =
    "<!doctype html><html><meta charset=utf-8><body><div id=h></div>"
    "<script>var ukM='<input id=i><textarea id=t></textarea><input id=p type=password><input id=n type=number>"
    "<input id=m maxlength=2><input id=x><input id=y>';"
    "var Z='Control+z',Y='Control+Shift+z',B='Backspace',D='Delete',N='Enter',I=function(k){return document.getElementById(k)};"
    "var ukL=[],ukO=[],ukN=0,ukC=0,ukV,ukE,ukH=null,ukK=["
    "['i','ab',1,1,'x','y',Z,Y,'Control+y',Z,Z,Y],['i','hello',1,3,'x','y',Z,Y],['i','',0,0,'a','b','ArrowLeft','c',Z,Z,Z,Y,Y],"
    "['i','',0,0,'a','b','c',B,B,Z,Z,Y,Y],['i','abcd',4,4,B,B,D,Z,Z,Y],['i','abcd',0,0,D,D,Z,Y],['i','abcd',1,3,D,Z,Y],"
    "['i','',0,0,'a','b',B,'c',Z,Z,Z,Y,Y],['i','one two three',13,13,'Control+Backspace','Control+Backspace',Z,Z,Y],"
    "['t','',0,0,'a',N,'c','d',Z,Z,Y,Y],['t','abcd',2,2,'x',N,'c','d',Z],['i','one two',7,7,'Control+Backspace','a',Z],"
    "['i','hello',1,3,'Control+x','End','Control+v','q',Z,Z,Z,Z,Y,Y,Y],"
    "['i','',0,0,'a','b',function(){I('i').value='zz'},Z],['i','',0,0,'a','b',function(){I('i').value=I('i').value},Z],"
    "['i','',0,0,'a','b',function(){I('i').setSelectionRange(1,1)},'z',Z,Z],"
    "['i','',0,0,'a','b',function(){I('t').focus()},'d',Z,Z,Z,Y,Y],['i','',0,0,'a',function(){I('t').focus();I('i').focus()},'b',Z,Z],"
    "['i','',0,0,'a',Z,'d',Y,Z],['n','',0,0,'1','a','2',Z,Y],['m','',0,0,'a','b','c',Z,Y],['p','',0,0,'a','b',Z],"
    "['x','',0,0,'a',function(){I('t').focus();I('x').remove()},Z],['i','',0,0,'a',function(){I('i').readOnly=true},Z,"
    "function(){I('i').readOnly=false}],['i','',0,0,'a',function(){ukH=function(e){e.preventDefault()}},Z,function(){ukH=null},Z],"
    "['y','',0,0,'a',function(){I('y').type='email'},Z],['i','abcdef',3,3,B,D,Z],['i','abcdef',3,3,D,B,Z,Z],"
    "['i','abcdef',1,3,'x','Shift+ArrowLeft','y',Z,Z],['i','',0,0,'a','End','b',Z,Z],"
    "['i','',0,0,'a','b',function(){I('i').blur()},Z,Y],['i','abc',3,3,B,function(){I('i').blur()},Z,Y]];"
    "'beforeinput input select focus blur'.split(' ').forEach(function(t){addEventListener(t,function(e){"
    "if(e.target.id)ukL.push(t+'@'+e.target.id+(e.inputType?'.'+e.inputType:''));if(t==='beforeinput'&&ukH)ukH(e)},true)});"
    "function ukGo(){I('h').innerHTML=ukM;var k=ukK[ukC],e=I(k[0]);e.value=k[1];e.focus();"
    "if(k[0]!=='n')e.setSelectionRange(k[2],k[3]);ukO=[];ukN=4;ukV=ukE=null;setTimeout(function(){ukL=[];ukNext()},40)}"
    "function ukNext(){var k=ukK[ukC];while(typeof k[ukN]==='function'){k[ukN++]();ukL=[]}if(ukN<k.length)return tfNext();"
    "fetch('/api/uk/'+ukC+'?v='+encodeURIComponent(ukO.join('_')));if(++ukC<ukK.length)ukGo()}"
    "addEventListener('keyup',function(e){if(e.key==='Control'||e.key==='Shift')return;setTimeout(function(){"
    "var e=document.activeElement,s=e.selectionStart;ukO.push((ukE!==e?e.id+':':'')+(ukE!==e||ukV!==e.value?encodeURIComponent(e.value):'')+"
    "'.'+(s==null?'':s+'-'+e.selectionEnd+e.selectionDirection[0])+(ukL.length?'.'+ukL.join('.'):''));"
    "ukE=e;ukV=e.value;ukL=[];ukN++;ukNext()},40)});"
    TF_PERSON_KEYS_JS("uk")
    "addEventListener('load',ukGo);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The keys of the page's list, in its order. */
static const char *const UNDOKEYS_KEYS[] = {
    "x", "y", "Control+z", "Control+Shift+z", "Control+y", "Control+z", "Control+z", "Control+Shift+z", "x", "y",
    "Control+z", "Control+Shift+z", "a", "b", "ArrowLeft", "c", "Control+z", "Control+z", "Control+z",
    "Control+Shift+z", "Control+Shift+z", "a", "b", "c", "Backspace", "Backspace", "Control+z", "Control+z",
    "Control+Shift+z", "Control+Shift+z", "Backspace", "Backspace", "Delete", "Control+z", "Control+z",
    "Control+Shift+z", "Delete", "Delete", "Control+z", "Control+Shift+z", "Delete", "Control+z", "Control+Shift+z",
    "a", "b", "Backspace", "c", "Control+z", "Control+z", "Control+z", "Control+Shift+z", "Control+Shift+z",
    "Control+Backspace", "Control+Backspace", "Control+z", "Control+z", "Control+Shift+z", "a", "Enter", "c", "d",
    "Control+z", "Control+z", "Control+Shift+z", "Control+Shift+z", "x", "Enter", "c", "d", "Control+z",
    "Control+Backspace", "a", "Control+z", "Control+x", "End", "Control+v", "q", "Control+z", "Control+z",
    "Control+z", "Control+z", "Control+Shift+z", "Control+Shift+z", "Control+Shift+z", "a", "b", "Control+z", "a",
    "b", "Control+z", "a", "b", "z", "Control+z", "Control+z", "a", "b", "d", "Control+z", "Control+z", "Control+z",
    "Control+Shift+z", "Control+Shift+z", "a", "b", "Control+z", "Control+z", "a", "Control+z", "d",
    "Control+Shift+z", "Control+z", "1", "a", "2", "Control+z", "Control+Shift+z", "a", "b", "c", "Control+z",
    "Control+Shift+z", "a", "b", "Control+z", "a", "Control+z", "a", "Control+z", "a", "Control+z", "Control+z", "a",
    "Control+z", "Backspace", "Delete", "Control+z", "Delete", "Backspace", "Control+z", "Control+z", "x",
    "Shift+ArrowLeft", "y", "Control+z", "Control+z", "a", "End", "b", "Control+z", "Control+z", "a", "b",
    "Control+z", "Control+Shift+z", "Backspace", "Control+z", "Control+Shift+z",
};

#endif
