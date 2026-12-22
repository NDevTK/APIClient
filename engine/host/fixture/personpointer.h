/* The person-pointer document: overlapping boxes, a disabled button and a label, whose listeners write down every pointer and
   mouse event with the elements that match `:hover` and `:active`. It runs in the person's own world, which does not fork, and
   the person's moves, presses and releases are handed to it as the zone hands them (engine_person_pointer), so the hit test
   finds each one's target. The questions are the events of each act, their order, targets and attributes: a move between boxes,
   a drag, a captured drag (Shift), a press whose pointerdown is canceled (Alt), a double click, the secondary button,
   two buttons at once, a disabled button and a label. Values as Chrome 159.0.8154.112 gives them for the same input, the
   pressure as for a mouse under X11: 0.5 while a button is held.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PERSONPOINTER_H
#define ENGINE_HOST_FIXTURE_PERSONPOINTER_H
#include "solver/engine.h"
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* The host hands the acts at the payment after it saw /api/pp-loaded, which pays /api/pp-held too, and the timers then run
   until the acts are taken. */
static const char HTML_PERSONPOINTER[] =
    "<!doctype html><html><body style='margin:0;user-select:none'><div id=a  style='position:absolute;box"
    "-sizing:border-box;left:0px;top:0px;width:200px;height:200px'><div id=b  style='position:absolute;bo"
    "x-sizing:border-box;left:20px;top:20px;width:100px;height:100px'></div></div><div id=c  style='posit"
    "ion:absolute;box-sizing:border-box;left:300px;top:0px;width:100px;height:100px'></div><button id=q d"
    "isabled style='position:absolute;box-sizing:border-box;left:300px;top:120px;width:50px;height:30px'>"
    "</button><label id=l for=i style='position:absolute;box-sizing:border-box;left:300px;top:200px;width"
    ":50px;height:30px'>lab</label><input id=i type=checkbox style='position:absolute;left:400px;top:300p"
    "x'><div id=z  style='position:absolute;box-sizing:border-box;left:500px;top:300px;width:50px;height:"
    "50px'></div><script>"
    "var ppL={},ppD=document,ppN=function(e){return e?e.id||e.localName||'doc':'-'},ppH=function(s){var h"
    "=ppD.querySelectorAll(s);return h.length?ppN(h[h.length-1]):'-'};'pointerover pointerenter pointerou"
    "t pointerleave pointermove pointerdown pointerup gotpointercapture lostpointercapture mouseover mous"
    "eenter mouseout mouseleave mousemove mousedown mouseup click dblclick auxclick contextmenu'.split(' "
    "').forEach(function(t){ppD.addEventListener(t,function ppOn(e){if(e.target===ppD)return;(ppL[e.clien"
    "tX]=ppL[e.clientX]||[]).push([t.replace('pointer','p').replace('mouse','m'),ppN(e.target),ppN(e.rela"
    "tedTarget),e.button+'/'+e.buttons,e.detail,e.movementX+'/'+e.movementY,e.pressure,e.isPrimary,ppH(':"
    "hover'),ppH(':active')].map(function(v){return v===undefined?'':v}).join('.'));if(t==='pointerdown'&"
    "&e.shiftKey)e.target.setPointerCapture(e.pointerId);if(t==='pointerdown'&&e.altKey)e.preventDefault("
    ");if(t==='mousemove'&&e.target.id==='z')for(var k in ppL)fetch('/api/pp/'+k+'?v='+ppL[k].join('_'));"
    "if(t==='mouseleave'&&e.target.localName==='html')fetch('/api/pp-leave?v='+ppN(e.relatedTarget)+'.'+p"
    "pH(':hover'));},true)});"
    "addEventListener('load',function(){fetch('/api/pp-loaded').then(function(){return fetch('/api/pp-held')})"
    ".then(ppTick)});"
    "var ppK=0;function ppTick(){if(++ppK<400)setTimeout(ppTick,0)}</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The person's acts, in order. Each has its own client_x, by which the document tells their events apart. */
static const EnginePointer PERSONPOINTER_ACTS[] = {
    { ENGINE_POINTER_MOVE, 600, 600, 600, 600, 0, 0, 0, 0, 0, 0, 1 },
    { ENGINE_POINTER_MOVE, 50, 50, 50, 50, -550, -550, 0, 0, 0, 0, 2 },
    { ENGINE_POINTER_MOVE, 55, 52, 55, 52, 5, 2, 0, 0, 0, 0, 3 },
    { ENGINE_POINTER_MOVE, 150, 150, 150, 150, 95, 98, 0, 0, 0, 0, 4 },
    { ENGINE_POINTER_MOVE, 350, 50, 350, 50, 200, -100, 0, 0, 0, 0, 5 },
    { ENGINE_POINTER_PRESS, 351, 50, 351, 50, 0, 0, 0, 1, 0, 1, 6 },
    { ENGINE_POINTER_MOVE, 151, 151, 151, 151, -200, 101, 0, 1, 0, 0, 7 },
    { ENGINE_POINTER_RELEASE, 152, 151, 152, 151, 0, 0, 0, 0, 0, 1, 8 },
    { ENGINE_POINTER_MOVE, 352, 50, 352, 50, 200, -101, 0, 0, 0, 0, 9 },
    { ENGINE_POINTER_PRESS, 353, 50, 353, 50, 0, 0, 0, 1, 1, 1, 10 },
    { ENGINE_POINTER_MOVE, 153, 153, 153, 153, -200, 103, 0, 1, 1, 0, 11 },
    { ENGINE_POINTER_RELEASE, 154, 153, 154, 153, 0, 0, 0, 0, 0, 1, 12 },
    { ENGINE_POINTER_MOVE, 354, 50, 354, 50, 200, -103, 0, 0, 0, 0, 13 },
    { ENGINE_POINTER_PRESS, 355, 50, 355, 50, 0, 0, 0, 1, 4, 1, 14 },
    { ENGINE_POINTER_MOVE, 356, 50, 356, 50, 1, 0, 0, 1, 0, 0, 15 },
    { ENGINE_POINTER_RELEASE, 357, 50, 357, 50, 0, 0, 0, 0, 0, 1, 16 },
    { ENGINE_POINTER_PRESS, 358, 50, 358, 50, 0, 0, 0, 1, 0, 2, 17 },
    { ENGINE_POINTER_RELEASE, 359, 50, 359, 50, 0, 0, 0, 0, 0, 2, 18 },
    { ENGINE_POINTER_PRESS, 360, 50, 360, 50, 0, 0, 2, 2, 0, 1, 19 },
    { ENGINE_POINTER_RELEASE, 361, 50, 361, 50, 0, 0, 2, 0, 0, 1, 20 },
    { ENGINE_POINTER_PRESS, 362, 50, 362, 50, 0, 0, 0, 1, 0, 1, 21 },
    { ENGINE_POINTER_PRESS, 363, 50, 363, 50, 0, 0, 2, 3, 0, 1, 22 },
    { ENGINE_POINTER_RELEASE, 364, 50, 364, 50, 0, 0, 2, 1, 0, 1, 23 },
    { ENGINE_POINTER_RELEASE, 365, 50, 365, 50, 0, 0, 0, 0, 0, 1, 24 },
    { ENGINE_POINTER_MOVE, 330, 130, 330, 130, -35, 80, 0, 0, 0, 0, 25 },
    { ENGINE_POINTER_PRESS, 331, 130, 331, 130, 0, 0, 0, 1, 0, 1, 26 },
    { ENGINE_POINTER_RELEASE, 332, 130, 332, 130, 0, 0, 0, 0, 0, 1, 27 },
    { ENGINE_POINTER_MOVE, 310, 205, 310, 205, -22, 75, 0, 0, 0, 0, 28 },
    { ENGINE_POINTER_PRESS, 311, 205, 311, 205, 0, 0, 0, 1, 0, 1, 29 },
    { ENGINE_POINTER_RELEASE, 312, 205, 312, 205, 0, 0, 0, 0, 0, 1, 30 },
    { ENGINE_POINTER_MOVE, 510, 310, 510, 310, 198, 105, 0, 0, 0, 0, 31 },
    { ENGINE_POINTER_LEAVE, 1290, 310, 1290, 310, 0, 0, 0, 0, 0, 0, 32 },
};

#endif
