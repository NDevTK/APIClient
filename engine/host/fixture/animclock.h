/* The time an endless animation is at where no frame moved it: Web Animations Level 1 §4.3.1 "Document timelines" as Blink's
   AnimationClock answers outside a frame, one time a task, and the iteration events of a listener added later. The rows are what
   Chrome 159.0.8154.112 answers.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ANIMCLOCK_H
#define ENGINE_HOST_FIXTURE_ANIMCLOCK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ANIMCLOCK[] =
    "<!doctype html><html><head><style>@keyframes sp{from{margin-left:0}to{margin-left:100px}}#a{width:9px;height:9px;anima"
    "tion:sp 100ms linear infinite}</style></head><body><div id=a></div><div id=b></div>"
    "<script>"
    "var U='/api/acl/',D=document,seen=[],first;function L(n,v){fetch(U+n+'?v='+encodeURIComponent(v))}function busy(){for("
    "var i=0,x=0;i<20000;i++)x+=i;return x}setTimeout(function(){ var t=D.timeline.currentTime,n=a.getAnimations()[0],c=n.c"
    "urrentTime,m=parseFloat(getComputedStyle(a).marginLeft),p=performance.now(); L('near',Math.abs(p-t)<40);L('moves',c>10"
    "0);L('style',Math.abs(m-c%100)<.01);busy(); L('one',D.timeline.currentTime===t&&n.currentTime===c&&parseFloat(getCompu"
    "tedStyle(a).marginLeft)===m);L('state',n.playState); var w=c;a.addEventListener('animationiteration',function(e){seen."
    "push(Math.round(e.elapsedTime*10));if(seen.length==4){L('late',seen[0]*100>w);L('each',seen.every(function(v,i){return"
    " !i||v-seen[i-1]==1}));L('target',e.target===a&&e.animationName=='sp');a.style.animation='none';getComputedStyle(a).co"
    "lor}}); setTimeout(function(){var u=D.timeline.currentTime;L('next',u>t)},40);},500);var w=b.animate({opacity:[0,1]},{"
    "duration:100,iterations:Infinity});setTimeout(function(){var c=w.currentTime,o=+getComputedStyle(b).opacity;L('waapi',"
    "c>200&&Math.abs(o-c%100/100)<.001);L('iter',w.effect.getComputedTiming().currentIteration===Math.floor(c/100))},700);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
