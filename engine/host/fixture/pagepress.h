/* The page press document: a press in a block that holds blocks and a run of inline content beside them, on the link in that
   run and beside every kind of box, and a drag across them. Each case states after each act the document's selection, by the ids
   of its points' elements and their offsets, and the events, the click and the hash change it makes among them. The values are
   Chrome 159.0.8154.112's for this page's own bytes under the same acts.
   One of test_forced.c's exploring documents (its TF_DOCS table), run as the person's world. It ends with TF_CANVAS_INK,
   which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PAGEPRESS_H
#define ENGINE_HOST_FIXTURE_PAGEPRESS_H
#include "fixture/person_keys.h"
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PAGEPRESS[] =
    "<!doctype html><html><meta charset=utf-8><style>body{margin:0;font:16px/20px Arial}p{margin:0}#c{margin:20px 0}#w{display:contents}"
    "</style><body><p id=a>first</p>text <a id=k href='#x'>Learn more</a> tail<p id=c>second</p><div id=w><p id=e>inner one</p>"
    "<p id=f>inner two</p></div><b id=g><i id=gi>deep</i></b><img id=m width=40 height=20 style='vertical-align:top'><p id=z>last</p>"
    "<script>"
    "var D='MouseDown ',M='MouseMove ',U='MouseUp ',ppL={},ppO=[],ppN=0,ppC=0,ppK=["
    "[D+'60,30',U+'60,30'],[D+'600,30',U+'600,30'],[D+'600,50',U+'600,50'],[D+'600,90',U+'600,90'],"
    "[D+'600,150',U+'600,150'],[D+'10,150',U+'10,150'],[D+'60,150',U+'60,150'],[D+'600,300',U+'600,300'],"
    "[D+'100,30',U+'100,30'],[D+'5,110',U+'5,110'],[D+'30,10',M+'60,30',M+'600,90',M+'20,150',U+'20,150']"
    "];"
    "'selectionchange selectstart click hashchange'.split(' ').forEach(function(t){addEventListener(t,function(e){"
    "ppL[t+'@'+(e.target.nodeType===3?'#':'')+(ppI(e.target))]=1},true)});"
    "function ppI(n){return n===document?'doc':n.id||(n.nodeType===3?ppI(n.parentNode):n.nodeName)}"
    "function ppS(){var s=getSelection();if(!s.anchorNode)return 'none';return [s.anchorNode,s.focusNode].map(function(n,i){"
    "return (n.nodeType===3?'#'+[].indexOf.call(n.parentNode.childNodes,n):'')+ppI(n)+(i?s.focusOffset:s.anchorOffset)}).join('-')+"
    "s.direction[0]}"
    "function ppGo(){getSelection().removeAllRanges();ppO=[];ppN=0;setTimeout(function(){ppL={};tfNext()},40)}"
    "function ppOn(e){if(e.key==='Shift'||e.key==='Control')return;setTimeout(function(){"
    "ppO.push(ppS()+Object.keys(ppL).sort().map(function(t){return '.'+t}).join(''));ppL={};if(++ppN<ppK[ppC].length)return tfNext();"
    "fetch('/api/pgpress/'+ppC+'?v='+encodeURIComponent(ppO.join('_')));if(++ppC<ppK.length)ppGo()},40)}"
    "'keyup mousedown mousemove mouseup'.split(' ').forEach(function(t){addEventListener(t,ppOn,true)});"
    TF_PERSON_KEYS_JS("pgpress")
    "addEventListener('load',ppGo);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The keys of the page's list, in its order. */
static const char *const PAGEPRESS_ACTS[] = {
    "MouseDown 60,30", "MouseUp 60,30", "MouseDown 600,30", "MouseUp 600,30", "MouseDown 600,50", "MouseUp 600,50",
    "MouseDown 600,90", "MouseUp 600,90", "MouseDown 600,150", "MouseUp 600,150", "MouseDown 10,150",
    "MouseUp 10,150", "MouseDown 60,150", "MouseUp 60,150", "MouseDown 600,300", "MouseUp 600,300",
    "MouseDown 100,30", "MouseUp 100,30", "MouseDown 5,110", "MouseUp 5,110", "MouseDown 30,10", "MouseMove 60,30",
    "MouseMove 600,90", "MouseMove 20,150", "MouseUp 20,150",
};

#endif
