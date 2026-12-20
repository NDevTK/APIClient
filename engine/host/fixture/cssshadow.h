/* The shadow document: css-backgrounds-3 §6.1's `box-shadow` and css-text-decor-4 §4's `text-shadow`, read through
   the grammar (CSS.supports and a rule's specified serialization) and getComputedStyle on an element and on its
   child, which inherits `text-shadow` and not `box-shadow`; then a `currentcolor` shadow inherited by a child of
   another `color`, and the initial values. The expected string is Chrome for Testing 155.0.8059.84's for this
   page's own bytes, with fetch mocked.
   The fork paragraph reads a computed `box-shadow`, then branches on a storage read the page never stored, so
   the branch forks two worlds; each sets its own inline shadow and reads it again, reporting R or X where both
   reads are Chrome's for its arm, and BAD where a world read the other's value or a stale one.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CSSSHADOW_H
#define ENGINE_HOST_FIXTURE_CSSSHADOW_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CSSSHADOW[] =
    "<!doctype html><html><head></head><body>"
    "<div id=shp style=\"color: rgb(1, 2, 3); font-size: 10px\"><span id=shc>x</span></div><script>var sp = doc"
    "ument.getElementById('shp'), sc = document.getElementById('shc'), ss = document.createElement('style'), so"
    " = []; document.head.appendChild(ss); ['none', 'NONE', '1px 2px', '1px 2px 3px', '1px 2px 3px 4px', '1px 2"
    "px 3px 4px 5px', '1px 2px red', '1px red 2px', 'inset 1px 2px', 'red inset 1px 2px 3px -4px', '1px 2px -3p"
    "x', '1px 2px 0 -1em', '1em 2EM 0.5em', '0 0', '0', '1px 2px, 3px 4px blue', '1px 2px,', 'none, 1px 2px', '"
    "1px 2px currentColor inset', '1px 2px rgba(0,0,0,.5)', '1px 2px transparent', 'inset inset 1px 2px', '1px "
    "2px red blue', 'calc(1px + 1em) 2px calc(-5px)', '10% 2px', '1px 2px 3px 4px, inset 0 0 0 1px #abc', '1px "
    "2px light-dark(red, blue)', '2 3'].forEach(function (v) {   ss.textContent = '#shp { box-shadow: ' + v + '"
    "; text-shadow: ' + v + ' }';   var st = ss.sheet.cssRules[0].style;   so.push(CSS.supports('box-shadow', v"
    ") + ',' + st.getPropertyValue('box-shadow') + ',' + getComputedStyle(sp).boxShadow + ',' + getComputedStyl"
    "e(sc).boxShadow + ';' + CSS.supports('text-shadow', v) + ',' + st.getPropertyValue('text-shadow') + ',' + "
    "getComputedStyle(sp).textShadow + ',' + getComputedStyle(sc).textShadow); }); ss.textContent = '#shp { tex"
    "t-shadow: 1px 2px, currentcolor 3px 4px; box-shadow: 1px 2px } #shc { color: blue; box-shadow: inherit }';"
    " so.push(getComputedStyle(sp).textShadow + ';' + getComputedStyle(sc).textShadow + ';' + getComputedStyle("
    "sp).boxShadow + ';' + getComputedStyle(sc).boxShadow); ss.textContent = ''; so.push(getComputedStyle(sp).b"
    "oxShadow + ';' + getComputedStyle(sp).textShadow + ';' + ('boxShadow' in document.body.style) + ';' + ('te"
    "xtShadow' in document.body.style)); var shv = so.join('|'); fetch('/api/cssshadow?v=' + (shv === 'true,non"
    "e,none,none;true,none,none,none|true,none,none,none;true,none,none,none|true,1px 2px,rgb(1, 2, 3) 1px 2px "
    "0px 0px,none;true,1px 2px,rgb(1, 2, 3) 1px 2px 0px,rgb(1, 2, 3) 1px 2px 0px|true,1px 2px 3px,rgb(1, 2, 3) "
    "1px 2px 3px 0px,none;true,1px 2px 3px,rgb(1, 2, 3) 1px 2px 3px,rgb(1, 2, 3) 1px 2px 3px|true,1px 2px 3px 4"
    "px,rgb(1, 2, 3) 1px 2px 3px 4px,none;false,,none,none|false,,none,none;false,,none,none|true,red 1px 2px,r"
    "gb(255, 0, 0) 1px 2px 0px 0px,none;true,red 1px 2px,rgb(255, 0, 0) 1px 2px 0px,rgb(255, 0, 0) 1px 2px 0px|"
    "false,,none,none;false,,none,none|true,1px 2px inset,rgb(1, 2, 3) 1px 2px 0px 0px inset,none;false,,none,n"
    "one|true,red 1px 2px 3px -4px inset,rgb(255, 0, 0) 1px 2px 3px -4px inset,none;false,,none,none|false,,non"
    "e,none;false,,none,none|true,1px 2px 0px -1em,rgb(1, 2, 3) 1px 2px 0px -10px,none;false,,none,none|true,1e"
    "m 2em 0.5em,rgb(1, 2, 3) 10px 20px 5px 0px,none;true,1em 2em 0.5em,rgb(1, 2, 3) 10px 20px 5px,rgb(1, 2, 3)"
    " 10px 20px 5px|true,0px 0px,rgb(1, 2, 3) 0px 0px 0px 0px,none;true,0px 0px,rgb(1, 2, 3) 0px 0px 0px,rgb(1,"
    " 2, 3) 0px 0px 0px|false,,none,none;false,,none,none|true,1px 2px, blue 3px 4px,rgb(1, 2, 3) 1px 2px 0px 0"
    "px, rgb(0, 0, 255) 3px 4px 0px 0px,none;true,1px 2px, blue 3px 4px,rgb(1, 2, 3) 1px 2px 0px, rgb(0, 0, 255"
    ") 3px 4px 0px,rgb(1, 2, 3) 1px 2px 0px, rgb(0, 0, 255) 3px 4px 0px|false,,none,none;false,,none,none|false"
    ",,none,none;false,,none,none|true,currentcolor 1px 2px inset,rgb(1, 2, 3) 1px 2px 0px 0px inset,none;false"
    ",,none,none|true,rgba(0, 0, 0, 0.5) 1px 2px,rgba(0, 0, 0, 0.5) 1px 2px 0px 0px,none;true,rgba(0, 0, 0, 0.5"
    ") 1px 2px,rgba(0, 0, 0, 0.5) 1px 2px 0px,rgba(0, 0, 0, 0.5) 1px 2px 0px|true,transparent 1px 2px,rgba(0, 0"
    ", 0, 0) 1px 2px 0px 0px,none;true,transparent 1px 2px,rgba(0, 0, 0, 0) 1px 2px 0px,rgba(0, 0, 0, 0) 1px 2p"
    "x 0px|false,,none,none;false,,none,none|false,,none,none;false,,none,none|true,calc(1em + 1px) 2px calc(-5"
    "px),rgb(1, 2, 3) 11px 2px 0px 0px,none;true,calc(1em + 1px) 2px calc(-5px),rgb(1, 2, 3) 11px 2px 0px,rgb(1"
    ", 2, 3) 11px 2px 0px|false,,none,none;false,,none,none|true,1px 2px 3px 4px, rgb(170, 187, 204) 0px 0px 0p"
    "x 1px inset,rgb(1, 2, 3) 1px 2px 3px 4px, rgb(170, 187, 204) 0px 0px 0px 1px inset,none;false,,none,none|t"
    "rue,light-dark(red, blue) 1px 2px,rgb(255, 0, 0) 1px 2px 0px 0px,none;true,light-dark(red, blue) 1px 2px,r"
    "gb(255, 0, 0) 1px 2px 0px,rgb(255, 0, 0) 1px 2px 0px|false,,none,none;false,,none,none|rgb(1, 2, 3) 1px 2p"
    "x 0px, rgb(1, 2, 3) 3px 4px 0px;rgb(0, 0, 255) 1px 2px 0px, rgb(0, 0, 255) 3px 4px 0px;rgb(1, 2, 3) 1px 2p"
    "x 0px 0px;rgb(0, 0, 255) 1px 2px 0px 0px|none;none;true;true' ? 'CSSSHADOWOK' : 'CSSSHADOWBAD:' + shv));</"
    "script><div id=sfe style=\"color: rgb(1, 2, 3)\">y</div><script>var sfe = document.getElementById('sfe'), "
    "sfv = localStorage.getItem('shadow'), sfr = getComputedStyle(sfe).boxShadow + '|'; if (sfv === 'r') sfe.st"
    "yle.boxShadow = 'red 1px 2px'; else sfe.style.boxShadow = 'inset 3px 4px'; sfr += getComputedStyle(sfe).bo"
    "xShadow; fetch('/api/cssshadowfork?r=' + (sfr === 'none|rgb(255, 0, 0) 1px 2px 0px 0px' ? 'R' : sfr === 'n"
    "one|rgb(1, 2, 3) 3px 4px 0px 0px inset' ? 'X' : 'BAD'));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
