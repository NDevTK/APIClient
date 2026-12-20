/* The flow-relative size document: css-logical-1 §4.1 "Logical Height and Logical Width", read through the grammar
   (CSS.supports over the six longhands), the declaration block's serialization, the paired computed value under
   four writing modes and directions (getComputedStyle on a `display: none` box), the cascade order of a pair, and
   the used size of a rendered box with its limits. The expected string is Chrome for Testing 155.0.8059.84's for
   this page's own bytes with fetch answered. The fork paragraph runs first and branches on a storage read the page
   never stored: one world sets `inline-size: 120px` and one `60px`, and each reports W or A where its box's width
   and computed `inline-size` are its own arm's, and BAD otherwise. One of test_forced.c's exploring documents (its
   TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_LOGICALSIZE_H
#define ENGINE_HOST_FIXTURE_LOGICALSIZE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_LOGICALSIZE[] =
    "<!doctype html><html><head></head><body><div id=kp style=\"width: 300px\"><div id=k>k</div></div><div id=p style"
    "=\"width: 300px\"><div id=d></div></div><div id=n></div><div style=\"width: 300px\"><div id=e></div></div><script>"
    "var kp = document.getElementById('kp'), k = document.getElementById('k'), kv = localStorage.getItem('ls'); k.s"
    "tyle.inlineSize = kv === 'w' ? '120px' : '60px'; var kw = k.getBoundingClientRect().width, ks = getComputedSty"
    "le(k).inlineSize; fetch('/api/logicalsizefork?r=' + (kw === 120 && ks === '120px' ? 'W' : kw === 60 && ks === "
    "'60px' ? 'A' : 'BAD')); var o = [], d = document.getElementById('d'), n = document.getElementById('n'), e = do"
    "cument.getElementById('e'); ['inline-size', 'block-size', 'min-inline-size', 'min-block-size', 'max-inline-siz"
    "e', 'max-block-size'].forEach(function (m) { o.push(['1px', 'auto', '-1px', '10%', '0', 'none', 'calc(1px + 2%"
    ")', 'initial', 'min-content', 'fit-content', '1PX', '1px 2px', 'AUTO'].map(function (v) { return CSS.supports("
    "m, v) ? 1 : 0; }).join('')); }); ['inline-size: 10PX', 'block-size: 0', 'min-inline-size: calc(1px + 2%)', 'ma"
    "x-block-size: NONE', 'width: 1px; inline-size: 2px', 'inline-size: 2px; width: 1px; height: 3px; block-size: 4"
    "px', 'max-inline-size: -1px', 'min-block-size: none'].forEach(function (t) { e.style.cssText = t; o.push(e.sty"
    "le.cssText + ';' + e.style.inlineSize + ';' + e.style.minBlockSize + ';' + getComputedStyle(e).width + ';' + g"
    "etComputedStyle(e).inlineSize); }); ['', 'direction: rtl', 'writing-mode: vertical-rl', 'writing-mode: vertica"
    "l-lr; direction: rtl'].forEach(function (w) { n.style.cssText = 'display: none; ' + w + '; inline-size: 1px; b"
    "lock-size: 2px; min-inline-size: 3px; min-block-size: 4px; max-inline-size: 5px; max-block-size: 6px'; var c ="
    " getComputedStyle(n); o.push(['width', 'height', 'min-width', 'min-height', 'max-width', 'max-height'].concat("
    "['inline-size', 'block-size', 'min-inline-size', 'min-block-size', 'max-inline-size', 'max-block-size']).map(f"
    "unction (x) { return c.getPropertyValue(x); }).join(' ')); }); function box() { var c = d.getBoundingClientRec"
    "t(), s = getComputedStyle(d); return c.width + ',' + c.height + ',' + s.inlineSize + ',' + s.blockSize + ',' +"
    " s.width + ',' + s.minInlineSize + ',' + s.maxBlockSize; } d.style.cssText = 'inline-size: 100px; block-size: "
    "20px'; o.push(box()); d.style.cssText = 'inline-size: 50%; block-size: 20px; min-inline-size: 200px'; o.push(b"
    "ox()); d.style.cssText = 'max-inline-size: 80px; min-block-size: 30px; block-size: 10px'; o.push(box()); d.sty"
    "le.cssText = 'direction: rtl; inline-size: 40px; max-block-size: 5px; block-size: 50px'; o.push(box()); o.push"
    "(('inlineSize' in d.style) + ';' + ('max-block-size' in d.style) + ';' + ('minInlineSize' in d.style)); var ov"
    " = o.join('|'); fetch('/api/logicalsize?v=' + (ov === '1101101111101|1101101111101|1101101111101|1101101111101"
    "|1001111111100|1001111111100|inline-size: 10px;;10px;;10px;10px|block-size: 0px;;;;300px;300px|min-inline-size"
    ": calc(2% + 1px);;;;300px;300px|max-block-size: none;;;;300px;300px|width: 1px; inline-size: 2px;;2px;;2px;2px"
    "|inline-size: 2px; width: 1px; height: 3px; block-size: 4px;;2px;;1px;1px|;;;300px;300px|;;;300px;300px|1px 2p"
    "x 3px 4px 5px 6px 1px 2px 3px 4px 5px 6px|1px 2px 3px 4px 5px 6px 1px 2px 3px 4px 5px 6px|2px 1px 4px 3px 6px "
    "5px 1px 2px 3px 4px 5px 6px|2px 1px 4px 3px 6px 5px 1px 2px 3px 4px 5px 6px|100,20,100px,20px,100px,0px,none|2"
    "00,20,200px,20px,200px,200px,none|80,30,80px,30px,80px,0px,none|40,5,40px,5px,40px,0px,5px|true;true;true' ? '"
    "LOGICALSIZEOK' : 'LOGICALSIZEBAD:' + encodeURIComponent(ov)));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
