/* The text-size-adjust document: css-size-adjust-1 §3 "Size adjustment control: the text-size-adjust property" and
   Compat §3.4.2's `-webkit-text-size-adjust`, read through the grammar (CSS.supports under both names), the
   declaration block's serialization under the alias, getComputedStyle (Chrome 155's `none` as `100%`), inheritance,
   and the absence of an effect on a desktop viewport: an ancestor's and the element's own value leave `font-size`,
   a block's height and a span's width as they were. The expected string is Chrome for Testing 155.0.8059.84's for
   this page's own bytes with fetch answered. The fork paragraph runs first and branches on a storage read the page
   never stored: one world sets `150%` and one `none` through the alias, and each reports W or A where its computed
   value is its own arm's and its `font-size` is unchanged, and BAD otherwise. One of test_forced.c's exploring
   documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_TEXTSIZEADJUST_H
#define ENGINE_HOST_FIXTURE_TEXTSIZEADJUST_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TEXTSIZEADJUST[] =
    "<!doctype html><html><head></head><body><div id=k>k</div><div id=p style=\"width: 300px\"><div id=d>hello world<"
    "/div></div><span id=s>hello world</span><script>var k = document.getElementById('k'), kv = localStorage.getIte"
    "m('tsa'); k.style.webkitTextSizeAdjust = kv === 'w' ? '150%' : 'none'; var kc = getComputedStyle(k), kt = kc.t"
    "extSizeAdjust, kf = kc.fontSize; fetch('/api/textsizeadjustfork?r=' + (kt === '150%' && kf === '16px' ? 'W' : "
    "kt === '100%' && kf === '16px' ? 'A' : 'BAD')); var o = [], d = document.getElementById('d'), p = document.get"
    "ElementById('p'), s = document.getElementById('s'); ['text-size-adjust', '-webkit-text-size-adjust'].forEach(f"
    "unction (m) { o.push(['auto', 'none', '100%', '150%', '0%', '-10%', '1.5', 'AUTO', 'NONE', 'auto none', 'initi"
    "al', 'inherit', 'calc(10% + 5%)', '10px', '50% !important', '150.0%'].map(function (v) { return CSS.supports(m"
    ", v) ? 1 : 0; }).join('')); }); ['auto', 'none', '100%', '150%', '0%', '-10%', '1.5', 'AUTO', 'NONE', 'auto no"
    "ne', 'initial', 'inherit', 'calc(10% + 5%)', '10px', '50% !important', '150.0%'].forEach(function (v) { d.remo"
    "veAttribute('style'); d.style.setProperty('-webkit-text-size-adjust', v); o.push(v + ';' + d.style.cssText + '"
    ";' + d.style.getPropertyValue('text-size-adjust') + ';' + d.style.webkitTextSizeAdjust + ';' + getComputedStyl"
    "e(d).textSizeAdjust + ';' + getComputedStyle(d).getPropertyValue('-webkit-text-size-adjust')); }); d.removeAtt"
    "ribute('style'); p.style.textSizeAdjust = '150%'; o.push(getComputedStyle(d).textSizeAdjust); var f0 = getComp"
    "utedStyle(d).fontSize, h0 = d.getBoundingClientRect().height, w0 = s.getBoundingClientRect().width; var same ="
    " true; ['none', '300%', '0%', 'auto'].forEach(function (v) { p.style.textSizeAdjust = v; s.style.textSizeAdjus"
    "t = v; same = same && getComputedStyle(d).fontSize === f0 && d.getBoundingClientRect().height === h0 && s.getB"
    "oundingClientRect().width === w0 && getComputedStyle(s).lineHeight === 'normal'; }); o.push(f0 + ';' + same); "
    "o.push(('textSizeAdjust' in d.style) + ';' + ('webkitTextSizeAdjust' in d.style) + ';' + ('WebkitTextSizeAdjus"
    "t' in d.style) + ';' + ('-webkit-text-size-adjust' in d.style)); d.style.cssText = 'text-size-adjust: 50%; -we"
    "bkit-text-size-adjust: none'; o.push(d.style.cssText); var ov = o.join('|'); fetch('/api/textsizeadjust?v=' + "
    "(ov === '1111100110111001|1111100110111001|auto;text-size-adjust: auto;;auto;auto;auto;auto|none;text-size-adj"
    "ust: none;;none;none;100%;100%|100%;text-size-adjust: 100%;;100%;100%;100%;100%|150%;text-size-adjust: 150%;;1"
    "50%;150%;150%;150%|0%;text-size-adjust: 0%;;0%;0%;0%;0%|-10%;;;;auto;auto|1.5;;;;auto;auto|AUTO;text-size-adju"
    "st: auto;;auto;auto;auto;auto|NONE;text-size-adjust: none;;none;none;100%;100%|auto none;;;;auto;auto|initial;"
    "text-size-adjust: initial;;initial;initial;auto;auto|inherit;text-size-adjust: inherit;;inherit;inherit;auto;a"
    "uto|calc(10% + 5%);text-size-adjust: calc(15%);;calc(15%);calc(15%);15%;15%|10px;;;;auto;auto|50% !important;;"
    ";;auto;auto|150.0%;text-size-adjust: 150%;;150%;150%;150%;150%|150%|16px;true|true;true;true;true|text-size-ad"
    "just: none;' ? 'TEXTSIZEADJUSTOK' : 'TEXTSIZEADJUSTBAD:' + encodeURIComponent(ov)));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
