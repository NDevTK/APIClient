/* The caret keys document: the caret and the selection a person's keys move in a text control, by a character, a word, a
   line and to an end, with Shift and without, and the keys that delete by them. Each case focuses a control at an offset and
   states after each key the value, the selection with its direction and the events that key made. The values are Chrome
   159.0.8154.112's for this page's own bytes under the same keys.
   One of test_forced.c's exploring documents (its TF_DOCS table), run as the person's world. It ends with TF_CANVAS_INK,
   which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CARETKEYS_H
#define ENGINE_HOST_FIXTURE_CARETKEYS_H
#include "fixture/person_keys.h"
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CARETKEYS[] =
    "<!doctype html><html><meta charset=utf-8><style>input,textarea{font:16px Arial}textarea{width:200px;height:90px}</style><body>"
    "<input id=a><textarea id=t></textarea><input id=p type=password><input id=n type=number><input id=r readonly>"
    "<script>"
    "var A='ArrowLeft',D='ArrowRight',U='ArrowUp',N='ArrowDown',H='Home',E='End',B='Backspace',X='Delete',S='Shift+',C='Control+';"
    "var W='foo bar_baz, (qux) 3.14 don\\u2019t  end.',G='e\\u0301\\ud83d\\udc69\\u200d\\ud83d\\udcbbx\\ud83c\\uddeb\\ud83c\\uddf7\\u0928\\u093f1\\ufe0f\\u20e3';"
    "var L='one two\\nthree\\n\\nfour five',M='aaaa bbbb cccc dddd eeee ffff gggg hhhh\\nii';"
    "var ckL=[],ckO=[],ckN=0,ckC=0,ckK=["
    "['a','hello',5,A,A,D,H,D,E,D,H,A],['a','hello',2,S+D,S+D,S+A,S+A,S+A,A,S+E,D,S+H,E],['a','hello',2,S+D,S+D,A,S+D,S+D,D],"
    "['a',W,0,C+D,C+D,C+D,C+D,C+D,C+D,C+D,C+D,C+D],['a',W,33,C+A,C+A,C+A,C+A,C+A,C+A,C+A,C+A,C+A],"
    "['a',W,5,C+S+D,C+S+D,C+S+A,C+S+A,C+S+A],['a',W,14,C+B,C+B,C+X,C+X,C+S+B],"
    "['a',G,0,D,D,D,D,D,D],['a',G,99,A,A,A,A,A,A],['a',G,99,B,B,B,B,B,B,B,B],['a',G,0,X,X,X,X,X,X],"
    "['a','hello',2,U,N,S+U,S+N,U],['a','hello',2,C+'a',A,C+'a',D,C+'a','x',C+'a',B],['a','hello',2,C+H,C+E,C+S+H,C+S+E],"
    "['t',L,1,N,N,N,N,U,U,U,U,U],['t',L,10,H,E,S+H,S+U,S+N,S+N,S+N,S+N],['t',L,4,E,D,A,A,C+D,C+D,C+D,C+D,C+D],"
    "['t',L,10,C+H,C+E,C+S+H],['t',M,3,N,N,N,U,U,U],['t',M,7,E,H,N,E,S+H,U],['t',L,20,C+B,C+A,C+A,C+A,C+A,B,X,'Enter'],"
    "['t',L,3,C+N,C+N,C+N,C+U,C+U],"
    "['p','foo bar',3,A,D,C+A,C+D,C+B],['n','123',0,D,'5',H,S+E,B],['r','foo bar',0,D,S+E,C+A,C+'a',B,X]];"
    "'beforeinput input select change'.split(' ').forEach(function(t){"
    "addEventListener(t,function(e){ckL.push(t+(e.inputType?'.'+e.inputType:''))},true)});"
    "function ckGo(){var k=ckK[ckC],e=document.getElementById(k[0]);e.blur();e.value=k[1];e.focus();"
    "if(k[0]!=='n')e.setSelectionRange(k[2],k[2]);ckO=[];ckN=0;setTimeout(function(){ckL=[];tfNext()},40)}"
    "addEventListener('keyup',function(e){if(e.key==='Control'||e.key==='Shift')return;setTimeout(function(){"
    "var k=ckK[ckC],e=document.getElementById(k[0]);ckO.push(encodeURIComponent(ckN===0||e.value!==ckV?e.value:'')+'.'+"
    "(k[0]==='n'?'':e.selectionStart+'-'+e.selectionEnd+(e.selectionDirection||'?')[0])+(ckL.length?'.'+ckL.join('.'):''));"
    "ckV=e.value;ckL=[];if(++ckN<k.length-3)return tfNext();"
    "fetch('/api/ck/'+ckC+'?v='+encodeURIComponent(ckO.join('_')));if(++ckC<ckK.length)ckGo()},40)});var ckV;"
    TF_PERSON_KEYS_JS("ck")
    "addEventListener('load',ckGo);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The keys of the page's list, in its order. */
static const char *const CARETKEYS_KEYS[] = {
    "ArrowLeft", "ArrowLeft", "ArrowRight", "Home", "ArrowRight", "End", "ArrowRight", "Home", "ArrowLeft",
    "Shift+ArrowRight", "Shift+ArrowRight", "Shift+ArrowLeft", "Shift+ArrowLeft", "Shift+ArrowLeft", "ArrowLeft",
    "Shift+End", "ArrowRight", "Shift+Home", "End", "Shift+ArrowRight", "Shift+ArrowRight", "ArrowLeft",
    "Shift+ArrowRight", "Shift+ArrowRight", "ArrowRight", "Control+ArrowRight", "Control+ArrowRight",
    "Control+ArrowRight", "Control+ArrowRight", "Control+ArrowRight", "Control+ArrowRight", "Control+ArrowRight",
    "Control+ArrowRight", "Control+ArrowRight", "Control+ArrowLeft", "Control+ArrowLeft", "Control+ArrowLeft",
    "Control+ArrowLeft", "Control+ArrowLeft", "Control+ArrowLeft", "Control+ArrowLeft", "Control+ArrowLeft",
    "Control+ArrowLeft", "Control+Shift+ArrowRight", "Control+Shift+ArrowRight", "Control+Shift+ArrowLeft",
    "Control+Shift+ArrowLeft", "Control+Shift+ArrowLeft", "Control+Backspace", "Control+Backspace",
    "Control+Delete", "Control+Delete", "Control+Shift+Backspace", "ArrowRight", "ArrowRight", "ArrowRight",
    "ArrowRight", "ArrowRight", "ArrowRight", "ArrowLeft", "ArrowLeft", "ArrowLeft", "ArrowLeft", "ArrowLeft",
    "ArrowLeft", "Backspace", "Backspace", "Backspace", "Backspace", "Backspace", "Backspace", "Backspace",
    "Backspace", "Delete", "Delete", "Delete", "Delete", "Delete", "Delete", "ArrowUp", "ArrowDown",
    "Shift+ArrowUp", "Shift+ArrowDown", "ArrowUp", "Control+a", "ArrowLeft", "Control+a", "ArrowRight", "Control+a",
    "x", "Control+a", "Backspace", "Control+Home", "Control+End", "Control+Shift+Home", "Control+Shift+End",
    "ArrowDown", "ArrowDown", "ArrowDown", "ArrowDown", "ArrowUp", "ArrowUp", "ArrowUp", "ArrowUp", "ArrowUp",
    "Home", "End", "Shift+Home", "Shift+ArrowUp", "Shift+ArrowDown", "Shift+ArrowDown", "Shift+ArrowDown",
    "Shift+ArrowDown", "End", "ArrowRight", "ArrowLeft", "ArrowLeft", "Control+ArrowRight", "Control+ArrowRight",
    "Control+ArrowRight", "Control+ArrowRight", "Control+ArrowRight", "Control+Home", "Control+End",
    "Control+Shift+Home", "ArrowDown", "ArrowDown", "ArrowDown", "ArrowUp", "ArrowUp", "ArrowUp", "End", "Home",
    "ArrowDown", "End", "Shift+Home", "ArrowUp", "Control+Backspace", "Control+ArrowLeft", "Control+ArrowLeft",
    "Control+ArrowLeft", "Control+ArrowLeft", "Backspace", "Delete", "Enter", "Control+ArrowDown",
    "Control+ArrowDown", "Control+ArrowDown", "Control+ArrowUp", "Control+ArrowUp", "ArrowLeft", "ArrowRight",
    "Control+ArrowLeft", "Control+ArrowRight", "Control+Backspace", "ArrowRight", "5", "Home", "Shift+End",
    "Backspace", "ArrowRight", "Shift+End", "Control+ArrowLeft", "Control+a", "Backspace", "Delete",
};

#endif
