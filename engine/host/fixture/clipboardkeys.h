/* The clipboard document: a person's copy, cut and paste by their keys, in text controls and at a button, with what a
   listener may do about them. Each case focuses an element, selects in it and states after each key the value, the selection
   and the events with what their clipboardData holds. The host's clipboard is one text that a copy writes and a paste reads
   (test_forced.c). The values are Chrome 159.0.8154.112's for this page's own bytes under the same keys.
   One of test_forced.c's exploring documents (its TF_DOCS table), run as the person's world. It ends with TF_CANVAS_INK,
   which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CLIPBOARDKEYS_H
#define ENGINE_HOST_FIXTURE_CLIPBOARDKEYS_H
#include "fixture/person_keys.h"
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CLIPBOARDKEYS[] =
    "<!doctype html><html><meta charset=utf-8><body><input id=i><textarea id=t></textarea><input id=p type=password>"
    "<input id=n type=number><input id=r readonly><input id=m maxlength=5><button id=b>B</button>"
    "<script>"
    "var C='Control+c',X='Control+x',V='Control+v',H='hello',cbL=[],cbO=[],cbN=0,cbC=0,cbD=null,cbK=["
    "['i',H,1,3,0,C],['i',H,2,2,0,C],['i',H,1,3,0,X],['i',H,2,2,0,X],['i',H,1,3,0,C,V],['i',H,5,5,0,V],['t','a\\nb\\n',0,4,0,C],"
    "['i','x',1,1,0,V],['t','x',1,1,0,V,V],['i',H,1,3,'copy.S1.p',C,V],['i',H,1,3,'copy.S2',C,V],['i',H,1,3,'copy..p',C,V],"
    "['i',H,2,2,'copy.S3.p',C,V],['i',H,1,3,'cut.S4.p',X,V],['i',H,1,3,'paste..p',V],['i',H,1,3,'beforeinput..p',V,X,V],"
    "['p','secret',1,3,0,C,X,V],['n','12345',0,0,0,'Control+a',C,'End',V],['i','abcdefgh',0,8,0,C],['n','12',0,0,0,'End',V],"
    "['m','xy',1,1,0,V],['r','ronly',0,3,0,C,X,V],['i','q',1,1,0,'Control+Shift+v'],['i','q',1,1,0,'Shift+Insert'],"
    "['i','qrs',0,2,0,'Control+Insert',V],['i','qrs',0,2,0,'Shift+Delete',V],['b','',0,0,0,C,X,V],['i','a\\u00e9\\ud83d\\ude00',1,4,0,X,V,V]];"
    "function cbT(d){return [].slice.call(d.types).join('+')+'='+d.getData('text')}"
    "'beforecopy beforecut beforepaste copy cut paste beforeinput input select'.split(' ').forEach(function(t){addEventListener(t,"
    "function(e){var k=cbK[cbC],a=(''+k[4]).split('.');cbL.push(t+'@'+(e.target.id||e.target.nodeName)+(e.inputType?'.'+e.inputType+"
    "'.'+e.data:'')+(e.clipboardData?'.'+cbT(e.clipboardData)+'.'+e.bubbles+e.cancelable+e.composed+e.isTrusted+"
    "e.clipboardData.effectAllowed+e.clipboardData.items.length:''));if(e.clipboardData){if(cbD&&cbT(cbD)!=='=')cbL.push('LIVE');cbD=e.clipboardData}"
    "if(a[0]===t){if(a[1])e.clipboardData.setData('text/plain',a[1]);if(a[2])e.preventDefault()}},true)});"
    "function cbGo(){var k=cbK[cbC],e=document.getElementById(k[0]);if(document.activeElement)document.activeElement.blur();"
    "if(k[0]!=='b')e.value=k[1];e.focus();if(k[0]!=='n'&&k[0]!=='b')e.setSelectionRange(k[2],k[3]);cbO=[];cbN=0;"
    "setTimeout(function(){cbL=[];tfNext()},40)}"
    "addEventListener('keyup',function(e){if(e.key==='Control'||e.key==='Shift')return;setTimeout(function(){"
    "var k=cbK[cbC],e=document.getElementById(k[0]);cbO.push(encodeURIComponent(e.value)+'.'+(k[0]==='n'||k[0]==='b'?'':"
    "e.selectionStart+'-'+e.selectionEnd)+(cbL.length?'.'+encodeURIComponent(cbL.join('.')):''));cbL=[];if(++cbN<k.length-5)return tfNext();"
    "fetch('/api/cb/'+cbC+'?v='+encodeURIComponent(cbO.join('_')));if(++cbC<cbK.length)cbGo()},40)});"
    TF_PERSON_KEYS_JS("cb")
    "addEventListener('load',cbGo);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The keys of the page's list, in its order. */
static const char *const CLIPBOARDKEYS_KEYS[] = {
    "Control+c", "Control+c", "Control+x", "Control+x", "Control+c", "Control+v", "Control+v", "Control+c",
    "Control+v", "Control+v", "Control+v", "Control+c", "Control+v", "Control+c", "Control+v", "Control+c",
    "Control+v", "Control+c", "Control+v", "Control+x", "Control+v", "Control+v", "Control+v", "Control+x",
    "Control+v", "Control+c", "Control+x", "Control+v", "Control+a", "Control+c", "End", "Control+v", "Control+c",
    "End", "Control+v", "Control+v", "Control+c", "Control+x", "Control+v", "Control+Shift+v", "Shift+Insert",
    "Control+Insert", "Control+v", "Shift+Delete", "Control+v", "Control+c", "Control+x", "Control+v", "Control+x",
    "Control+v", "Control+v",
};

#endif
