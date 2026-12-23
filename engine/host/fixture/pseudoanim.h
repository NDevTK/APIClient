/* CSS animations, transitions and animate() on ::before and ::after: their values, their place in getAnimations(), the
   pseudoElement of their events, and none without a box (CSS Animations Level 2 §2, CSS Transitions Level 2 §3). Chrome
   159.0.8154.112's values.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_PSEUDOANIM_H
#define ENGINE_HOST_FIXTURE_PSEUDOANIM_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_PSEUDOANIM[] =
    "<!doctype html><html><head><style>@keyframes m{from{margin-left:0;opacity:0}to{margin-left:40px;opacity:.8}}@keyframes"
    " q{from{width:0}to{width:80px}}#a::before{content:\"x\";animation:m 1s linear -.25s paused;color:#f00}#a::after{conten"
    "t:\"y\";animation:q 1s linear -.5s paused;display:block}#a{animation:q 1s linear -.25s paused}#b::before{content:\"z\""
    ";left:0;position:relative}#b.on::before{left:40px;color:#00f;transition:left 80ms linear}#c::before{content:none;anima"
    "tion:m 1s}#d::after{content:\"w\";animation:m 60ms linear 1 forwards}</style></head><body><div id=a>a</div><div id=b>b"
    "</div><div id=c>c</div><div id=d>d</div><div id=e>e</div>"
    "<script>"
    "var m=0,D=document;function L(){fetch('/api/psa/'+(m++)+'?v='+encodeURIComponent([].join.call(arguments,'|')))}functio"
    "n N(x){return (x.id||x.animationName||x.transitionProperty)+':'+(x.effect.pseudoElement||'')}function G(e,p,k){return "
    "getComputedStyle(e,p)[k]}L(G(a,'::before','marginLeft'),G(a,'::before','opacity'),G(a,'::after','width'),G(a,null,'wid"
    "th'));L(a.getAnimations().map(N),a.getAnimations({subtree:true}).map(N),a.getAnimations({pseudoElement:'::after'}).map"
    "(N));L(c.getAnimations({subtree:true}).length,D.getAnimations().map(N));var x=a.getAnimations({subtree:true})[1];L(x.e"
    "ffect.target===a,x.effect.getKeyframes().length,x.playState);x.currentTime=500;L(G(a,'::before','marginLeft'));G(b,'::"
    "before','left');b.className='on';var t=b.getAnimations({subtree:true});L(t.map(N),G(b,'::before','color'));t[0].pause("
    ");t[0].currentTime=20;L(G(b,'::before','left'));t[0].play();b.addEventListener('transitionend',function(e){L('te',e.ps"
    "eudoElement,e.propertyName,e.target===b,G(b,'::before','left'))});d.addEventListener('animationend',function(e){L('ae'"
    ",e.pseudoElement,e.animationName,e.elapsedTime,G(d,'::after','marginLeft'))});var w=b.animate({width:['0px','40px'],di"
    "splay:['block','block']},{duration:100,pseudoElement:'::before',id:'w'});w.pause();w.currentTime=25;L(G(b,'::before','"
    "width'),G(b,'::before','display'),b.getAnimations({subtree:true}).map(N));w.cancel();var v=e.animate({opacity:[0,1]},{"
    "duration:100,pseudoElement:'::before'});L(v.playState,e.getAnimations({subtree:true}).length);var h=a;h.style.display="
    "'none';L(h.getAnimations({subtree:true}).length,x.playState);h.style.display='';h.id='a2';L(h.getAnimations({subtree:t"
    "rue}).length);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
