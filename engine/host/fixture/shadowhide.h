/* `display: none` on a shadow host whose tree and slotted child run transitions and an animation (css-transitions-2 §3, css-animations-2
   §2.1): what is cancelled, and in which order its events reach. Chrome 159.0.8154.112's values.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SHADOWHIDE_H
#define ENGINE_HOST_FIXTURE_SHADOWHIDE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SHADOWHIDE[] =
    "<!doctype html><html><head></head><body><div id=h1><b id=l class=t>l</b></div><div id=af class=t>af</div>"
    "<script>"
    "var D=document,U='/api/shd/',r=h1.attachShadow({mode:'open'}),V=[];r.innerHTML=\"<style>@keyframes in{from{opacity:.5}"
    "}.t,::slotted(*){transition:opacity 1s linear}</style><p id=p class=t>p</p><slot id=s class=t></slot><i id=ai style='a"
    "nimation:in 1s'>a</i>\";var E=[r.getElementById('p'),r.getElementById('s'),D.getElementById('l'),D.getElementById('af'"
    ")];[D,r].forEach(function(t){['transitioncancel','animationcancel'].forEach(function(y){t.addEventListener(y,function("
    "e){if(e.target.getRootNode()==t)V.push(y+':'+e.target.id)},true)})});function f(q){requestAnimationFrame(function(){re"
    "questAnimationFrame(function(){setTimeout(q,0)})})}f(function(){E.forEach(function(e){e.style.opacity='0.2'});f(functi"
    "on(){var n=[D.getAnimations().length,r.getAnimations().length];h1.style.display='none';f(function(){n.push(D.getAnimat"
    "ions().length,r.getAnimations().length);fetch(U+'none?v='+encodeURIComponent(V.join(' ')+' '+n));E[3].style.transition"
    "='none'})})});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
