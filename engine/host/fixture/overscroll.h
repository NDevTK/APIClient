/* css-overscroll-1's overscroll-behavior: its grammar, shorthand and flow-relative names (g and lg rows), and what the
   person's wheel over each of a row of fixed boxes leaves the page's scroll position at (w rows, each read as the next
   wheel's event is dispatched). The exploring session is told it re-executes the person's presented world
   (solver/act_replay.h), and the wheels are relayed to it as that world stated them. Chrome 159.0.8154.112's values for the
   same wheels from its input.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_OVERSCROLL_H
#define ENGINE_HOST_FIXTURE_OVERSCROLL_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_OVERSCROLL[] =
    "<!doctype html><html><head><style>body{margin:0;width:5000px;height:5000px}.b{position:fixed;top:0;width:40px;height:4"
    "0px}.i{height:20px}.n{overflow:auto;height:30px}</style></head><body><div class=b style=\"left:0px;overflow:auto;overs"
    "croll-behavior:auto\"><div class=i></div></div><div class=b style=\"left:50px;overflow:auto;overscroll-behavior:contai"
    "n\"><div class=i></div></div><div class=b style=\"left:100px;overflow:auto;overscroll-behavior:auto contain\"><div cla"
    "ss=i></div></div><div class=b style=\"left:150px;overflow:auto;overscroll-behavior:contain auto\"><div class=i></div><"
    "/div><div class=b style=\"left:200px;overflow:hidden;overscroll-behavior:contain\"><div class=i></div></div><div class"
    "=b style=\"left:250px;;overscroll-behavior:contain\"><div class=i></div></div><div class=b style=\"left:300px;overflow"
    ":clip;overscroll-behavior:contain\"><div class=i></div></div><div class=b style=\"left:350px;overflow:auto;overscroll-"
    "behavior:none\"><div class=i></div></div><div class=b style=\"left:400px;overflow:auto;overscroll-behavior:chain\"><di"
    "v class=i></div></div><div class=b style=\"left:450px;overflow:auto;overscroll-behavior-inline:contain\"><div class=i>"
    "</div></div><div class=b style=\"left:500px;overflow:auto;height:60px;overscroll-behavior:contain\"><div class=n><div "
    "style=\"height:50px\"></div></div></div><div id=d></div>"
    "<script>"
    "var n=0,g=[].slice.call(document.querySelectorAll('.b')),q=function(k,v){fetch('/api/osb/'+k+'?v='+encodeURIComponent("
    "v))};addEventListener('wheel',function(e){var k=n++;if(k)q('w'+k,scrollX+','+scrollY+(k>30?','+document.querySelector("
    "'.n').scrollTop:''))},{passive:false});['contain','none auto','AUTO CONTAIN','auto auto','chain','contain none auto','"
    "hidden','inherit','contain var(--x,none)'].forEach(function(v,i){d.style.cssText='';d.style.overscrollBehavior=v;var c"
    "=getComputedStyle(d);q('g'+i,CSS.supports('overscroll-behavior',v)+'|'+d.style.cssText+'|'+c.overscrollBehavior+'|'+c."
    "overscrollBehaviorX+'|'+c.overscrollBehaviorY+'|'+c.overscrollBehaviorInline+'|'+c.overscrollBehaviorBlock)});d.style."
    "cssText='display:none;writing-mode:vertical-rl;overscroll-behavior-inline:contain;overscroll-behavior-block:none';q('l"
    "g',d.style.cssText+'|'+getComputedStyle(d).overscrollBehavior);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* The person's acts as the person's world states them (`person.act`'s fields), after the document completed: a wheel of each
   (deltaX, deltaY) at (clientX, clientY) over the box's content, `parse#` numbering the document's nodes in parse order. */
#define TF_OVERSCROLL_AT(target, x, y, dx, dy) \
    "wheel\t\tparse#" target "\t{\"clientX\":" x ",\"clientY\":" y ",\"screenX\":" x ",\"screenY\":" y ",\"deltaX\":" dx \
    ",\"deltaY\":" dy ",\"modifiers\":0}\tnone\tcomplete"
static const char *const TF_OVERSCROLL_ACTS[] = {
    TF_OVERSCROLL_AT("6", "5", "5", "0", "3"),
    TF_OVERSCROLL_AT("6", "5", "5", "5", "0"),
    TF_OVERSCROLL_AT("6", "5", "5", "7", "7"),
    TF_OVERSCROLL_AT("8", "55", "5", "0", "3"),
    TF_OVERSCROLL_AT("8", "55", "5", "5", "0"),
    TF_OVERSCROLL_AT("8", "55", "5", "7", "7"),
    TF_OVERSCROLL_AT("10", "105", "5", "0", "3"),
    TF_OVERSCROLL_AT("10", "105", "5", "5", "0"),
    TF_OVERSCROLL_AT("10", "105", "5", "7", "7"),
    TF_OVERSCROLL_AT("12", "155", "5", "0", "3"),
    TF_OVERSCROLL_AT("12", "155", "5", "5", "0"),
    TF_OVERSCROLL_AT("12", "155", "5", "7", "7"),
    TF_OVERSCROLL_AT("14", "205", "5", "0", "3"),
    TF_OVERSCROLL_AT("14", "205", "5", "5", "0"),
    TF_OVERSCROLL_AT("14", "205", "5", "7", "7"),
    TF_OVERSCROLL_AT("16", "255", "5", "0", "3"),
    TF_OVERSCROLL_AT("16", "255", "5", "5", "0"),
    TF_OVERSCROLL_AT("16", "255", "5", "7", "7"),
    TF_OVERSCROLL_AT("18", "305", "5", "0", "3"),
    TF_OVERSCROLL_AT("18", "305", "5", "5", "0"),
    TF_OVERSCROLL_AT("18", "305", "5", "7", "7"),
    TF_OVERSCROLL_AT("20", "355", "5", "0", "3"),
    TF_OVERSCROLL_AT("20", "355", "5", "5", "0"),
    TF_OVERSCROLL_AT("20", "355", "5", "7", "7"),
    TF_OVERSCROLL_AT("22", "405", "5", "0", "3"),
    TF_OVERSCROLL_AT("22", "405", "5", "5", "0"),
    TF_OVERSCROLL_AT("22", "405", "5", "7", "7"),
    TF_OVERSCROLL_AT("24", "455", "5", "0", "3"),
    TF_OVERSCROLL_AT("24", "455", "5", "5", "0"),
    TF_OVERSCROLL_AT("24", "455", "5", "7", "7"),
    TF_OVERSCROLL_AT("26", "505", "5", "0", "10"),
    TF_OVERSCROLL_AT("26", "505", "5", "0", "15"),
    TF_OVERSCROLL_AT("26", "505", "5", "0", "20"),
    TF_OVERSCROLL_AT("4", "900", "300", "0", "1"),
};

#endif
