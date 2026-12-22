/* Trusted Types §3.8's prepare the script text and §4.1.2's script text: a script whose child text is not what a compliant
   sink or the parser gave it is refused, or runs what the default policy answers for it, before its type is read and
   whether or not it has a `src`. One path has a default policy and the other none. The values are Chrome
   159.0.8154.112's on the same page. */
#ifndef ENGINE_HOST_FIXTURE_TTSCRIPT_H
#define ENGINE_HOST_FIXTURE_TTSCRIPT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TTSCRIPT[] =
    "<!doctype html><html><head><meta http-equiv=\"Content-Security-Policy\" content=\"require-trusted-types-for 'script'\"></head><body>\n"
    "<script id=stP type=x>stL.push('parsed')</script>\n"
    "<script>\n"
    "var stL = [], stF = null, stN = location.hash === '#policy' ? 'policy' : 'none', stS;\n"
    "var stT = trustedTypes.createPolicy('st', { createScript: function (s) { return s; }, createHTML: function (s) { return s; }, createScriptURL: function (s) { return s; } });\n"
    "if (stN === 'policy') trustedTypes.createPolicy('default', { createScript: function (s, t, k) { stL.push('D' + k.slice(0, 3) + s.length); return stF ? stF(s) : s; }, createHTML: function (s) { return s; } });\n"
    "function stM(t) { var s = document.createElement('script'); if (t !== undefined) s.appendChild(document.createTextNode(t)); return s; }\n"
    "function stC(n, f) { stL.push('-' + n); try { f(); } catch (e) { stL.push(e.name); } stF = null; }\n"
    "document.addEventListener('securitypolicyviolation', function (e) { stL.push('V' + e.sample.replace(/\\W/g, '').slice(0, 24)); });\n"
    "stC('append', function () { stS = stM(\"stL.push(1)\"); document.body.append(stS); });\n"
    "stC('again', function () { stS.text = stT.createScript('stL.push(2)'); });\n"
    "stC('clone', function () { stS = stM(); stS.text = stT.createScript('stL.push(3)'); document.body.append(stS.cloneNode(true)); });\n"
    "stC('parsed', function () { stP.type = ''; stP.append(''); });\n"
    "stC('split', function () { stS = stM(); stS.textContent = stT.createScript('stL.push(4)'); stS.firstChild.splitText(3); document.body.append(stS); });\n"
    "stC('inner', function () { stS = stM(); stS.innerText = stT.createScript('stL.push(5)'); document.body.append(stS); });\n"
    "stC('plain', function () { stS = stM('x'); stS.textContent = null; stL.push(stS.childNodes.length); });\n"
    "stC('data', function () { stS = stM(); stS.text = stT.createScript(';'); stS.firstChild.data = 'stL.push(6)'; document.body.append(stS); });\n"
    "stC('html', function () { stS = stM(); stS.innerHTML = stT.createHTML('stL.push(7)'); document.body.append(stS); });\n"
    "stC('svg', function () { stS = document.createElementNS('http://www.w3.org/2000/svg', 'script'); stS.append('stL.push(8)'); document.body.append(stS); });\n"
    "stC('type', function () { stS = stM('stL.push(9)'); stS.type = 'x'; document.body.append(stS); });\n"
    "stC('null', function () { stF = function () { return null; }; stS = stM('stL.push(10)'); document.body.append(stS); });\n"
    "stC('throw', function () { stF = function () { throw new RangeError('no'); }; stS = stM('stL.push(11)'); document.body.append(stS); });\n"
    "stC('other', function () { stF = function () { return 'stL.push(12)'; }; stS = stM('stL.push(13)'); document.body.append(stS); stL.push(stS.text.length); });\n"
    "stC('remove', function () { stF = function (s) { stS.remove(); return s; }; stS = stM('stL.push(14)'); document.body.append(stS); });\n"
    "stC('two', function () { var f = document.createDocumentFragment(); f.append(stM('stL.push(17)'), stM('stL.push(18)')); document.body.append(f); });\n"
    "stC('src', function () { stS = stM('stL.push(19)'); stS.type = 'x'; document.body.append(stS); stS.type = ''; stS.src = stT.createScriptURL('data:text/javascript,stL.push(20)'); });\n"
    "stL.push('-end');\n"
    "(function stW() { if (stL.indexOf(20) < 0) setTimeout(stW, 50); else setTimeout(function () { fetch('/api/st-done-' + stN + '?l=' + stL.join('.')); }, 100); })();\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
