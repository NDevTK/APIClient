/* The activation behaviors of a checkbox, a radio button, a label, a summary and a reset button (HTML §4.10.5,
   §4.10.4, §4.11.2, §4.10.22.6): what each click changes, which events it fires and in which order, and what
   preventDefault restores. The page logs its own script clicks and states each log in one request; every value is
   Chrome 159.0.8154.112's for this page. Then one world clicks a checkbox, a radio button and a summary and its
   sibling does not, and each reads the state of the three in a later task.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_CHECKCLICK_H
#define ENGINE_HOST_FIXTURE_CHECKCLICK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CHECKCLICK[] =
    "<!doctype html><html><body>"
    "<div id='kk'><input type='checkbox' id='kc'>"
    "<input type='radio' name='kr' id='kr1' checked><input type='radio' name='kr' id='kr2' checked>"
    "<label id='kl'>q<b id='kb'>b</b><input type='checkbox' id='kc2'><button type='button' id='kn'>n</button></label>"
    "<details id='kd' name='ka'><summary id='ks'>s</summary>d</details><details id='kd2' name='ka' open>e</details>"
    "<form id='kf'><input id='kt' value='a'><input type='checkbox' id='kc3' checked><textarea id='kx'>x</textarea>"
    "<select id='ke'><option id='ko1'>1<option id='ko2' selected>2</select><output id='ko'>o</output>"
    "<button type='reset' id='kz'>z</button></form></div>"
    "<div id='kw'><input type='checkbox' id='wc'><input type='radio' name='wr' id='wr1' checked>"
    "<input type='radio' name='wr' id='wr2'><details id='wd'><summary id='ws'>s</summary>d</details></div>"
    "<script>"
    "function kGet(id) { return document.getElementById(id); }"
    "var kLog = [], kk = kGet('kk');"
    "function kSay(p) { fetch('/api/kk-' + p + '?l=' + kLog.join('.')); kLog = []; }"
    "function kBits(ids) { return ids.map(function (i) { return kGet(i).checked ? 1 : 0; }).join(''); }"
    "['click', 'input', 'change', 'reset'].forEach(function (t) {"
    "  kk.addEventListener(t, function (e) {"
    "    kLog.push(t[0] + t[1] + '_' + e.target.id + (t == 'click' ? kBits(['kc', 'kr1', 'kr2', 'kc2', 'kc3']) : ''));"
    "  });"
    "});"
    "function kStop(e) { e.preventDefault(); }"
    "function kCanceled(el) { el.addEventListener('click', kStop); el.click(); el.removeEventListener('click', kStop); }"
    "kLog.push(kBits(['kr1', 'kr2']));"
    "kGet('kc').indeterminate = true; kGet('kc').click(); kLog.push(kBits(['kc']) + kGet('kc').indeterminate);"
    "kSay('box');"
    "kGet('kc').indeterminate = true; kCanceled(kGet('kc')); kLog.push(kBits(['kc']) + kGet('kc').indeterminate);"
    "kSay('stop');"
    "kGet('kr1').click(); kGet('kr1').click(); kCanceled(kGet('kr2')); kLog.push(kBits(['kr1', 'kr2']));"
    "kSay('radio');"
    "kGet('kb').click(); kGet('kn').click(); kCanceled(kGet('kl')); kSay('label');"
    "kGet('kt').value = 'v'; kGet('kc3').checked = false; kGet('kx').value = 'w'; kGet('ko1').selected = true;"
    "kGet('ko').value = 'p'; kGet('kz').click();"
    "kLog.push(kGet('kt').value + kBits(['kc3']) + kGet('kx').value + (kGet('ko1').selected ? 1 : 0) + (kGet('ko2').selected ? 1 : 0) + kGet('ko').value);"
    "kSay('reset');"
    /* A form in another form, which only a script makes: the inner form's `reset` stops at the outer one. */
    "var kIn = document.createElement('form'); kIn.id = 'kin'; kIn.innerHTML = '<button type=reset>'; kGet('kf').append(kIn);"
    "['reset', 'other'].forEach(function (t) { kGet('kf').addEventListener(t, function (e) { kLog.push('out' + t); }); });"
    "kIn.addEventListener('reset', function () { kLog.push('in'); }); kIn.firstChild.click();"
    "kIn.dispatchEvent(new Event('other', { bubbles: true })); kIn.remove(); kSay('nest');"
    "['kd', 'kd2'].forEach(function (i) {"
    "  kGet(i).addEventListener('toggle', function (e) { kLog.push(i + e.oldState[0] + e.newState[0]); });"
    "});"
    "setTimeout(function () {"
    "  kLog = []; kGet('ks').click(); kLog.push(kGet('kd').open + '' + kGet('kd2').open);"
    "  setTimeout(function () { kSay('toggle'); }, 0);"
    "}, 0);"
    "if (location.hash.length > 3) { kGet('wc').click(); kGet('wr2').click(); kGet('ws').click(); }"
    "setTimeout(function () {"
    "  fetch('/api/kk-world?s=' + kBits(['wc', 'wr1', 'wr2']) + kGet('wd').open);"
    "}, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
