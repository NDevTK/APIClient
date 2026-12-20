/* The transition document: CSS Transitions' five longhands and the `transition` shorthand, read through the grammar
   (CSS.supports and a rule's specified serialization) and getComputedStyle on an element and on its child, which
   inherits none of them; the shorthand's computed value, list coordination, the easing functions' serializations
   and math functions in times and steps(). The expected string is Chrome for Testing 155.0.8059.84's for this
   page's own bytes, with fetch mocked.
   The fork paragraph reads a computed `transition`, then branches on a storage read the page never stored, so the
   branch forks two worlds; each sets its own inline transition and reads it again, reporting R or X where the
   reads are Chrome's for its arm, and BAD where a world read the other's value or a stale one.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CSSTRANSITION_H
#define ENGINE_HOST_FIXTURE_CSSTRANSITION_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CSSTRANSITION[] =
    "<!doctype html><html><head></head><body>"
    "<div id=tp style=\"font-size: 10px\"><span id=tc>x</span></div><script>var tp = document.getElementById('t"
    "p'), tc = document.getElementById('tc'), ts = document.createElement('style'), to = []; document.head.appe"
    "ndChild(ts); var tn = ['transition', 'transition-property', 'transition-duration', 'transition-timing-func"
    "tion', 'transition-delay', 'transition-behavior']; ['transition: opacity 1s', 'transition: all', 'transiti"
    "on: 1s 2s ease-in', 'transition: none', 'transition: none, opacity 1s', 'transition: opacity 1s, transform"
    " 2s linear 0.5s', 'transition: width 100ms cubic-bezier(.1,.2,.3,.4) allow-discrete', 'transition: opacity"
    " calc(1s * 2)', 'transition: -1s', 'transition: 1s -1s', 'transition: -1s -2s', 'transition: 1s 2s 3s', 't"
    "ransition: opacity 0ms 0s', 'transition: calc(0s) opacity', 'transition: .5S OPACITY', 'transition: ease',"
    " 'transition: 1s, 2s', 'transition: none 1s', 'transition: all none', 'transition: opacity 1s allow-discre"
    "te normal', 'transition: allow-discrete display 3s ease-in-out 1s', 'transition: steps(1) steps(2)', 'tran"
    "sition: initial', 'transition: inherit', 'transition-property: opacity, Foo, --x', 'transition-property: a"
    "ll, none', 'transition-property: none', 'transition-property: default, top', 'transition-property: 1, 2', "
    "'transition-duration: 1s, 200ms', 'transition-duration: -1s', 'transition-duration: calc(-1s)', 'transitio"
    "n-delay: -500ms', 'transition-delay: calc(1s * -2)', 'transition-timing-function: steps(3, jump-start), li"
    "near(0, 1)', 'transition-timing-function: linear(0, 0.25, 1)', 'transition-timing-function: linear(0 20%, "
    "0.5 10%, 1)', 'transition-timing-function: linear(0, 0.25 25% 75%, 1)', 'transition-timing-function: linea"
    "r(0 calc(50% - 50%), 0 calc(50% + 50%))', 'transition-timing-function: linear(0)', 'transition-timing-func"
    "tion: step-start, step-end, steps(2, end), EASE-IN', 'transition-timing-function: cubic-bezier(.25,.1,.25,"
    "1)', 'transition-timing-function: cubic-bezier(1.5, 0, 1, 1)', 'transition-timing-function: steps(calc(5 /"
    " 2), start)', 'transition-timing-function: steps(calc(2 + sign(100em - 1px)))', 'transition-timing-functio"
    "n: steps(0, start)', 'transition-timing-function: steps(1, jump-none)', 'transition-behavior: allow-discre"
    "te', 'transition-behavior: allow-discrete, normal', 'transition-property: a, b, c; transition-duration: 1s"
    ", 2s', 'transition-property: a; transition-duration: 1s, 2s; transition-delay: 3s, 4s, 5s'].forEach(functi"
    "on (d) {   ts.textContent = '#tp { ' + d + ' }';   var st = ts.sheet.cssRules[0].style, cs = getComputedSt"
    "yle(tp);   to.push(CSS.supports('(' + d.split(';')[0] + ')') + ',' + st.cssText + ',' + tn.map(function (n"
    ") { return cs.getPropertyValue(n); }).join('/') + ',' + getComputedStyle(tc).transition); }); ts.textConte"
    "nt = '#tp { transition: opacity 2s }'; tc.style.transition = 'inherit'; to.push(getComputedStyle(tc).trans"
    "ition + ';' + ('transitionBehavior' in document.body.style)); var tv = to.join('|'); fetch('/api/csstransi"
    "tion?v=' + (tv === 'true,transition: opacity 1s;,opacity 1s/opacity/1s/ease/0s/normal,all|true,transition:"
    " all;,all/all/0s/ease/0s/normal,all|true,transition: 1s ease-in 2s;,1s ease-in 2s/all/1s/ease-in/2s/normal"
    ",all|true,transition: none;,none/none/0s/ease/0s/normal,all|false,,all/all/0s/ease/0s/normal,all|true,tran"
    "sition: opacity 1s, transform 2s linear 0.5s;,opacity 1s, transform 2s linear 0.5s/opacity, transform/1s, "
    "2s/ease, linear/0s, 0.5s/normal, normal,all|true,transition: width 100ms cubic-bezier(0.1, 0.2, 0.3, 0.4) "
    "allow-discrete;,width 0.1s cubic-bezier(0.1, 0.2, 0.3, 0.4) allow-discrete/width/0.1s/cubic-bezier(0.1, 0."
    "2, 0.3, 0.4)/0s/allow-discrete,all|true,transition: opacity calc(2s);,opacity 2s/opacity/2s/ease/0s/normal"
    ",all|true,transition: -1s;,0s -1s/all/0s/ease/-1s/normal,all|true,transition: 1s -1s;,1s -1s/all/1s/ease/-"
    "1s/normal,all|false,,all/all/0s/ease/0s/normal,all|false,,all/all/0s/ease/0s/normal,all|true,transition: o"
    "pacity;,opacity/opacity/0s/ease/0s/normal,all|true,transition: opacity calc(0s);,opacity/opacity/0s/ease/0"
    "s/normal,all|true,transition: opacity 0.5s;,opacity 0.5s/opacity/0.5s/ease/0s/normal,all|true,transition: "
    "all;,all/all/0s/ease/0s/normal,all|true,transition: 1s, 2s;,1s, 2s/all, all/1s, 2s/ease, ease/0s, 0s/norma"
    "l, normal,all|true,transition: none 1s;,none 1s/none/1s/ease/0s/normal,all|false,,all/all/0s/ease/0s/norma"
    "l,all|false,,all/all/0s/ease/0s/normal,all|true,transition: display 3s ease-in-out 1s allow-discrete;,disp"
    "lay 3s ease-in-out 1s allow-discrete/display/3s/ease-in-out/1s/allow-discrete,all|false,,all/all/0s/ease/0"
    "s/normal,all|true,transition: initial;,all/all/0s/ease/0s/normal,all|true,transition: inherit;,all/all/0s/"
    "ease/0s/normal,all|true,transition-property: opacity, Foo, --x;,opacity, Foo, --x/opacity, Foo, --x/0s/eas"
    "e/0s/normal,all|false,,all/all/0s/ease/0s/normal,all|true,transition-property: none;,none/none/0s/ease/0s/"
    "normal,all|false,,all/all/0s/ease/0s/normal,all|false,,all/all/0s/ease/0s/normal,all|true,transition-durat"
    "ion: 1s, 200ms;,1s/all/1s, 0.2s/ease/0s/normal,all|false,,all/all/0s/ease/0s/normal,all|true,transition-du"
    "ration: calc(-1s);,all/all/0s/ease/0s/normal,all|true,transition-delay: -500ms;,0s -0.5s/all/0s/ease/-0.5s"
    "/normal,all|true,transition-delay: calc(-2s);,0s -2s/all/0s/ease/-2s/normal,all|true,transition-timing-fun"
    "ction: steps(3, jump-start), linear(0 0%, 1 100%);,steps(3, jump-start)/all/0s/steps(3, jump-start), linea"
    "r(0 0%, 1 100%)/0s/normal,all|true,transition-timing-function: linear(0 0%, 0.25 50%, 1 100%);,linear(0 0%"
    ", 0.25 50%, 1 100%)/all/0s/linear(0 0%, 0.25 50%, 1 100%)/0s/normal,all|true,transition-timing-function: l"
    "inear(0 20%, 0.5 20%, 1 100%);,linear(0 20%, 0.5 20%, 1 100%)/all/0s/linear(0 20%, 0.5 20%, 1 100%)/0s/nor"
    "mal,all|true,transition-timing-function: linear(0 0%, 0.25 25%, 0.25 75%, 1 100%);,linear(0 0%, 0.25 25%, "
    "0.25 75%, 1 100%)/all/0s/linear(0 0%, 0.25 25%, 0.25 75%, 1 100%)/0s/normal,all|true,transition-timing-fun"
    "ction: linear(0 0%, 0 100%);,linear(0 0%, 0 100%)/all/0s/linear(0 0%, 0 100%)/0s/normal,all|false,,all/all"
    "/0s/ease/0s/normal,all|true,transition-timing-function: step-start, step-end, steps(2), ease-in;,steps(1, "
    "start)/all/0s/steps(1, start), steps(1), steps(2), ease-in/0s/normal,all|true,transition-timing-function: "
    "cubic-bezier(0.25, 0.1, 0.25, 1);,cubic-bezier(0.25, 0.1, 0.25, 1)/all/0s/cubic-bezier(0.25, 0.1, 0.25, 1)"
    "/0s/normal,all|false,,all/all/0s/ease/0s/normal,all|true,transition-timing-function: steps(calc(2.5), star"
    "t);,steps(3, start)/all/0s/steps(3, start)/0s/normal,all|true,transition-timing-function: steps(calc(2 + s"
    "ign(100em - 1px)));,steps(3)/all/0s/steps(3)/0s/normal,all|false,,all/all/0s/ease/0s/normal,all|false,,all"
    "/all/0s/ease/0s/normal,all|true,transition-behavior: allow-discrete;,allow-discrete/all/0s/ease/0s/allow-d"
    "iscrete,all|true,transition-behavior: allow-discrete, normal;,allow-discrete/all/0s/ease/0s/allow-discrete"
    ", normal,all|true,transition-property: a, b, c; transition-duration: 1s, 2s;,a 1s, b 2s, c 1s/a, b, c/1s, "
    "2s/ease/0s/normal,all|true,transition-property: a; transition-duration: 1s, 2s; transition-delay: 3s, 4s, "
    "5s;,a 1s 3s/a/1s, 2s/ease/3s, 4s, 5s/normal,all|opacity 2s;true' ? 'CSSTRANSITIONOK' : 'CSSTRANSITIONBAD:'"
    " + encodeURIComponent(tv)));</script><div id=tfe>y</div><script>var tfe = document.getElementById('tfe'), "
    "tfv = localStorage.getItem('transition'), tfr = getComputedStyle(tfe).transition + '|'; if (tfv === 'r') t"
    "fe.style.transition = 'color 2s ease-in'; else tfe.style.transition = 'opacity 50ms 1s'; tfr += getCompute"
    "dStyle(tfe).transition + '|' + getComputedStyle(tfe).transitionDuration; fetch('/api/csstransitionfork?r='"
    " + (tfr === 'all|color 2s ease-in|2s' ? 'R' : tfr === 'all|opacity 0.05s 1s|0.05s' ? 'X' : 'BAD'));</scrip"
    "t>"
    TF_CANVAS_INK
    "</body></html>";

#endif
