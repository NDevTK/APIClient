/* The document of keyframe effects (core/animation/effect_stack.h): what paused CSS animations give their elements' computed
   styles. Easings of a keyframe and of the animation, neutral and repeated keyframes, shorthands, logical properties, lengths and
   custom properties that read an animated value, discrete values, `display` and `visibility`, `currentcolor`, declarations that
   do not apply, phases and fill modes, transform lists, composite operations and stacked animations. Chrome 159.0.8154.112's
   values, each the properties that differ from a plain element's and the number of its animations.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_KEYFRAMES_H
#define ENGINE_HOST_FIXTURE_KEYFRAMES_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_KEYFRAMES[] =
    "<!doctype html><html><head><style>body{margin:0;width:300px;font:16px/20px serif}i{display:block;width:40px;height:10p"
    "x;font-style:normal;animation:1s linear -.25s paused}@keyframes op{from{opacity:0}to{opacity:1}}@keyframes to{to{opaci"
    "ty:0;margin-left:80px}}@keyframes from{from{color:red;width:10em}}@keyframes ez{0%{opacity:0;animation-timing-function"
    ":steps(2,end)}50%{opacity:.5;animation-timing-function:ease-in}100%{opacity:1}}@keyframes mid{50%{left:100px}}@keyfram"
    "es lst{0%,50%{left:10px}100%{left:50px}}@keyframes dup{0%{left:10px;top:1px}0%{left:30px}to{left:70px;top:9px}to{top:5"
    "px}}@keyframes sh{from{margin:0;border:0 solid red;background:#000}to{margin:40px 20px;border:8px solid blue;backgroun"
    "d:#fff}}@keyframes em{from{font-size:16px;width:1em}to{font-size:32px;width:2em}}@keyframes va{from{--p:4px;left:var(-"
    "-q)}to{--p:9px;left:var(--q)}}@keyframes dv{from{--q:4px}to{--q:40px}}@keyframes disc{from{float:left;text-align:cente"
    "r}to{float:right;text-align:right}}@keyframes vis{from{visibility:hidden}to{visibility:visible}}@keyframes di{from{dis"
    "play:none}to{display:flex}}@keyframes cc{from{background-color:currentcolor}to{background-color:#00f}}@keyframes inh{f"
    "rom{color:inherit;width:auto}to{color:#fff;width:80px}}@keyframes bad{from{left:nope;top:0;left:20px!important}to{left"
    ":40px;top:8px}}@keyframes log{from{margin-inline-start:0;inset-inline-end:0}to{margin-inline-start:40px;inset-inline-e"
    "nd:8px}}@keyframes tr{from{transform:translateX(0)}to{transform:translateX(100px)}}@keyframes tl{from{transform:transl"
    "ate(10px,20px) rotate(0) scale(1)}to{transform:translate(50px,40px) rotate(80deg) scale(3)}}@keyframes tn{from{transfo"
    "rm:none}to{transform:translateY(-40px) scale(2)}}@keyframes tm{from{transform:rotate(90deg)}to{transform:translate(40p"
    "x,20px) skewX(20deg)}}@keyframes tp{from{transform:translate(-50%,0)}to{transform:translate(50%,20px)}}@keyframes t3{f"
    "rom{transform:translate3d(0,0,0) rotateY(0)}to{transform:translate3d(8px,16px,32px) rotateY(40deg)}}@keyframes tx{from"
    "{transform:translate(8px) rotate(10deg)}to{transform:translate(16px) scale(2)}}@keyframes ind{from{translate:none;rota"
    "te:none;scale:none}to{translate:40px 20px;rotate:80deg;scale:2 3}}@keyframes ad{from{left:10px;opacity:.5;animation-co"
    "mposition:add}to{left:50px;opacity:.5}}@keyframes acc{from{transform:translateX(10px)}to{transform:translateX(50px)}}@"
    "keyframes last{from{left:1px}to{left:2px}}@keyframes last{from{left:40px}to{left:80px}}@keyframes emp{}@layer z{@keyfr"
    "ames lay{from{left:8px}to{left:8px}}}@keyframes wm{from{writing-mode:vertical-rl;direction:rtl;animation-duration:9s;t"
    "ransition-duration:4s}to{writing-mode:vertical-rl;direction:rtl}}</style></head><body><i id=a1 style=\"animation-name:"
    "op\"></i><i id=a2 style=\"animation-name:to;opacity:.8\"></i><i id=a3 style=\"animation-name:from;color:#00f\"></i><i "
    "id=a4 style=\"animation-name:ez;animation-delay:-.3s\"></i><i id=a5 style=\"animation-name:ez;animation-delay:-.75s\">"
    "</i><i id=a6 style=\"animation-name:mid;position:relative;left:20px\"></i><i id=a7 style=\"animation-name:mid;position"
    ":relative;animation-delay:-.75s\"></i><i id=a8 style=\"animation-name:lst;position:relative;animation-delay:-.75s\"></"
    "i><i id=a9 style=\"animation-name:dup;position:relative\"></i><i id=b1 style=\"animation-name:sh\"></i><i id=b2 style="
    "\"animation-name:em\"></i><i id=b3 style=\"animation-name:em;width:3em;height:1em\"></i><i id=b4 style=\"animation-nam"
    "e:va;--q:40px;position:relative;top:var(--p)\"></i><i id=b5 style=\"animation-name:va,dv;--q:7px;position:relative\"><"
    "/i><i id=b6 style=\"animation-name:disc\"></i><i id=b7 style=\"animation-name:disc;animation-delay:-.5s\"></i><i id=b8"
    " style=\"animation-name:vis\"></i><i id=b9 style=\"animation-name:di;animation-delay:0s\"></i><i id=c1 style=\"animati"
    "on-name:cc;color:red\"></i><i id=c2 style=\"animation-name:cc,inh;color:red\"></i><b style=\"color:#080;display:block"
    "\"><i id=c3 style=\"animation-name:inh;color:red\"></i></b><i id=c4 style=\"animation-name:bad;position:relative\"></i"
    "><i id=c5 style=\"animation-name:log;position:relative\"></i><i id=c6 style=\"animation-name:log;position:relative;dir"
    "ection:rtl\"></i><i id=c7 style=\"animation-name:op;opacity:.3!important\"></i><i id=c8 style=\"animation:op 1s -2s pa"
    "used\"></i><i id=c9 style=\"animation:op 1s -2s both paused\"></i><i id=d1 style=\"animation:op 1s 1s backwards paused"
    ";opacity:.9\"></i><i id=d2 style=\"animation:op 1s -1.25s 3 alternate linear paused\"></i><i id=d3 style=\"animation:o"
    "p 1s -1.25s infinite reverse linear paused\"></i><i id=d4 style=\"animation-name:tr\"></i><i id=d5 style=\"animation-n"
    "ame:tl\"></i><i id=d6 style=\"animation-name:tn\"></i><i id=d7 style=\"animation-name:tm\"></i><i id=d8 style=\"animat"
    "ion-name:tp\"></i><i id=d9 style=\"animation-name:t3\"></i><i id=e1 style=\"animation-name:tx\"></i><i id=e2 style=\"a"
    "nimation-name:ind\"></i><i id=e3 style=\"animation-name:ad;position:relative;left:100px;opacity:.4\"></i><i id=e4 styl"
    "e=\"animation-name:acc;animation-composition:add;transform:rotate(90deg)\"></i><i id=e5 style=\"animation-name:acc;ani"
    "mation-composition:accumulate;transform:translateX(8px) scale(2)\"></i><i id=e6 style=\"animation-name:last;position:r"
    "elative\"></i><i id=e7 style=\"animation-name:emp,nope;left:3px;position:relative\"></i><i id=e8 style=\"animation-nam"
    "e:lay;position:relative\"></i><i id=e9 style=\"animation-name:wm\"></i><i id=f1 style=\"animation-name:last,mid;positi"
    "on:relative\"></i><i id=f2 style=\"animation-name:mid,last;position:relative\"></i><div id=f3 style=\"animation:em 1s "
    "linear -.25s paused;width:20px;height:1em\"><i id=f4 style=\"height:1em;animation:none\"></i></div>"
    "<script>"
    "var U='/api/kfr/',P=['opacity','left','top','right','margin-top','margin-left','margin-right','color','width','height'"
    ",'font-size','background-color','border-top-color','float','text-align','visibility','display','transform','translate'"
    ",'rotate','scale','writing-mode','direction','animation-duration','transition-duration','--p','--q'],z=document.create"
    "Element('i');document.body.appendChild(z);function row(e){var k=getComputedStyle(e),d=getComputedStyle(z);return P.fil"
    "ter(function(p){return k.getPropertyValue(p)!=d.getPropertyValue(p)}).map(function(p){return p+':'+k.getPropertyValue("
    "p)}).join(';')}document.querySelectorAll('[id]').forEach(function(e){fetch(U+e.id+'?v='+encodeURIComponent(row(e)+' '+"
    "e.getAnimations().length+(e.id=='b1'?' '+getComputedStyle(e).borderTopWidth:'')))});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
