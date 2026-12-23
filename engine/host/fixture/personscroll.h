/* The person-scroll document: scroll containers, one right to left with thin bars, one twice its size, and a page longer than the
 * window. The person's mouse, handed to the page's world after its load, drags their thumbs, presses their arrows and tracks, and
 * puts a thumb under the pointer with the middle button and with Shift. Each press reports the events since the last one, where
 * everything is scrolled to, the focused element and the selection, all as Chrome 159.0.8154.112 answers the same acts given it by
 * its DevTools: a drag's moves are no events, a press on a bar neither focuses, selects nor clicks, and the window's own bars scroll
 * though `pointerdown` was canceled.
 * One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
 * before including it. */
#ifndef ENGINE_HOST_FIXTURE_PERSONSCROLL_H
#define ENGINE_HOST_FIXTURE_PERSONSCROLL_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif
#include "solver/engine.h"

static const char HTML_PERSONSCROLL[] =
    "<!doctype html><html><head><style>body{margin:0;height:2000px;font:16px serif}#s,#r,#p{position:absolute;overflo"
    "w:scroll;left:10px;top:40px;width:120px;height:100px}#r{left:200px;direction:rtl;scrollbar-width:thin}#p{left:35"
    "0px;transform:scale(2);transform-origin:0 0}#s>div,#r>div,#p>div{width:200px;height:300px}#z{position:absolute;l"
    "eft:10px;top:300px;width:50px;height:50px}</style></head><body><input id=i><div id=s><div>text to select</div></"
    "div><div id=r><div>text</div></div><div id=p><div>text</div></div><div id=z></div><script>var psL='',psK=0;['poi"
    "nterdown','mousedown','pointermove','mousemove','pointerup','mouseup','click','auxclick','contextmenu','focus','"
    "blur'].forEach(function(t){addEventListener(t,function(e){if(t==='pointerdown'&&e.clientX>1000&&e.clientY<50)e.p"
    "reventDefault();psL+=t+':'+(e.target.id||e.target.localName||'window')+' ';if(t!=='pointerdown')return;var a;if("
    "!psK){psK++;psL='';return}a=[s,r,p].map(function(b){return b.scrollTop+','+b.scrollLeft}).join(' ')+' '+scrollX+"
    "','+scrollY+' '+(document.activeElement.id||document.activeElement.localName)+' ['+getSelection()+']';fetch('/ap"
    "i/psc/'+psK+++'?v='+encodeURIComponent(psL+a));psL=''},true)});i.focus();addEventListener('load',function(){fetc"
    "h('/api/psc-loaded').then(function(){return fetch('/api/psc-held')}).then(psTick)});var psN=0;function psTick(){"
    "if(++psN<400)setTimeout(psTick,0)}</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The person's acts, in order. */
static const EnginePointer PERSONSCROLL_ACTS[] = {
    { ENGINE_POINTER_MOVE, 50, 10, 50, 10, 0, 0, 0, 0, 0, 0, 1 },
    { ENGINE_POINTER_PRESS, 50, 10, 50, 10, 0, 0, 0, 1, 0, 1, 2 },
    { ENGINE_POINTER_RELEASE, 50, 10, 50, 10, 0, 0, 0, 0, 0, 1, 3 },
    { ENGINE_POINTER_MOVE, 122, 95, 122, 95, 72, 85, 0, 0, 0, 0, 4 },
    { ENGINE_POINTER_PRESS, 122, 95, 122, 95, 0, 0, 1, 4, 0, 1, 5 },
    { ENGINE_POINTER_RELEASE, 122, 95, 122, 95, 0, 0, 1, 0, 0, 1, 6 },
    { ENGINE_POINTER_MOVE, 122, 45, 122, 45, 0, -50, 0, 0, 0, 0, 7 },
    { ENGINE_POINTER_PRESS, 122, 45, 122, 45, 0, 0, 0, 1, 0, 1, 8 },
    { ENGINE_POINTER_RELEASE, 122, 45, 122, 45, 0, 0, 0, 0, 0, 1, 9 },
    { ENGINE_POINTER_MOVE, 122, 85, 122, 85, 0, 40, 0, 0, 0, 0, 10 },
    { ENGINE_POINTER_PRESS, 122, 85, 122, 85, 0, 0, 0, 1, 0, 1, 11 },
    { ENGINE_POINTER_MOVE, 122, 75, 122, 75, 0, -10, 0, 1, 0, 0, 12 },
    { ENGINE_POINTER_MOVE, 200, 30, 200, 30, 78, -45, 0, 1, 0, 0, 13 },
    { ENGINE_POINTER_RELEASE, 200, 30, 200, 30, 0, 0, 0, 0, 0, 1, 14 },
    { ENGINE_POINTER_MOVE, 122, 65, 122, 65, -78, 35, 0, 0, 0, 0, 15 },
    { ENGINE_POINTER_PRESS, 122, 65, 122, 65, 0, 0, 0, 1, 0, 1, 16 },
    { ENGINE_POINTER_MOVE, 122, 75, 122, 75, 0, 10, 0, 1, 0, 0, 17 },
    { ENGINE_POINTER_MOVE, 200, 80, 200, 80, 78, 5, 0, 1, 0, 0, 18 },
    { ENGINE_POINTER_RELEASE, 200, 80, 200, 80, 0, 0, 0, 0, 0, 1, 19 },
    { ENGINE_POINTER_MOVE, 122, 118, 122, 118, -78, 38, 0, 0, 0, 0, 20 },
    { ENGINE_POINTER_PRESS, 122, 118, 122, 118, 0, 0, 0, 1, 0, 1, 21 },
    { ENGINE_POINTER_RELEASE, 122, 118, 122, 118, 0, 0, 0, 0, 0, 1, 22 },
    { ENGINE_POINTER_MOVE, 122, 60, 122, 60, 0, -58, 0, 0, 0, 0, 23 },
    { ENGINE_POINTER_PRESS, 122, 60, 122, 60, 0, 0, 0, 1, 0, 1, 24 },
    { ENGINE_POINTER_RELEASE, 122, 60, 122, 60, 0, 0, 0, 0, 0, 1, 25 },
    { ENGINE_POINTER_MOVE, 122, 95, 122, 95, 0, 35, 0, 0, 0, 0, 26 },
    { ENGINE_POINTER_PRESS, 122, 95, 122, 95, 0, 0, 2, 2, 0, 1, 27 },
    { ENGINE_POINTER_RELEASE, 122, 95, 122, 95, 0, 0, 2, 0, 0, 1, 28 },
    { ENGINE_POINTER_MOVE, 66, 132, 66, 132, -56, 37, 0, 0, 0, 0, 29 },
    { ENGINE_POINTER_PRESS, 66, 132, 66, 132, 0, 0, 0, 1, 1, 1, 30 },
    { ENGINE_POINTER_RELEASE, 66, 132, 66, 132, 0, 0, 0, 0, 1, 1, 31 },
    { ENGINE_POINTER_MOVE, 66, 132, 66, 132, 0, 0, 0, 0, 0, 0, 32 },
    { ENGINE_POINTER_PRESS, 66, 132, 66, 132, 0, 0, 0, 1, 0, 1, 33 },
    { ENGINE_POINTER_MOVE, 56, 132, 56, 132, -10, 0, 0, 1, 0, 0, 34 },
    { ENGINE_POINTER_RELEASE, 56, 132, 56, 132, 0, 0, 0, 0, 0, 1, 35 },
    { ENGINE_POINTER_MOVE, 105, 132, 105, 132, 49, 0, 0, 0, 0, 0, 36 },
    { ENGINE_POINTER_PRESS, 105, 132, 105, 132, 0, 0, 0, 1, 0, 1, 37 },
    { ENGINE_POINTER_RELEASE, 105, 132, 105, 132, 0, 0, 0, 0, 0, 1, 38 },
    { ENGINE_POINTER_MOVE, 12, 132, 12, 132, -93, 0, 0, 0, 0, 0, 39 },
    { ENGINE_POINTER_PRESS, 12, 132, 12, 132, 0, 0, 0, 1, 0, 1, 40 },
    { ENGINE_POINTER_RELEASE, 12, 132, 12, 132, 0, 0, 0, 0, 0, 1, 41 },
    { ENGINE_POINTER_MOVE, 292, 136, 292, 136, 280, 4, 0, 0, 0, 0, 42 },
    { ENGINE_POINTER_PRESS, 292, 136, 292, 136, 0, 0, 0, 1, 0, 1, 43 },
    { ENGINE_POINTER_MOVE, 270, 136, 270, 136, -22, 0, 0, 1, 0, 0, 44 },
    { ENGINE_POINTER_RELEASE, 270, 136, 270, 136, 0, 0, 0, 0, 0, 1, 45 },
    { ENGINE_POINTER_MOVE, 206, 75, 206, 75, -64, -61, 0, 0, 0, 0, 46 },
    { ENGINE_POINTER_PRESS, 206, 75, 206, 75, 0, 0, 0, 1, 0, 1, 47 },
    { ENGINE_POINTER_RELEASE, 206, 75, 206, 75, 0, 0, 0, 0, 0, 1, 48 },
    { ENGINE_POINTER_MOVE, 206, 80, 206, 80, 0, 5, 0, 0, 0, 0, 49 },
    { ENGINE_POINTER_PRESS, 206, 80, 206, 80, 0, 0, 0, 1, 0, 1, 50 },
    { ENGINE_POINTER_MOVE, 206, 60, 206, 60, 0, -20, 0, 1, 0, 0, 51 },
    { ENGINE_POINTER_RELEASE, 206, 60, 206, 60, 0, 0, 0, 0, 0, 1, 52 },
    { ENGINE_POINTER_MOVE, 206, 62, 206, 62, 0, 2, 0, 0, 0, 0, 53 },
    { ENGINE_POINTER_PRESS, 206, 62, 206, 62, 0, 0, 0, 1, 0, 1, 54 },
    { ENGINE_POINTER_MOVE, 206, 90, 206, 90, 0, 28, 0, 1, 0, 0, 55 },
    { ENGINE_POINTER_RELEASE, 206, 90, 206, 90, 0, 0, 0, 0, 0, 1, 56 },
    { ENGINE_POINTER_MOVE, 570, 100, 570, 100, 364, 10, 0, 0, 0, 0, 57 },
    { ENGINE_POINTER_PRESS, 570, 100, 570, 100, 0, 0, 0, 1, 0, 1, 58 },
    { ENGINE_POINTER_MOVE, 570, 130, 570, 130, 0, 30, 0, 1, 0, 0, 59 },
    { ENGINE_POINTER_RELEASE, 570, 130, 570, 130, 0, 0, 0, 0, 0, 1, 60 },
    { ENGINE_POINTER_MOVE, 1272, 40, 1272, 40, 702, -90, 0, 0, 0, 0, 61 },
    { ENGINE_POINTER_PRESS, 1272, 40, 1272, 40, 0, 0, 0, 1, 0, 1, 62 },
    { ENGINE_POINTER_MOVE, 1272, 140, 1272, 140, 0, 100, 0, 1, 0, 0, 63 },
    { ENGINE_POINTER_RELEASE, 1272, 140, 1272, 140, 0, 0, 0, 0, 0, 1, 64 },
    { ENGINE_POINTER_MOVE, 1272, 710, 1272, 710, 0, 570, 0, 0, 0, 0, 65 },
    { ENGINE_POINTER_PRESS, 1272, 710, 1272, 710, 0, 0, 0, 1, 0, 1, 66 },
    { ENGINE_POINTER_RELEASE, 1272, 710, 1272, 710, 0, 0, 0, 0, 0, 1, 67 },
    { ENGINE_POINTER_MOVE, 1272, 600, 1272, 600, 0, -110, 0, 0, 0, 0, 68 },
    { ENGINE_POINTER_PRESS, 1272, 600, 1272, 600, 0, 0, 0, 1, 0, 1, 69 },
    { ENGINE_POINTER_RELEASE, 1272, 600, 1272, 600, 0, 0, 0, 0, 0, 1, 70 },
    { ENGINE_POINTER_MOVE, 1272, 3, 1272, 3, 0, -597, 0, 0, 0, 0, 71 },
    { ENGINE_POINTER_PRESS, 1272, 3, 1272, 3, 0, 0, 0, 1, 0, 1, 72 },
    { ENGINE_POINTER_RELEASE, 1272, 3, 1272, 3, 0, 0, 0, 0, 0, 1, 73 },
    { ENGINE_POINTER_MOVE, 1272, 60, 1272, 60, 0, 57, 0, 0, 0, 0, 74 },
    { ENGINE_POINTER_PRESS, 1272, 60, 1272, 60, 0, 0, 0, 1, 0, 1, 75 },
    { ENGINE_POINTER_MOVE, 1272, 10, 1272, 10, 0, -50, 0, 1, 0, 0, 76 },
    { ENGINE_POINTER_RELEASE, 1272, 10, 1272, 10, 0, 0, 0, 0, 0, 1, 77 },
    { ENGINE_POINTER_MOVE, 40, 320, 40, 320, -1232, 310, 0, 0, 0, 0, 78 },
    { ENGINE_POINTER_PRESS, 40, 320, 40, 320, 0, 0, 0, 1, 0, 1, 79 },
    { ENGINE_POINTER_RELEASE, 40, 320, 40, 320, 0, 0, 0, 0, 0, 1, 80 },
    { ENGINE_POINTER_MOVE, 41, 320, 41, 320, 1, 0, 0, 0, 0, 0, 81 },
    { ENGINE_POINTER_PRESS, 41, 320, 41, 320, 0, 0, 0, 1, 0, 1, 82 },
    { ENGINE_POINTER_RELEASE, 41, 320, 41, 320, 0, 0, 0, 0, 0, 1, 83 },
};

#endif
