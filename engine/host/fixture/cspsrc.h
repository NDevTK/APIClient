/* What CSP §6.7.2's source lists admit, the values from Chrome 159.0.8154.112 on the same pages. `cspsrc`: a nonce admits a
   script whose `nonce` property differs from its attribute, and none whose tag repeats an attribute or holds `<script` or `<style` in one; a style's nonce has no such rule; a hash spelled `sha-256-` with
   base64url digits admits its script. `cspmeta`: each part that commas delimit in a <meta> is a policy, below any
   descendant of the head, and a policy is added when `content` is written after the insertion, on that path alone. */
#ifndef ENGINE_HOST_FIXTURE_CSPSRC_H
#define ENGINE_HOST_FIXTURE_CSPSRC_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CSPSRC[] =
    "<!doctype html><html><head>\n"
    "<meta http-equiv='Content-Security-Policy' content=\"script-src 'nonce-ok' 'sha-256-GNq8ms8V-IJlitm2yR7esXzSuGk8bKRRoUGnlsv5TJM'; style-src 'nonce-ok'\">\n"
    "<script nonce=ok>\n"
    "var csA = 0, csB = 0, csD = 0, csE = 0, csF = 0, csN = 0, csO = 0, csV = [];\n"
    "document.addEventListener('securitypolicyviolation', function (e) {\n"
    "  if (e.effectiveDirective.indexOf('script') === 0) csV.push(e.effectiveDirective);\n"
    "});\n"
    "</script>\n"
    "<script nonce=ok nonce=ok>csA=1</script>\n"
    "<script nonce=ok data-x=\"<script\">csB=1</script>\n"
    "<script>csD=1</script>\n"
    "<script>csO=1</script>\n"
    "<style nonce=ok>#csP{width:11px}</style><style nonce=ok title nonce>#csP{height:11px}</style>\n"
    "</head><body><p id=csP></p>\n"
    "<script nonce=ok>\n"
    "var csS = document.createElement('script');\n"
    "csS.setAttribute('nonce', 'bad'); csS.nonce = 'ok'; csS.textContent = 'csE=1';\n"
    "document.body.appendChild(csS);\n"
    "csS = document.createElement('script');\n"
    "csS.nonce = 'ok'; csS.setAttribute('data-x', '<STYLE'); csS.textContent = 'csF=1';\n"
    "document.body.appendChild(csS);\n"
    "csN = getComputedStyle(document.getElementById('csP'));\n"
    "setTimeout(function () {\n"
    "  fetch('/api/cs-done?dup=' + csA + '&open=' + csB + '&hash=' + csD + '&prop=' + csE + '&attr=' + csF\n"
    "        + '&none=' + csO + '&style=' + csN.width + '-' + csN.height + '&v=' + csV.sort().join(','));\n"
    "}, 60);\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

static const char HTML_CSPMETA[] =
    "<!doctype html><html><head><meta http-equiv='Content-Security-Policy' content=\"style-src 'none', font-src 'none', sandbox\">\n"
    "</head><body><p id=cmP>p</p>\n"
    "<script>\n"
    "var cmV = [], cmN = 'plain', cmM, cmD, cmR = 0;\n"
    "document.addEventListener('securitypolicyviolation', function (e) {\n"
    "  var v = e.effectiveDirective + '|' + e.originalPolicy;\n"
    "  if (cmV.indexOf(v) < 0) cmV.push(v);\n"
    "});\n"
    "function cmClick() { var b = document.createElement('b'); b.setAttribute('onclick', 'cmR++'); b.click(); }\n"
    "cmD = document.createElement('style'); cmD.textContent = '#cmP{width:9px}'; document.head.appendChild(cmD);\n"
    "cmClick();\n"
    "if (location.hash === '#late') {\n"
    "  cmN = 'late';\n"
    "  cmM = document.createElement('meta'); cmM.httpEquiv = 'Content-Security-Policy';\n"
    "  document.head.appendChild(document.createElement('div')).appendChild(cmM);\n"
    "  cmClick();\n"
    "  cmM.content = \"script-src-attr 'none'\";\n"
    "}\n"
    "cmClick();\n"
    "setTimeout(function () {\n"
    "  fetch('/api/cm-done-' + cmN + '?ran=' + cmR + '&v=' + cmV.join(','));\n"
    "}, 60);\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
