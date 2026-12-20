/* The touch-action document: Pointer Events 4 §7.1 "The touch-action CSS property", read through the grammar
   (CSS.supports, the inline specified value in its canonical order) and getComputedStyle, with the property not
   inherited and no `-ms-` alias. The expected string is Chrome for Testing 155.0.8059.84's for this page's own
   bytes with fetch answered. The fork paragraph runs first and branches on a storage read the page never stored:
   one world declares `pan-y pan-x`, one `none`, and each reports W or A where its computed value is its own
   arm's, and BAD otherwise.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_TOUCHACTION_H
#define ENGINE_HOST_FIXTURE_TOUCHACTION_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TOUCHACTION[] =
    "<!doctype html><html><head></head><body><div id=d></div><div id=s><div id=b></div></div><div id=k></div><scrip"
    "t>var k = document.getElementById('k'), kv = localStorage.getItem('touch'); k.style.touchAction = kv === 'w' ?"
    " 'pan-y pan-x' : 'none'; var kr = getComputedStyle(k).touchAction; fetch('/api/tactionfork?r=' + (kr === 'pan-"
    "x pan-y' ? 'W' : kr === 'none' ? 'A' : 'BAD')); var o = [], d = document.getElementById('d'); ['auto', 'none',"
    " 'manipulation', 'pan-x', 'pan-up', 'pinch-zoom', 'pan-y pan-x', 'pan-y pinch-zoom pan-x', 'pan-up pan-left', "
    "'pan-right pinch-zoom pan-down', 'PAN-X', 'pan-x pan-left', 'pan-y pan-down', 'pinch-zoom pinch-zoom', 'none p"
    "an-x', 'manipulation pan-x', 'double-tap-zoom', 'pan-x,pan-y', '', 'initial', 'inherit', 'unset', 'revert', 'v"
    "ar(--x)', 'pan-x !important'].forEach(function (v) { d.style.touchAction = ''; d.style.setProperty('touch-acti"
    "on', v); o.push(v + ';' + CSS.supports('touch-action', v) + ';' + d.style.touchAction + ';' + getComputedStyle"
    "(d).touchAction); }); document.getElementById('s').style.touchAction = 'pan-y'; o.push(getComputedStyle(docume"
    "nt.getElementById('b')).touchAction + ';' + getComputedStyle(document.getElementById('s')).touchAction + ';' +"
    " ('touchAction' in d.style) + ';' + ('msTouchAction' in d.style)); var ov = o.join('|'); fetch('/api/taction?v"
    "=' + (ov === 'auto;true;auto;auto|none;true;none;none|manipulation;true;manipulation;manipulation|pan-x;true;p"
    "an-x;pan-x|pan-up;true;pan-up;pan-up|pinch-zoom;true;pinch-zoom;pinch-zoom|pan-y pan-x;true;pan-x pan-y;pan-x "
    "pan-y|pan-y pinch-zoom pan-x;true;pan-x pan-y pinch-zoom;manipulation|pan-up pan-left;true;pan-left pan-up;pan"
    "-left pan-up|pan-right pinch-zoom pan-down;true;pan-right pan-down pinch-zoom;pan-right pan-down pinch-zoom|PA"
    "N-X;true;pan-x;pan-x|pan-x pan-left;false;;auto|pan-y pan-down;false;;auto|pinch-zoom pinch-zoom;false;;auto|n"
    "one pan-x;false;;auto|manipulation pan-x;false;;auto|double-tap-zoom;false;;auto|pan-x,pan-y;false;;auto|;fals"
    "e;;auto|initial;true;initial;auto|inherit;true;inherit;auto|unset;true;unset;auto|revert;true;revert;auto|var("
    "--x);true;var(--x);auto|pan-x !important;false;;auto|auto;pan-y;true;false' ? 'TOUCHACTIONOK' : 'TOUCHACTIONBA"
    "D:' + encodeURIComponent(ov)));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
