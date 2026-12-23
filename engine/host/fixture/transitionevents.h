/* The document of CSS Transitions Level 2 §5.1's events (core/animation/css_transition_events.h): the TransitionEvents a
   transition with no delay, a delay, a negative delay and two properties queues, one cancelled by `display: none` and one
   reversed on its way, with the members and flags of each, and the handler of the last, which Chrome has as an IDL
   attribute and no content attribute.
   Chrome 159.0.8154.112's values; a cancelled one's elapsedTime is the moment's and left out.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_TRANSITIONEVENTS_H
#define ENGINE_HOST_FIXTURE_TRANSITIONEVENTS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TRANSITIONEVENTS[] =
    "<!doctype html><html><head><style>.t{opacity:1;width:9px;transition:opacity 60ms linear}</style></head><body><div id=a c"
    "lass=t>a</div><div id=b class=t style=\"transition-delay:40ms\">b</div><div id=c class=t style=\"transition-delay:-20ms\">c<"
    "/div><div id=d class=t style=\"transition:opacity 60ms linear,width 40ms linear 20ms\">d</div><div id=e class=t style=\"tra"
    "nsition-duration:5s\">e</div><div id=f class=t style=\"transition-duration:5s\">f</div><div id=g class=t ontransitionend=\"L"
    ".g.push('attr')\">g</div>"
    "<script>"
    "var D=document,U='/api/tev/',L={};'abcdefg'.split('').forEach(function(k){L[k]=[];var e=D.getElementById(k);['transition"
    "run','transitionstart','transitionend','transitioncancel'].forEach(function(t){e.addEventListener(t,function(v){L[k].pus"
    "h(t.slice(10)+(t=='transitioncancel'||k=='f'?'':v.elapsedTime)+(k=='d'?v.propertyName:'')+(k=='a'?[v.propertyName,v.bubb"
    "les,v.cancelable,v.composed,v.isTrusted,v.pseudoElement===''].join(','):''))})})});var G=D.getElementById('g');L.g.push("
    "typeof G.ontransitionend);G.ontransitionend=function(v){L.g.push('idl'+v.type)};function say(k,v){fetch(U+k+'?v='+encode"
    "URIComponent(v))}function E(k){return D.getElementById(k).style}function f(q){requestAnimationFrame(function(){requestAn"
    "imationFrame(q)})}f(function(){'abcdefg'.split('').forEach(function(k){E(k).opacity='0.5'});E('d').width='20px';f(functi"
    "on(){f(function(){E('e').display='none';E('f').opacity='1';setTimeout(function(){E('f').transition='none';E('e').transit"
    "ion='none';f(function(){for(var k in L)say(k,(k=='d'?L[k].sort():L[k]).join(' '))})},300)})})});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
