/* The style change event over the shadow-including tree (core/animation/style_change_event.h): which elements of a shadow
   tree, slotted, unassigned and in a slot's fallback start transitions and animations and ask for their style's images, the
   order of what starts, and what a change of assignment and `display: none` on the host cancel. Chrome 159.0.8154.112's
   values, and the images it asks for under /api/ssr. An `@keyframes` rule of the document names no animation in a shadow
   tree there.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SHADOWSTYLE_H
#define ENGINE_HOST_FIXTURE_SHADOWSTYLE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SHADOWSTYLE[] =
    "<!doctype html><html><head><style>@keyframes ot{from{opacity:0}}.t{transition:opacity 1s linear}</style></head><body><di"
    "v id=h1><span id=as slot=s class=t style=\"background-image:url(/api/ssr/slotted)\">as</span><span id=un class=t style=\"ba"
    "ckground-image:url(/api/ssr/unslotted)\"><i style=\"background-image:url(/api/ssr/under)\">un</i></span></div><div id=af cl"
    "ass=t>af</div>"
    "<script>"
    "var D=document,U='/api/ss/',o=[],r=h1.attachShadow({mode:'open'});r.innerHTML=\"<style>@keyframes in{from{opacity:.5}}.t,"
    "::slotted(*){transition:opacity 1s linear}#p::before{content:'';-webkit-mask-image:url(/api/ssr/mask)}#p{background-imag"
    "e:url(/api/ssr/shadow)}</style><p id=p class=t>p</p><slot id=s name=s class=t><b id=fb class=t style='background-image:u"
    "rl(/api/ssr/fallback-hidden)'>fb</b></slot><slot id=e name=e><b id=fe class=t style='background-image:url(/api/ssr/fallb"
    "ack)'>fe</b></slot><i id=ai style='animation:in 1s'>a</i><i id=ao style='animation:ot 1s'>b</i><div id=ne></div>\";var n="
    "r.getElementById('ne').attachShadow({mode:'closed'});n.innerHTML=\"<style>.t{transition:opacity 1s linear}</style><p id=n"
    "p class=t style='background-image:url(/api/ssr/nested)'>np</p>\";var g=function(t,i){return t.getElementById(i)},E=[g(r,'"
    "p'),g(r,'s'),g(r,'fb'),g(r,'fe'),g(n,'np'),D.getElementById('as'),D.getElementById('un'),D.getElementById('af')],V=[];[D"
    ",r,n].forEach(function(t,i){['transitionrun','transitioncancel','animationstart','animationcancel'].forEach(function(y){"
    "t.addEventListener(y,function(e){if(e.target.getRootNode()==t)V.push(y+':'+e.target.id)},true)})});function ids(a){retur"
    "n a.map(function(x){return E.concat(g(r,'ai'),g(r,'ao')).filter(function(e){return e.getAnimations().indexOf(x)>=0}).map"
    "(function(e){return e.id}).join('+')}).join(',')}function all(){return ids(D.getAnimations())+';'+ids(r.getAnimations())"
    "+';'+ids(n.getAnimations())}function say(k){fetch(U+k+'?v='+encodeURIComponent(o.join('|')));o=[]}function f(q){requestA"
    "nimationFrame(function(){requestAnimationFrame(function(){setTimeout(q,0)})})}f(function(){E.forEach(function(e){e.style"
    ".opacity='0.2'});f(function(){o.push(V.sort().join(' '),all(),ids(h1.getAnimations({subtree:true})),E.map(function(e){re"
    "turn e.getAnimations().length}).join(''));V=[];say('start');E[5].slot='';E[2].style.opacity='0.6';f(function(){o.push(V."
    "sort().join(' '),all(),getComputedStyle(E[2]).opacity);V=[];say('unslot');h1.style.display='none';f(function(){o.push(V."
    "join(' '),all());say('none');E.forEach(function(e){e.style.transition='none'})})})})});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
