/* The resize and text-rendering document: css-ui-4 §4.1 "Resizing Boxes: the resize property" and SVG 2 §13.10.2
   "The 'text-rendering' property", read through the grammar (CSS.supports, the inline specified value) and
   getComputedStyle: Chrome 155's `auto` resize computing to `both`, the user agent's `textarea` resize and its
   form-control `text-rendering: auto` under an inherited `geometricPrecision`, resize not inherited, and no
   `-webkit-` alias. The expected string is Chrome for Testing 155.0.8059.84's for this page's own bytes with fetch
   answered. The fork paragraph runs first and branches on a storage read the page never stored: one world declares
   `vertical`, one `auto`, and each reports W or A where its computed value is its own arm's, and BAD otherwise.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_RESIZERENDER_H
#define ENGINE_HOST_FIXTURE_RESIZERENDER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_RESIZERENDER[] =
    "<!doctype html><html><head></head><body><div id=d></div><div id=k></div><div id=p><div id=b></div><textarea id"
    "=t></textarea><input id=i><select id=s></select><button id=u></button></div><script>var k = document.getElemen"
    "tById('k'), kv = localStorage.getItem('rz'); k.style.resize = kv === 'w' ? 'vertical' : 'auto'; var kr = getCo"
    "mputedStyle(k).resize; fetch('/api/rzrenderfork?r=' + (kr === 'vertical' ? 'W' : kr === 'both' ? 'A' : 'BAD'))"
    "; var o = [], d = document.getElementById('d'); function rd(n, vs) { vs.forEach(function (v) { d.removeAttribu"
    "te('style'); d.style.setProperty(n, v); o.push(v + ';' + CSS.supports(n, v) + ';' + d.style.getPropertyValue(n"
    ") + ';' + getComputedStyle(d).getPropertyValue(n)); }); } rd('resize', ['none', 'both', 'horizontal', 'vertica"
    "l', 'block', 'inline', 'auto', 'BOTH', 'none both', 'internal-textarea-auto', '', 'initial', 'inherit', 'unset"
    "', 'var(--x)', 'both !important']); rd('text-rendering', ['auto', 'optimizeSpeed', 'optimizeLegibility', 'geom"
    "etricPrecision', 'OPTIMIZESPEED', 'crisp-edges', 'auto auto', 'inherit']); var p = document.getElementById('p'"
    "); p.style.resize = 'both'; p.style.textRendering = 'geometricPrecision'; ['b', 't', 'i', 's', 'u'].forEach(fu"
    "nction (id) { var e = getComputedStyle(document.getElementById(id)); o.push(id + ';' + e.resize + ';' + e.text"
    "Rendering); }); o.push(('resize' in d.style) + ';' + ('textRendering' in d.style) + ';' + CSS.supports('-webki"
    "t-resize', 'both') + ';' + CSS.supports('-webkit-text-rendering', 'auto')); var ov = o.join('|'); fetch('/api/"
    "rzrender?v=' + (ov === 'none;true;none;none|both;true;both;both|horizontal;true;horizontal;horizontal|vertical"
    ";true;vertical;vertical|block;true;block;block|inline;true;inline;inline|auto;true;auto;both|BOTH;true;both;bo"
    "th|none both;false;;none|internal-textarea-auto;false;;none|;false;;none|initial;true;initial;none|inherit;tru"
    "e;inherit;none|unset;true;unset;none|var(--x);true;var(--x);none|both !important;false;;none|auto;true;auto;au"
    "to|optimizeSpeed;true;optimizespeed;optimizespeed|optimizeLegibility;true;optimizelegibility;optimizelegibilit"
    "y|geometricPrecision;true;geometricprecision;geometricprecision|OPTIMIZESPEED;true;optimizespeed;optimizespeed"
    "|crisp-edges;false;;auto|auto auto;false;;auto|inherit;true;inherit;auto|b;none;geometricprecision|t;both;auto"
    "|i;none;auto|s;none;auto|u;none;auto|true;true;false;false' ? 'RESIZERENDEROK' : 'RESIZERENDERBAD:' + encodeUR"
    "IComponent(ov)));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
