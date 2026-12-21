/* The transition start document (`transitionstart`): which elements CSS Transitions Level 1 §3's style change
   event finds a before-change style on. A property `transition-property` names in the same event its value
   changes; an element removed and inserted again, moved to another parent, or inside a moved subtree, before
   the next event; and an element made, then read one way (a computed value, getComputedStyle() alone, nothing,
   another element's computed value, getAnimations(), offsetWidth, getBoundingClientRect(), clientWidth,
   scrollWidth), then given a transition and a new value; and a transition whose easing functions hold commas,
   read at half its duration. The expected
   string is Chrome for Testing 155.0.8059.84's for this page's own bytes, with fetch mocked. The fork paragraph
   branches on a storage read the page never stored: one world names `opacity` in the event that changes it and
   starts a transition (R), the other changes it alone and starts none (X), BAD otherwise.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_TRANSITIONSTART_H
#define ENGINE_HOST_FIXTURE_TRANSITIONSTART_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TRANSITIONSTART[] =
    "<!doctype html><html><head></head><body><div id=sa>a</div><div id=sb>b</div><div id=sc>c</div><div id=sd><div id"
    "=se>e</div></div><div id=sf></div><script>var so = []; function sn(e) { return e.getAnimations().map(function (a"
    ") { return a.transitionProperty; }).join(','); } function sm() { var e = document.createElement('div'); document"
    ".body.appendChild(e); return e; } var sb = document.getElementById('sb'); sb.getAnimations(); sb.style.transitio"
    "n = 'margin-left 10s linear, opacity 10s linear'; sb.style.marginLeft = '100px'; sb.style.opacity = '0'; so.push"
    "(sn(sb)); ['sa', 'sc', 'se'].forEach(function (id) { document.getElementById(id).style.transition = 'margin-left"
    " 10s linear'; }); getComputedStyle(document.body).color; var sa = document.getElementById('sa'); sa.remove(); do"
    "cument.body.appendChild(sa); sa.style.marginLeft = '100px'; so.push(sn(sa)); var sc = document.getElementById('s"
    "c'); document.getElementById('sf').appendChild(sc); sc.style.marginLeft = '100px'; so.push(sn(sc)); var sd = doc"
    "ument.getElementById('sd'), se = document.getElementById('se'); sd.remove(); document.body.appendChild(sd); se.s"
    "tyle.marginLeft = '100px'; so.push(sn(se)); [function (e) { getComputedStyle(e).width; }, function (e) { getComp"
    "utedStyle(e); }, function (e) { }, function (e) { getComputedStyle(document.body).width; }, function (e) { e.get"
    "Animations(); }, function (e) { e.offsetWidth; }, function (e) { e.getBoundingClientRect(); }, function (e) { e."
    "clientWidth; }, function (e) { e.scrollWidth; }].forEach(function (f) { var e = sm(); f(e); e.style.transition ="
    " 'margin-left 10s linear'; e.style.marginLeft = '100px'; so.push(sn(e)); }); var ez = sm(); getComputedStyle(ez)"
    ".opacity; ez.style.transition = 'margin-left 10s steps(4, start), opacity 10s cubic-bezier(0.5, 0, 1, 1)'; ez.st"
    "yle.marginLeft = '100px'; ez.style.opacity = '0'; ez.getAnimations().forEach(function (a) { a.currentTime = 5000"
    "; }); so.push(ez.getAnimations().length + '/' + getComputedStyle(ez).marginLeft + '/' + Number(getComputedStyle("
    "ez).opacity).toFixed(3)); var sv = so.join('|'); var sk = localStorage.getItem('transition'), sg = sm(); getComp"
    "utedStyle(sg).opacity; if (sk === 'r') sg.style.transition = 'opacity 10s'; sg.style.opacity = '0.5'; var sr = s"
    "n(sg); fetch('/api/transitionstart?v=' + (sv === 'margin-left,opacity||||margin-left|||margin-left|margin-left|m"
    "argin-left|margin-left|margin-left|margin-left|2/75px/0.722' ? 'TRANSITIONSTARTOK' : 'TRANSITIONSTARTBAD:' + enc"
    "odeURIComponent(sv))); fetch('/api/transitionstartfork?r=' + (sr === 'opacity' ? 'R' : sr === '' ? 'X' : 'BAD'))"
    ";</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
