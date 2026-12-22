/* The rich text document: what a person types, deletes, cuts, pastes and takes back in an editing host, and the changes it
   makes to the tree. Each case fills the host, selects in it and states after each key the host's markup, the selection, by the
   parents of its points' nodes and their offsets, and the events with their target ranges. The values are Chrome
   159.0.8154.112's for this page's own bytes under the same keys.
   One of test_forced.c's exploring documents (its TF_DOCS table), run as the person's world. It ends with TF_CANVAS_INK,
   which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_RICHKEYS_H
#define ENGINE_HOST_FIXTURE_RICHKEYS_H
#include "fixture/person_keys.h"
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* A case is [markup, start, end, keys]: a point is the child indexes down to its node and its offset, null for the focus's. */
static const char HTML_RICHKEYS[] =
    "<!doctype html><html><meta charset=utf-8><style>body{font:16px/20px Arial}</style><body><div id=h></div>"
    "<script>var N='Enter',B='Backspace',D='Delete',W='Space',C='Control+',SN='Shift+Enter',Z='Control+z',Y='Control+y',rkL=[],"
    "rkO=[],rkN=0,rkC=0,rkV,rkK=["
    "['',null,null,'a','b',B,B,'c'],['hello',[0,2],null,'x',W,W,'y',B],['ab',[0,2],null,W,W,W,'c'],['ab',[0,0],null,W,W,B],"
    "['hello',[0,2],null,N,'x',N,N,'y',B,B,B,B,B],['hello',[0,5],null,N,'x',SN,'y',SN,SN,'z',B,B],"
    "['<p>one two</p><p>three</p>',[0,0,3],null,N,B,D,D],['<p>one</p><p>two</p>',[0,0,3],null,N,'x',B,B,D],"
    "['<p>one</p><p>two</p>',[1,0,0],null,B,'x'],['a<b>bold</b>c',[1,0,2],null,'x',N,'y'],['a<b>bold</b>c',[2,0],null,'x'],"
    "['<p>one</p><p>two</p>',[0,0,1],[1,0,2],'x'],['<p>one</p><p>two</p>',null,null,C+'a',D,'x'],['a<b>b</b>c',[1,0,1],null,B],"
    "['<ul><li>one</li><li>two</li></ul>',[0,0,0,3],null,N,'x',N,N,'y'],['one two three',[0,13],null,C+B,C+B],"
    "['a<br>b',[2,0],null,B],['',null,null,'a',N,'b',Z,Z,C+'Shift+z'],['hello',[0,0],null,N,'x'],['ab<br>cd',[0,1],null,N],"
    "['ab<br>cd',[2,1],null,N],['<h1>one</h1>',[0,0,3],null,N,'x'],['<h1>one</h1>',[0,0,1],null,N],"
    "['<p id=q class=k>one</p>',[0,0,1],null,N],['<p>one</p>',[0,0,0],null,B],['',null,null,B,D,N,N,'x'],"
    "['a<ul><li>one</li></ul>',[1,0,0,0],null,B],['<p><br></p><p>two</p>',[1,0,0],null,B],['<p>one</p>',[0,0,1],null,SN,'x',B,B],"
    "['<p>one two</p>',[0,0,0],[0,0,4],C+'x','End',C+'v',Z,Z],['<p>one <b>two</b> three</p>',[0,1,0,0],[0,1,0,3],'x'],"
    "['a<div>b</div>',[0,1],null,N,'x'],['<ul><li>one<ul><li>in</li></ul></li></ul>',[0,0,0,3],null,N,'x'],"
    "['<ul><li><br></li></ul>',[0,0,0],null,N,'x'],['<ul><li>one<ul><li>in</li><li><br></li></ul></li><li>z</li></ul>',[0,0,1,1,0],null,N],"
    "['<p>one</p>two<br>three',[1,0],null,B],['<p>one</p><p><b>x<br>y</b></p>',[1,0,0,0],null,B],['<p>a</p>',[0,0,1],null,B,B,'x'],"
    "['<div><p>a</p></div><div><p>b</p><p>c</p></div>',[1,0,0,0],null,B],['<p>a<b>b</b></p>',[0,1,0,1],null,N,'x'],"
    "['<p><a href=x>b</a></p>',[0,0,0,1],null,'x'],['<p>q<a href=x>b</a></p>',[0,1,0,0],null,'x'],['<pre>ab</pre>',[0,0,1],null,N,'x'],"
    "['<div style=\"white-space:pre-wrap\">ab</div>',[0,0,2],null,W,W,'c',N,W,SN,'d'],['<table><tr><td>ab</td><td>cd</td></tr></table>',[0,0,0,1,0,0],null,B],"
    "['a b c',[0,3],null,B,'d'],['a b',[0,2],null,N],['<p>x</p>tail',[1,0],null,N,'y'],['a<br>b',[2,0],null,N,'y'],"
    "['<p>a<br><br>c</p>',[0,2],null,N,'y'],['<p>a<br>b<br>c</p>',[0,2,1],null,B,'y'],['\\n <p>ab</p>\\n <p>cd</p>\\n',[3,0,0],null,B],"
    "['<p>a</p><p>b</p>',[1,0,0],null,B,'x',Z,Z,Y],['<p>ab</p>',[0,0,1],null,N,D,Z]];"
    "function rkI(n){return (n.nodeType===3?'#'+[].indexOf.call(n.parentNode.childNodes,n)+n.parentNode.nodeName:n===rkE?'e':n.nodeName)}"
    "'beforeinput input copy cut paste'.split(' ').forEach(function(t){addEventListener(t,function(e){"
    "rkL.push(t[0]+t.length+'@'+rkI(e.target)+(e.inputType?'.'+e.inputType+(e.data===null?'':'='+e.data)+(e.dataTransfer?'.dt':'')+"
    "(t==='input'?'':'('+e.getTargetRanges().map(function(r){return rkI(r.startContainer)+r.startOffset+'-'+rkI(r.endContainer)+"
    "r.endOffset})+')'):''))},true)});"
    "var rkE;function rkGo(){var k=rkK[rkC],s=getSelection();document.getElementById('h').innerHTML='<div contenteditable></div>';"
    "rkE=document.getElementById('h').firstChild;rkE.innerHTML=k[0];rkE.focus();function at(p){for(var n=rkE,i=0;i<p.length-1;i++)n=n.childNodes[p[i]];return [n,p[i]]}"
    "if(k[1]){var a=at(k[1]),b=at(k[2]||k[1]);s.setBaseAndExtent(a[0],a[1],b[0],b[1])}rkO=[];rkN=3;rkV=rkE.innerHTML;"
    "setTimeout(function(){rkL=[];tfNext()},40)}"
    "addEventListener('keyup',function(e){if(e.key==='Control'||e.key==='Shift')return;setTimeout(function(){"
    "var s=getSelection(),v=rkE.innerHTML,a=rkI(s.anchorNode)+s.anchorOffset;"
    "rkO.push((v!==rkV?v:'')+'|'+a+(s.isCollapsed?'':'-'+rkI(s.focusNode)+s.focusOffset)+(rkL.length?'|'+rkL.join('|'):''));"
    "rkV=v;rkL=[];if(++rkN<rkK[rkC].length)return tfNext();"
    "fetch('/api/rich/'+rkC+'?v='+encodeURIComponent(rkO.join('_')));if(++rkC<rkK.length)rkGo()},40)});"
    TF_PERSON_KEYS_JS("rich")
    "addEventListener('load',rkGo);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The keys of the page's list, in its order. */
static const char *const RICHKEYS_KEYS[] = {
    "a", "b", "Backspace", "Backspace", "c", "x", "Space", "Space", "y", "Backspace", "Space", "Space", "Space", "c",
    "Space", "Space", "Backspace", "Enter", "x", "Enter", "Enter", "y", "Backspace", "Backspace", "Backspace",
    "Backspace", "Backspace", "Enter", "x", "Shift+Enter", "y", "Shift+Enter", "Shift+Enter", "z", "Backspace",
    "Backspace", "Enter", "Backspace", "Delete", "Delete", "Enter", "x", "Backspace", "Backspace", "Delete",
    "Backspace", "x", "x", "Enter", "y", "x", "x", "Control+a", "Delete", "x", "Backspace", "Enter", "x", "Enter",
    "Enter", "y", "Control+Backspace", "Control+Backspace", "Backspace", "a", "Enter", "b", "Control+z", "Control+z",
    "Control+Shift+z", "Enter", "x", "Enter", "Enter", "Enter", "x", "Enter", "Enter", "Backspace", "Backspace",
    "Delete", "Enter", "Enter", "x", "Backspace", "Backspace", "Shift+Enter", "x", "Backspace", "Backspace",
    "Control+x", "End", "Control+v", "Control+z", "Control+z", "x", "Enter", "x", "Enter", "x", "Enter", "x", "Enter",
    "Backspace", "Backspace", "Backspace", "Backspace", "x", "Backspace", "Enter", "x", "x", "x", "Enter", "x",
    "Space", "Space", "c", "Enter", "Space", "Shift+Enter", "d", "Backspace", "Backspace", "d", "Enter", "Enter", "y",
    "Enter", "y", "Enter", "y", "Backspace", "y", "Backspace", "Backspace", "x", "Control+z", "Control+z",
    "Control+y", "Enter", "Delete", "Control+z",
};

#endif
