/* The person-pointer document: overlapping boxes, a disabled button and a label, whose listeners write down every pointer and
   mouse event with the elements that match `:hover` and `:active`. The exploring session is told it re-executes the
   person's presented world (solver/act_replay.h), and the person's moves, presses and releases are relayed to it as that
   world stated them. The questions are the events of each act, their order, targets and attributes: a move between boxes,
   a drag, a captured drag (Shift), a press whose pointerdown is canceled (Alt), a double click, the secondary button,
   two buttons at once, a disabled button and a label. Values as Chrome 159.0.8154.112 gives them for the same input.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PERSONPOINTER_H
#define ENGINE_HOST_FIXTURE_PERSONPOINTER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

/* In the parse's order after html, head and body: #a is `parse#4`, #b, #c, #q, #l, #i and #z `parse#10`. */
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
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The person's acts as the person's world states them (`person.act`'s fields), after the document completed, due on no
   reply. Each has its own clientX, by which the document tells their events apart. */
#define TF_PERSONPOINTER_ACT(kind, target, x, y, mx, my, button, buttons, modifiers, clicks, act) \
    kind "\t\t" target "\t{\"clientX\":" x ",\"clientY\":" y ",\"screenX\":" x ",\"screenY\":" y ",\"movementX\":" mx \
    ",\"movementY\":" my ",\"button\":" button ",\"buttons\":" buttons ",\"modifiers\":" modifiers ",\"clicks\":" clicks \
    ",\"act\":" act "}\tnone\tcomplete"
static const char *const TF_PERSONPOINTER_ACTS[] = {
    TF_PERSONPOINTER_ACT("move", "parse#1", "600", "600", "0", "0", "0", "0", "0", "0", "1"),
    TF_PERSONPOINTER_ACT("move", "parse#5", "50", "50", "-550", "-550", "0", "0", "0", "0", "2"),
    TF_PERSONPOINTER_ACT("move", "parse#5", "55", "52", "5", "2", "0", "0", "0", "0", "3"),
    TF_PERSONPOINTER_ACT("move", "parse#4", "150", "150", "95", "98", "0", "0", "0", "0", "4"),
    TF_PERSONPOINTER_ACT("move", "parse#6", "350", "50", "200", "-100", "0", "0", "0", "0", "5"),
    TF_PERSONPOINTER_ACT("press", "parse#6", "351", "50", "0", "0", "0", "1", "0", "1", "6"),
    TF_PERSONPOINTER_ACT("move", "parse#4", "151", "151", "-200", "101", "0", "1", "0", "0", "7"),
    TF_PERSONPOINTER_ACT("release", "parse#4", "152", "151", "0", "0", "0", "0", "0", "1", "8"),
    TF_PERSONPOINTER_ACT("move", "parse#6", "352", "50", "200", "-101", "0", "0", "0", "0", "9"),
    TF_PERSONPOINTER_ACT("press", "parse#6", "353", "50", "0", "0", "0", "1", "1", "1", "10"),
    TF_PERSONPOINTER_ACT("move", "parse#6", "153", "153", "-200", "103", "0", "1", "1", "0", "11"),
    TF_PERSONPOINTER_ACT("release", "parse#6", "154", "153", "0", "0", "0", "0", "0", "1", "12"),
    TF_PERSONPOINTER_ACT("move", "parse#6", "354", "50", "200", "-103", "0", "0", "0", "0", "13"),
    TF_PERSONPOINTER_ACT("press", "parse#6", "355", "50", "0", "0", "0", "1", "4", "1", "14"),
    TF_PERSONPOINTER_ACT("move", "parse#6", "356", "50", "1", "0", "0", "1", "0", "0", "15"),
    TF_PERSONPOINTER_ACT("release", "parse#6", "357", "50", "0", "0", "0", "0", "0", "1", "16"),
    TF_PERSONPOINTER_ACT("press", "parse#6", "358", "50", "0", "0", "0", "1", "0", "2", "17"),
    TF_PERSONPOINTER_ACT("release", "parse#6", "359", "50", "0", "0", "0", "0", "0", "2", "18"),
    TF_PERSONPOINTER_ACT("press", "parse#6", "360", "50", "0", "0", "2", "2", "0", "1", "19"),
    TF_PERSONPOINTER_ACT("release", "parse#6", "361", "50", "0", "0", "2", "0", "0", "1", "20"),
    TF_PERSONPOINTER_ACT("press", "parse#6", "362", "50", "0", "0", "0", "1", "0", "1", "21"),
    TF_PERSONPOINTER_ACT("press", "parse#6", "363", "50", "0", "0", "2", "3", "0", "1", "22"),
    TF_PERSONPOINTER_ACT("release", "parse#6", "364", "50", "0", "0", "2", "1", "0", "1", "23"),
    TF_PERSONPOINTER_ACT("release", "parse#6", "365", "50", "0", "0", "0", "0", "0", "1", "24"),
    TF_PERSONPOINTER_ACT("move", "parse#7", "330", "130", "-35", "80", "0", "0", "0", "0", "25"),
    TF_PERSONPOINTER_ACT("press", "parse#7", "331", "130", "0", "0", "0", "1", "0", "1", "26"),
    TF_PERSONPOINTER_ACT("release", "parse#7", "332", "130", "0", "0", "0", "0", "0", "1", "27"),
    TF_PERSONPOINTER_ACT("move", "parse#8", "310", "205", "-22", "75", "0", "0", "0", "0", "28"),
    TF_PERSONPOINTER_ACT("press", "parse#8", "311", "205", "0", "0", "0", "1", "0", "1", "29"),
    TF_PERSONPOINTER_ACT("release", "parse#8", "312", "205", "0", "0", "0", "0", "0", "1", "30"),
    TF_PERSONPOINTER_ACT("move", "parse#10", "510", "310", "198", "105", "0", "0", "0", "0", "31"),
    TF_PERSONPOINTER_ACT("pointer-leave", "document", "1290", "310", "0", "0", "0", "0", "0", "0", "32"),
};

#endif
