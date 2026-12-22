/* The transition hidden document (`transitionhidden`): CSS Transitions Level 1 §3's before-change style on a page that
   declared no transition before, and Level 2 §3's elements that are not rendered, which have none. The first three
   numbers are elements given a value and a transition in one task after an event that found neither: the value first,
   the transition first, and the transition by a style sheet added after the value. Whoever makes an event skip elements
   keeps those three.
   The others are elements under one displayed as `none`: a running transition as its menu hides, descendants shown again
   and then changed again, an animation, elements moved into the hidden subtree with and without the removing steps, and
   a slotted element whose slot is hidden. The expected string is Chrome for Testing 159.0.8154.112's for this page's own
   bytes, with fetch mocked. The fork paragraph branches on a storage read the page never stored: one world hides the
   menu between two events and starts nothing, the other leaves it and starts a transition.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_TRANSITIONHIDDEN_H
#define ENGINE_HOST_FIXTURE_TRANSITIONHIDDEN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TRANSITIONHIDDEN[] =
    "<!doctype html><html><head></head><body><script>var ho = [], hn = function (e) { return e.getAnimations().leng"
    "th; }, hr = function () { return document.body.offsetWidth; }; var hm = function (p, t) { var e = document.cre"
    "ateElement('div'); e.textContent = t || 'x'; (p || document.body).appendChild(e); return e; }; var h1 = hm(), "
    "h2 = hm(), h3 = hm(); h3.id = 'h3'; hr(); h1.style.opacity = '0'; h1.style.transition = 'opacity 10s linear'; "
    "ho.push(hn(h1)); h2.style.transition = 'opacity 10s linear'; h2.style.opacity = '0'; ho.push(hn(h2)); h3.style"
    ".opacity = '0'; var hs = document.createElement('style'); hs.textContent = '#h3, .t { transition: opacity 10s "
    "linear } @keyframes hk { to { margin-left: 50px } } .k { animation: hk 10s }'; document.head.appendChild(hs); "
    "ho.push(hn(h3)); var menu = hm(), item = hm(menu), deep = hm(item), run = hm(menu); item.className = deep.clas"
    "sName = run.className = 't'; hr(); run.style.opacity = '0'; ho.push(hn(run)); menu.style.display = 'none'; ho."
    "push(hn(run)); item.style.opacity = '0.5'; hr(); deep.style.opacity = '0.5'; hr(); menu.style.display = 'block"
    "'; item.style.opacity = '0.2'; deep.style.opacity = '0.2'; ho.push(hn(item) + '' + hn(deep)); item.style.opaci"
    "ty = '0.9'; deep.style.opacity = '0.9'; ho.push(hn(item) + '' + hn(deep)); var shut = hm(), was = hm(shut), mo"
    "ved = hm(), kept = hm(), anim = hm(shut); shut.style.display = 'none'; moved.className = kept.className = was."
    "className = 't'; anim.className = 'k'; hr(); shut.appendChild(moved); if (shut.moveBefore) shut.moveBefore(kep"
    "t, null); else shut.appendChild(kept); hr(); ho.push(hn(anim)); shut.style.display = 'block'; [moved, kept, wa"
    "s].forEach(function (e) { e.style.opacity = '0'; }); ho.push([moved, kept, was, anim].map(hn).join('')); var h"
    "ost = hm(null, ' '), light = hm(host); host.attachShadow({ mode: 'open' }).innerHTML = '<p style=\"display:none"
    "\"><slot></slot></p>'; light.className = 't'; hr(); light.style.opacity = '0.5'; ho.push(hn(light)); host.shado"
    "wRoot.firstChild.style.display = 'block'; light.style.opacity = '0'; ho.push(hn(light)); light.style.opacity ="
    " '1'; ho.push(hn(light)); var hv = ho.join('|'); var hk = localStorage.getItem('menu'), fm = hm(), fi = hm(fm)"
    "; fi.className = 't'; hr(); if (hk === 'shut') { fm.style.display = 'none'; } hr(); fi.style.opacity = '0.5'; "
    "hr(); fm.style.display = 'block'; fi.style.opacity = '0'; var hf = hn(fi); fetch('/api/transitionhidden?v=' + "
    "(hv === '1|1|1|1|0|00|11|0|0001|0|0|1' ? 'TRANSITIONHIDDENOK' : 'TRANSITIONHIDDENBAD:' + encodeURIComponent(hv"
    "))); fetch('/api/transitionhiddenfork?w=' + (fm.style.display !== 'block' ? 'BAD' : hf === 1 ? 'OPEN' : 'SHUT'"
    "));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
