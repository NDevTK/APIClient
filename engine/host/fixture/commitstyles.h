/* Web Animations Level 1 §6.4's commitStyles() and persist(), and §5.5.2 "Removing replaced animations". Chrome 159.0.8154.112's
   values.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_COMMITSTYLES_H
#define ENGINE_HOST_FIXTURE_COMMITSTYLES_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_COMMITSTYLES[] =
    "<!doctype html><html><head><style>@keyframes w{from{width:1em;font-size:20px}to{width:200px;font-size:40px}}#c{animati"
    "on:w 1s linear -.5s paused}</style></head><body><div id=b>x</div><div id=c>y</div><div id=n style=\"display:none\">y</"
    "div><div id=t style=\"display:contents\">y</div>"
    "<script>"
    "var m=0;function L(){fetch('/api/cms/'+(m++)+'?v='+encodeURIComponent([].join.call(arguments,'|')))}function E(f){try{"
    "f();return 'ok'}catch(e){return e.name+': '+e.message}}function S(e){return (e.getAttribute('style')||'').split('; ')."
    "join(';').split(';').sort().join(';')}var a=b.animate({transform:['none','translateX(100px)'],margin:['0','8px'],color"
    ":['red','blue']},{duration:100});a.pause();a.currentTime=50;L(E(function(){a.commitStyles()}),S(b));L(E(function(){b.a"
    "nimate({opacity:0},{duration:1,pseudoElement:'::before'}).commitStyles()}));L(E(function(){n.animate({opacity:0},1).co"
    "mmitStyles()}));L(E(function(){t.animate({opacity:0},1).commitStyles()}));L(E(function(){document.createElement('p').a"
    "nimate({opacity:0},1).commitStyles()}));L(E(function(){new Animation().commitStyles()}));L(E(function(){new Animation("
    "new KeyframeEffect(null,{opacity:0},1)).commitStyles()}));var x=document.createElementNS('urn:x','q');document.body.ap"
    "pendChild(x);L(E(function(){x.animate({opacity:0},1).commitStyles()}));var s=document.createElementNS('http://www.w3.o"
    "rg/2000/svg','svg');document.body.appendChild(s);var z=s.animate({opacity:[.5,1]},{duration:10});z.pause();L(E(functio"
    "n(){z.commitStyles()}),S(s));c.getAnimations()[0].commitStyles();L(S(c));b.removeAttribute('style');var p=b.animate({o"
    "pacity:.2},{duration:1,fill:'forwards'}),q=b.animate({opacity:.8},{duration:1,fill:'forwards'});p.onremove=function(e)"
    "{L('remove',e.type,e.currentTime,typeof e.timelineTime,p.replaceState,q.replaceState,b.getAnimations().length);p.commi"
    "tStyles();L(S(b));p.persist();L(p.replaceState,b.getAnimations().length)};var o=b.animate([{opacity:.3},{opacity:.6,co"
    "mposite:'add'}],{duration:100});o.pause();o.currentTime=50;L(E(function(){o.commitStyles()}),S(b));var u=b.animate({'-"
    "-x':['1','3'],fontSize:['10px','20px'],lineHeight:['1em','2em'],color:['currentcolor','blue']},{duration:10});u.pause("
    ");u.currentTime=5;u.commitStyles();L(S(b));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
