/* Web Animations Level 1 §6.5 and §6.6's effect objects and §6.8's animate(): the keyframes a page's argument gives and the errors
   it raises, the timing members, one object an effect, and an effect moved between animations. Chrome 159.0.8154.112's values.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_KEYFRAMEEFFECT_H
#define ENGINE_HOST_FIXTURE_KEYFRAMEEFFECT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_KEYFRAMEEFFECT[] =
    "<!doctype html><html><head><style>@keyframes x{from{opacity:0;margin:0}50%{opacity:.4;animation-timing-function:ease-i"
    "n}to{left:10px}}#a{animation:x 2s 1s 3 alternate both ease-out}</style></head><body><div id=a>a</div><div id=b>b</div>"
    "<script>"
    "var m=0,O=function(o){return Array.isArray(o)?o.map(O):o&&typeof o=='object'?Object.keys(o).sort().reduce(function(r,k"
    "){r[k]=o[k];return r},{}):o};function L(){fetch('/api/kfe/'+(m++)+'?v='+encodeURIComponent([].map.call(arguments,funct"
    "ion(x){return typeof x=='string'?x:JSON.stringify(x)}).join('|')))}function K(k,o){try{return O(new KeyframeEffect(b,k"
    ",o).getKeyframes())}catch(x){return x.name}}function T(o){try{return new KeyframeEffect(b,null,o).getTiming()}catch(x)"
    "{return x.name}}L(Element.prototype.animate.length,KeyframeEffect.length,Object.getPrototypeOf(KeyframeEffect)===Anima"
    "tionEffect);var an=a.getAnimations()[0],e=an.effect;L(e===an.effect,e.constructor.name,e.target===a,e.pseudoElement,e."
    "composite);L(e.getTiming());L(e.getComputedTiming());L(new KeyframeEffect(b,{opacity:[0,1]},1).getKeyframes());L(K({op"
    "acity:[0,1],marginLeft:'5px'}));L(K([{opacity:0},{opacity:.5,offset:.2,easing:'ease'},{opacity:1}]));L(K({opacity:[0,."
    "5,1],offset:[0,.8],easing:['ease','linear'],composite:['add','auto']}));L(K([{margin:'1px 2px',left:'nope','--x':'5px'"
    "},{cssFloat:'left',float:'right'}]));L(K(null));L(K([]));L(K({}));L(K('x'));L(K([{offset:.5},{offset:.2}]));L(K([{offs"
    "et:2}]));L(K([{easing:'bad'}]));L(K([{composite:'bad'}]));L(K({opacity:[]}));L(K([{opacity:0,width:'1em',transform:'tr"
    "anslate(3px)',color:'RED'},{}]));L(T());L(T(100));L(T({duration:'auto',iterations:Infinity,easing:'steps(2)',fill:'bot"
    "h',direction:'reverse',endDelay:-5}));L(T({duration:-1}));L(T({duration:'x'}));L(T({iterations:-1}));L(T({iterationSta"
    "rt:-1}));L(T({easing:''}));L(T({fill:'x'}));L(T(NaN));L(T({delay:NaN}));var q=b.animate([{opacity:0},{opacity:1}],{dur"
    "ation:1000,id:'zz',delay:-250,easing:'linear'});L(q.id,q.playState,q.pending,q.effect.getComputedTiming(),getComputedS"
    "tyle(b).opacity);q.pause();q.effect.updateTiming({duration:500});L(q.effect.getTiming().duration);q.effect.setKeyframe"
    "s({width:['10px','50px']});L(q.effect.getKeyframes(),getComputedStyle(b).opacity,getComputedStyle(b).width);var n0=new"
    " Animation;L(n0.effect,n0.timeline===document.timeline,n0.playState);var f=new KeyframeEffect(b,{color:['red','blue']}"
    ",{duration:100,fill:'forwards'});n0.effect=f;L(n0.effect===f);var n1=new Animation(f);L(n0.effect,n1.effect===f);n1.fi"
    "nish();L(getComputedStyle(b).color);n1.commitStyles();L(b.getAttribute('style'));var c=new KeyframeEffect(f);L(c.getKe"
    "yframes().length,c.target===b,c.getTiming());c.target=null;c.pseudoElement='::before';L(c.target,c.pseudoElement);try{"
    "c.pseudoElement='before'}catch(x){L(x.name)}c.composite='add';L(c.composite);L(document.getAnimations().map(function(x"
    "){return x.id||x.animationName||'-'}),b.getAnimations().length);a.style.animationDuration='4s';L(e.getTiming().duratio"
    "n);e.updateTiming({duration:9});a.style.animationDuration='5s';a.style.animationDelay='2s';L(e.getTiming().duration,e."
    "getTiming().delay,a.getAnimations()[0]===an);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
