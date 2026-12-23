/* The scrollbar-width document: css-scrollbars-1 §3 "Scrollbar Thickness: the scrollbar-width property", read
   through the grammar (CSS.supports, the inline specified value) and getComputedStyle, with the property not
   inherited and no `-webkit-` alias, and an `overflow: scroll` box whose client and offset sizes no keyword
   changes (this user agent, like Chrome 155's overlay scrollbars in the oracle's profile, renders none). The
   expected string is Chrome for Testing 155.0.8059.84's for this page's own bytes with fetch answered. The fork
   paragraph runs first and branches on a storage read the page never stored: one world declares `thin`, one
   `none`, and each reports W or A where its computed value is its own arm's, and BAD otherwise.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SCROLLBARWIDTH_H
#define ENGINE_HOST_FIXTURE_SCROLLBARWIDTH_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SCROLLBARWIDTH[] =
    "<!doctype html><html><head></head><body><div id=s><div id=b></div></div><div id=x style=\"width:100px;height:5"
    "0px;overflow:scroll\"><div style=\"height:200px\"></div></div><div id=d></div><div id=k></div><script>var k = "
    "document.getElementById('k'), kv = localStorage.getItem('sbw'); k.style.scrollbarWidth = kv === 'w' ? 'thin' :"
    " 'none'; var kr = getComputedStyle(k).scrollbarWidth; fetch('/api/scrollbarwidthfork?r=' + (kr === 'thin' ? 'W"
    "' : kr === 'none' ? 'A' : 'BAD')); var o = [], d = document.getElementById('d'); ['auto', 'thin', 'none', 'THI"
    "N', 'thin none', 'auto thin', '10px', '', 'initial', 'inherit', 'unset', 'revert', 'var(--x)', 'thin !importan"
    "t'].forEach(function (v) { d.style.scrollbarWidth = ''; d.style.setProperty('scrollbar-width', v); o.push(v + "
    "';' + CSS.supports('scrollbar-width', v) + ';' + d.style.scrollbarWidth + ';' + getComputedStyle(d).scrollbarW"
    "idth); }); var x = document.getElementById('x'); document.getElementById('s').style.scrollbarWidth = 'none'; o"
    ".push(getComputedStyle(document.getElementById('b')).scrollbarWidth + ';' + ('scrollbarWidth' in d.style) + ';"
    "' + ('webkitScrollbarWidth' in d.style)); ['auto', 'thin', 'none'].forEach(function (v) { x.style.scrollbarWid"
    "th = v; o.push(v + ':' + x.clientWidth + 'x' + x.clientHeight + ':' + x.offsetWidth); }); var ov = o.join('|')"
    "; fetch('/api/scrollbarwidth?v=' + (ov === 'auto;true;auto;auto|thin;true;thin;thin|none;true;none;none|THIN;t"
    "rue;thin;thin|thin none;false;;auto|auto thin;false;;auto|10px;false;;auto|;false;;auto|initial;true;initial;a"
    "uto|inherit;true;inherit;auto|unset;true;unset;auto|revert;true;revert;auto|var(--x);true;var(--x);auto|thin !"
    "important;false;;auto|auto;true;false|auto:100x50:100|thin:100x50:100|none:100x50:100' ? 'SCROLLBARWIDTHOK' : "
    "'SCROLLBARWIDTHBAD:' + encodeURIComponent(ov)));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
