/* A click on a button that acts on another element: HTML §6.12.1's popover target and §4.10.6's command, on popovers
   (one of them in a shadow tree) and on a dialog, and what hides a popover without a click: its removal, a change of its
   `popover` attribute, and a press outside it (§6.12.2). The values are what Chrome 159.0.8154.112 gives for the same
   page.
   Two of test_forced.c's exploring documents (its TF_DOCS table). Each ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_POPBUTTON_H
#define ENGINE_HOST_FIXTURE_POPBUTTON_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_POPBUTTON[] =
    "<!doctype html><html><body>"
    "<button id='pbT' popovertarget='pbP'>t</button>"
    "<button id='pbS' popovertarget='pbP' popovertargetaction='show'>s</button>"
    "<button id='pbH' popovertarget='pbP' popovertargetaction='hide'>h</button>"
    "<input type='button' id='pbI' popovertarget='pbP' value='i'>"
    "<button id='pbB' popovertarget='pbP' popovertargetaction='bogus' disabled>b</button>"
    "<div id='pbP' popover>p<button id='pbIn'>x</button></div>"
    "<button id='pbC' commandfor='pbP' command='show-popover' popovertarget='pbQ'>c</button>"
    "<button id='pbBad' commandfor='pbQ' command='close' popovertarget='pbQ'>c</button>"
    "<div id='pbQ' popover='manual'>q</div>"
    "<button id='pbD' commandfor='pbDlg' command='show-modal'>d</button>"
    "<dialog id='pbDlg'><button id='pbX' commandfor='pbDlg' command='close' value='done'>x</button></dialog>"
    "<button id='pbU' commandfor='pbQ' command='--mine'>u</button>"
    "<div id='pbHost'></div>"
    "<script>"
    "var pbLog = [];"
    "function pbGet(id) { return document.getElementById(id); }"
    "function pbOpen(id) { return pbGet(id).matches(':popover-open') ? 1 : 0; }"
    "function pbSay(k) { fetch('/api/pb/' + k + '?l=' + pbLog.join('_')); pbLog = []; }"
    "['pbP', 'pbQ', 'pbDlg'].forEach(function (i) {"
    "  pbGet(i).addEventListener('beforetoggle', function (e) {"
    "    pbLog.push(i.slice(2) + e.newState[0] + (e.source ? e.source.id.slice(2) : '-'));"
    "  });"
    "  pbGet(i).addEventListener('command', function (e) {"
    "    pbLog.push(e.command + e.source.id.slice(2) + e.cancelable + e.bubbles + (e instanceof CommandEvent));"
    "    if (window.pbStop) e.preventDefault();"
    "  });"
    "});"
    "pbGet('pbT').click(); pbLog.push(pbOpen('pbP')); pbGet('pbT').click(); pbLog.push(pbOpen('pbP'));"
    "pbGet('pbS').click(); pbGet('pbS').click(); pbGet('pbH').click(); pbGet('pbH').click();"
    "pbGet('pbI').click(); pbGet('pbB').click(); pbLog.push(pbOpen('pbP')); pbP.hidePopover(); pbSay('target');"
    "pbGet('pbC').click(); pbLog.push(pbOpen('pbP') + '' + pbOpen('pbQ')); pbP.hidePopover();"
    "window.pbStop = 1; pbGet('pbC').click(); pbLog.push(pbOpen('pbP')); window.pbStop = 0;"
    "pbGet('pbU').click(); pbGet('pbBad').click(); pbLog.push(pbOpen('pbQ')); pbSay('command');"
    "pbGet('pbD').click(); pbLog.push(pbGet('pbDlg').open + '' + pbGet('pbDlg').matches(':modal'));"
    "pbGet('pbX').click(); pbLog.push(pbGet('pbDlg').open + pbGet('pbDlg').returnValue); pbSay('dialog');"
    "pbLog.push(pbGet('pbT').popoverTargetElement.id + pbGet('pbB').popoverTargetAction + pbGet('pbC').command);"
    "pbGet('pbT').popoverTargetElement = pbGet('pbQ');"
    "pbLog.push('[' + pbGet('pbT').getAttribute('popovertarget') + ']' + pbGet('pbT').popoverTargetElement.id);"
    "pbGet('pbT').setAttribute('popovertarget', 'pbP'); pbLog.push(pbGet('pbT').popoverTargetElement.id);"
    "pbGet('pbU').commandForElement = null; pbLog.push(pbGet('pbU').hasAttribute('commandfor')); pbSay('idl');"
    "var pbRoot = pbGet('pbHost').attachShadow({ mode: 'open' });"
    "pbRoot.innerHTML = '<button popovertarget=o>o</button><div id=o popover><button popovertarget=n>n</button>' +"
    "  '<div id=n popover>n</div></div>';"
    "pbRoot.querySelectorAll('button')[0].click(); pbRoot.querySelectorAll('button')[1].click();"
    "pbLog.push([].map.call(pbRoot.querySelectorAll('div'), function (d) { return d.matches(':popover-open'); }).join(''));"
    "pbSay('shadow');"
    "pbRoot.getElementById('o').remove(); pbLog.push(pbRoot.children.length);"
    "var pbPop = pbGet('pbP'); pbPop.showPopover(); pbPop.popover = 'manual'; pbLog.push(pbOpen('pbP')); pbPop.showPopover();"
    "pbPop.remove(); pbLog.push(pbPop.matches(':popover-open')); document.body.append(pbPop); pbLog.push(pbOpen('pbP'));"
    "pbSay('gone');"
    /* The autofocus delegate, and no focus to give back where the viewport had it. */
    "var pbF = document.createElement('div'); pbF.popover = ''; document.body.append(pbF);"
    "pbF.innerHTML = '<div tabindex=-1><input disabled autofocus><textarea id=pbTa autofocus></textarea></div>';"
    "pbF.showPopover(); pbLog.push(document.activeElement.id); pbF.hidePopover(); pbLog.push(document.activeElement.id);"
    "pbF.popover = null; pbLog.push(pbF.hasAttribute('popover')); pbF.remove(); pbSay('focus');"
    /* The user agent's boxes of a popover, a dialog and a modal one. */
    "function pbBox(e) { var c = getComputedStyle(e);"
    "  pbLog.push([c.position, c.paddingTop, c.borderTopWidth, c.borderTopStyle, c.overflowY, c.userSelect].join('-')); }"
    "pbPop.showPopover(); pbBox(pbPop); pbPop.hidePopover(); pbGet('pbDlg').show(); pbBox(pbGet('pbDlg'));"
    "pbGet('pbDlg').close(); pbGet('pbDlg').showModal(); pbBox(pbGet('pbDlg')); pbGet('pbDlg').close(); pbSay('box');"
    /* Each world's own popover state and top layer: `pbQ` is open under every world, and `pbP` above it in one. */
    "pbPop.popover = 'auto'; if (location.hash.length > 3) pbPop.showPopover();"
    "setTimeout(function () {"
    "  var top = document.elementFromPoint(innerWidth / 2, innerHeight / 2);"
    "  fetch('/api/pb/world?s=' + pbOpen('pbP') + pbOpen('pbQ') + (top && top.closest('[popover]') || {}).id);"
    "}, 0);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

/* A person's click outside the open popovers hides them before the click event; one inside the outer popover hides the
   inner one alone. The world that hid them itself has none to dismiss, so its click fires no `beforetoggle`. */
static const char HTML_POPDISMISS[] =
    "<!doctype html><html><body>"
    "<p id='pdOut'>outside</p>"
    "<div id='pdA' popover>outer<div id='pdB' popover>inner</div></div>"
    "<script>"
    "var pdWorld = 'open', pdLog = '';"
    "function pdOpen(id) { return document.getElementById(id).matches(':popover-open') ? 1 : 0; }"
    "['pdOut', 'pdA'].forEach(function (i) {"
    "  document.getElementById(i).addEventListener('click', function pdClick(e) {"
    "    fetch('/api/pd/' + i + '?s=' + pdOpen('pdA') + pdOpen('pdB') + (e.isTrusted ? 't' : 'f') + '&w=' + pdWorld + pdLog);"
    "  });"
    "});"
    "['pdA', 'pdB'].forEach(function (i) {"
    "  document.getElementById(i).addEventListener('beforetoggle', function (e) { pdLog += '_' + i + e.newState[0]; });"
    "});"
    "document.getElementById('pdA').showPopover(); document.getElementById('pdB').showPopover();"
    "if (location.hash.length > 3) { pdWorld = 'shut'; document.getElementById('pdA').hidePopover(); }"
    "pdLog = '';"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
