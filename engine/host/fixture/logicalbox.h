/* The flow-relative margin and padding document: css-logical-1 §4.2 "Flow-Relative Margins" and §4.4
   "Flow-Relative Padding", read through the grammar (CSS.supports over the eight longhands and four
   shorthands), the declaration block's serialization (cssText and the shorthand IDL attributes), the paired
   computed value under six writing modes and directions (getComputedStyle on a `display: none` box), §4's
   cascade order, and the used margins and paddings of a rendered box in `ltr` and `rtl`. The expected
   string is Chrome for Testing 155.0.8059.84's for this page's own bytes with fetch answered. The fork paragraph
   runs first and branches on a storage read the page never stored: one world sets `margin-inline: 30px 0px`
   and one `0px 30px`, and each reports W or A where its box's offset and computed `margin-left` are its own
   arm's, and BAD otherwise. One of test_forced.c's exploring documents (its TF_DOCS table). It ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_LOGICALBOX_H
#define ENGINE_HOST_FIXTURE_LOGICALBOX_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_LOGICALBOX[] =
    "<!doctype html><html><head></head><body><div id=kp style=\"width: 300px\"><div id=k>k</div></div><div id=p style"
    "=\"width: 300px\"><div id=d>x</div></div><div id=n></div><script>var kp = document.getElementById('kp'), k = doc"
    "ument.getElementById('k'), kv = localStorage.getItem('lg'); k.style.marginInline = kv === 'w' ? '30px 0px' : '"
    "0px 30px'; var kx = k.getBoundingClientRect().left - kp.getBoundingClientRect().left, km = getComputedStyle(k)"
    ".marginLeft; fetch('/api/logicalboxfork?r=' + (kx === 30 && km === '30px' ? 'W' : kx === 0 && km === '0px' ? '"
    "A' : 'BAD')); var o = [], d = document.getElementById('d'), n = document.getElementById('n'), p = document.get"
    "ElementById('p'); ['margin-block', 'margin-block-start', 'margin-block-end', 'margin-inline', 'margin-inline-s"
    "tart', 'margin-inline-end', 'padding-block', 'padding-block-start', 'padding-block-end', 'padding-inline', 'pa"
    "dding-inline-start', 'padding-inline-end'].forEach(function (m) { o.push(['1px', 'auto', '-1px', '10%', '0', '"
    "1px 2px', '1px 2px 3px', 'calc(1px + 2%)', 'initial', '1px auto', '3', 'AUTO', '1PX'].map(function (v) { retur"
    "n CSS.supports(m, v) ? 1 : 0; }).join('')); }); ['margin-block: 1px 2px', 'margin-block: 1px 1px', 'margin-inl"
    "ine: 1PX AUTO', 'margin-block-start: 1px; margin-block-end: 2px', 'padding-inline: 0 2em', 'padding-block: 5%'"
    ", 'margin: 1px; margin-inline: 2px', 'margin-top: 1px; margin-right: 1px; margin-bottom: 1px; margin-left: 1px"
    "; margin-inline: 2px', 'margin-inline-start: calc(1px + 2%)', 'margin-inline: var(--x)', 'margin-inline: inher"
    "it', 'margin-block: initial 2px', 'padding-inline-start: -1px', 'margin-inline: 1px 2px 3px', 'inset-inline: 0"
    " AUTO', 'inset: 0', 'margin-left: 2px; margin-inline-start: 1px'].forEach(function (t) { d.style.cssText = t; "
    "o.push(d.style.cssText + ';' + d.style.marginBlock + ';' + d.style.marginInline + ';' + d.style.paddingInline "
    "+ ';' + d.style.marginBlockStart + ';' + getComputedStyle(d).marginLeft); }); ['', 'direction: rtl', 'writing-"
    "mode: vertical-rl', 'writing-mode: vertical-rl; direction: rtl', 'writing-mode: vertical-lr', 'writing-mode: s"
    "ideways-lr'].forEach(function (w) { n.style.cssText = 'display: none; ' + w + '; margin-block-start: 1px; marg"
    "in-block-end: 2px; margin-inline-start: 3px; margin-inline-end: 4px; padding-block-start: 5px; padding-block-e"
    "nd: 6px; padding-inline-start: 7px; padding-inline-end: 8px'; var c = getComputedStyle(n); o.push(['margin-top"
    "', 'margin-right', 'margin-bottom', 'margin-left', 'padding-top', 'padding-right', 'padding-bottom', 'padding-"
    "left'].concat(['margin-block-start', 'margin-inline-end', 'padding-block-end', 'padding-inline-start', 'margin"
    "-block', 'margin-inline', 'padding-block', 'padding-inline', 'margin', 'padding']).map(function (x) { return c"
    ".getPropertyValue(x); }).join(' ')); }); d.style.cssText = 'margin-inline-start: 20px; padding-inline-start: 1"
    "0px; padding-block: 3px 4px; margin-block: 5px'; function box() { var c = d.getBoundingClientRect(), r = p.get"
    "BoundingClientRect(); return (c.left - r.left) + ',' + (c.top - r.top) + ',' + c.width + ',' + getComputedStyl"
    "e(d).marginInlineStart + ',' + getComputedStyle(d).paddingInline; } o.push(box()); p.style.direction = 'rtl'; "
    "o.push(box()); p.style.direction = ''; d.style.cssText = 'margin-inline: auto; width: 100px'; o.push(box()); d"
    ".style.cssText = 'margin-inline-start: 10%'; o.push(box()); n.style.cssText = 'display: none; margin-inline-st"
    "art: 10%; margin-block-start: 1em'; o.push(getComputedStyle(n).marginLeft + ',' + getComputedStyle(n).marginIn"
    "lineStart + ',' + getComputedStyle(n).marginBlockStart); d.style.cssText = ''; d.style.paddingBlock = '1px 2px"
    "'; d.style.marginInlineEnd = '3px'; d.style.setProperty('margin-block', 'auto'); o.push(d.style.cssText + ';' "
    "+ ('marginBlockStart' in d.style) + ('paddingInline' in d.style) + ('margin-inline-end' in d.style)); var ov ="
    " o.join('|'); fetch('/api/logicalbox?v=' + (ov === '1111110111011|1111100110011|1111100110011|1111110111011|11"
    "11100110011|1111100110011|1001110110001|1001100110001|1001100110001|1001110110001|1001100110001|1001100110001|"
    "margin-block: 1px 2px;;1px 2px;;;1px;0px|margin-block: 1px;;1px;;;1px;0px|margin-inline: 1px auto;;;1px auto;;"
    ";1px|margin-block: 1px 2px;;1px 2px;;;1px;0px|padding-inline: 0px 2em;;;;0px 2em;;0px|padding-block: 5%;;;;;;0"
    "px|margin: 1px; margin-inline: 2px;;;2px;;;2px|margin: 1px; margin-inline: 2px;;;2px;;;2px|margin-inline-start"
    ": calc(2% + 1px);;;;;;7px|margin-inline: var(--x);;;var(--x);;;0px|margin-inline: inherit;;;inherit;;;0px|;;;;"
    ";0px|;;;;;0px|;;;;;0px|inset-inline: 0px auto;;;;;;0px|inset: 0px;;;;;;0px|margin-left: 2px; margin-inline-sta"
    "rt: 1px;;;;;;1px|1px 4px 2px 3px 5px 8px 6px 7px 1px 4px 6px 7px 1px 2px 3px 4px 5px 6px 7px 8px 1px 4px 2px 3"
    "px 5px 8px 6px 7px|1px 3px 2px 4px 5px 7px 6px 8px 1px 4px 6px 7px 1px 2px 3px 4px 5px 6px 7px 8px 1px 3px 2px"
    " 4px 5px 7px 6px 8px|3px 1px 4px 2px 7px 5px 8px 6px 1px 4px 6px 7px 1px 2px 3px 4px 5px 6px 7px 8px 3px 1px 4"
    "px 2px 7px 5px 8px 6px|4px 1px 3px 2px 8px 5px 7px 6px 1px 4px 6px 7px 1px 2px 3px 4px 5px 6px 7px 8px 4px 1px"
    " 3px 2px 8px 5px 7px 6px|3px 2px 4px 1px 7px 6px 8px 5px 1px 4px 6px 7px 1px 2px 3px 4px 5px 6px 7px 8px 3px 2"
    "px 4px 1px 7px 6px 8px 5px|4px 2px 3px 1px 8px 6px 7px 5px 1px 4px 6px 7px 1px 2px 3px 4px 5px 6px 7px 8px 4px"
    " 2px 3px 1px 8px 6px 7px 5px|20,0,280,20px,10px 0px|0,0,280,20px,10px 0px|100,0,100,100px,0px|30,0,270,30px,0p"
    "x|10%,10%,16px|padding-block: 1px 2px; margin-inline-end: 3px; margin-block: auto;;truetruetrue' ? 'LOGICALBOX"
    "OK' : 'LOGICALBOXBAD:' + encodeURIComponent(ov)));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
