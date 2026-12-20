/* The text-size-adjust document: css-size-adjust-1 §3 "Size adjustment control: the text-size-adjust property" and
   Compat §3.4.2's `-webkit-text-size-adjust`, read through the grammar (CSS.supports under both names), the
   declaration block's serialization under the alias, getComputedStyle (Chrome 155's `none` as `100%`), inheritance,
   and the absence of an effect on a desktop viewport: an ancestor's and the element's own value leave `font-size`,
   a block's height and a span's width as they were. The expected string is Chrome for Testing 155.0.8059.84's for
   this page's own bytes with fetch answered. The fork paragraph runs first and branches on a storage read the page
   never stored: one world sets `150%` and one `none` through the alias, and each reports W or A where its computed
   value is its own arm's, and BAD otherwise. One of test_forced.c's exploring
   documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_TEXTSIZEADJUST_H
#define ENGINE_HOST_FIXTURE_TEXTSIZEADJUST_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TEXTSIZEADJUST[] =
    "<!doctype html><html><head></head><body><div id=k>k</div><div id=p style=\"width: 300px\"><div id=d>hello world<"
    "/div></div><span id=s>hello world</span><script>var k = document.getElementById('k'), kv = localStorage.getIte"
    "m('tsa'); k.style.webkitTextSizeAdjust = kv === 'w' ? '150%' : 'none'; var kt = getComputedStyle(k).textSizeAd"
    "just; fetch('/api/textsizeadjustfork?r=' + (kt === '150%' ? 'W' : kt === '100%' ? 'A' : 'BAD')); var o = [], d"
    " = document.getElementById('d'), p = document.getElementById('p'), s = document.getElementById('s'); ['text-si"
    "ze-adjust', '-webkit-text-size-adjust'].forEach(function (m) { o.push(['auto', 'none', '100%', '150%', '0%', '"
    "-10%', '1.5', 'AUTO', 'NONE', 'auto none', 'initial', 'inherit', 'calc(10% + 5%)', '10px', '50% !important', '"
    "150.0%'].map(function (v) { return CSS.supports(m, v) ? 1 : 0; }).join('')); }); ['auto', 'none', '100%', '150"
    "%', '0%', '-10%', '1.5', 'AUTO', 'NONE', 'auto none', 'initial', 'inherit', 'calc(10% + 5%)', '10px', '50% !im"
    "portant', '150.0%'].forEach(function (v) { d.removeAttribute('style'); d.style.setProperty('-webkit-text-size-"
    "adjust', v); o.push(v + ';' + d.style.cssText + ';' + d.style.getPropertyValue('text-size-adjust') + ';' + d.s"
    "tyle.webkitTextSizeAdjust + ';' + getComputedStyle(d).textSizeAdjust + ';' + getComputedStyle(d).getPropertyVa"
    "lue('-webkit-text-size-adjust')); }); d.removeAttribute('style'); p.style.textSizeAdjust = '150%'; o.push(getC"
    "omputedStyle(d).textSizeAdjust); var f0 = getComputedStyle(d).fontSize, h0 = d.getBoundingClientRect().height,"
    " w0 = s.getBoundingClientRect().width; var same = true; ['none', '300%', '0%', 'auto'].forEach(function (v) { "
    "p.style.textSizeAdjust = v; s.style.textSizeAdjust = v; same = same && getComputedStyle(d).fontSize === f0 && "
    "d.getBoundingClientRect().height === h0 && s.getBoundingClientRect().width === w0 && getComputedStyle(s).lineH"
    "eight === 'normal'; }); o.push(f0 + ';' + same); o.push(('textSizeAdjust' in d.style) + ';' + ('webkitTextSize"
    "Adjust' in d.style) + ';' + ('WebkitTextSizeAdjust' in d.style) + ';' + ('-webkit-text-size-adjust' in d.style"
    ")); d.style.cssText = 'text-size-adjust: 50%; -webkit-text-size-adjust: none'; o.push(d.style.cssText); var ov"
    " = o.join('|'); fetch('/api/textsizeadjust?v=' + (ov === '1111100110111001|1111100110111001|auto;text-size-adj"
    "ust: auto;;auto;auto;auto;auto|none;text-size-adjust: none;;none;none;100%;100%|100%;text-size-adjust: 100%;;1"
    "00%;100%;100%;100%|150%;text-size-adjust: 150%;;150%;150%;150%;150%|0%;text-size-adjust: 0%;;0%;0%;0%;0%|-10%;"
    ";;;auto;auto|1.5;;;;auto;auto|AUTO;text-size-adjust: auto;;auto;auto;auto;auto|NONE;text-size-adjust: none;;no"
    "ne;none;100%;100%|auto none;;;;auto;auto|initial;text-size-adjust: initial;;initial;initial;auto;auto|inherit;"
    "text-size-adjust: inherit;;inherit;inherit;auto;auto|calc(10% + 5%);text-size-adjust: calc(15%);;calc(15%);cal"
    "c(15%);15%;15%|10px;;;;auto;auto|50% !important;;;;auto;auto|150.0%;text-size-adjust: 150%;;150%;150%;150%;150"
    "%|150%|16px;true|true;true;true;true|text-size-adjust: none;' ? 'TEXTSIZEADJUSTOK' : 'TEXTSIZEADJUSTBAD:' + en"
    "codeURIComponent(ov)));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
