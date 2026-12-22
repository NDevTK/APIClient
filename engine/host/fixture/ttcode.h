/* HTML §8.1.6.3's HostGetCodeForEval: a TrustedScript given to eval or a Function constructor is its data, read without its
   toString, and under `require-trusted-types-for 'script'` eval compiles it where it refuses a string. The values are Chrome
   159.0.8154.112's on the same page. */
#ifndef ENGINE_HOST_FIXTURE_TTCODE_H
#define ENGINE_HOST_FIXTURE_TTCODE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TTCODE[] =
    "<!doctype html><html><head></head><body>\n"
    "<script>\n"
    "var tcL = [], tcN = location.hash === '#enforce' ? 'enforce' : 'none', tcM;\n"
    "if (tcN === 'enforce') {\n"
    "  tcM = document.createElement('meta'); tcM.httpEquiv = 'Content-Security-Policy'; tcM.content = \"require-trusted-types-for 'script'\";\n"
    "  document.head.appendChild(tcM);\n"
    "}\n"
    "var tcP = trustedTypes.createPolicy('tc', { createHTML: function (s) { return s; }, createScript: function (s) { return s; } });\n"
    "function tcS(s) { return tcP.createScript(s); }\n"
    "function tcC(n, f) { var r; try { r = f(); } catch (e) { r = e.name; } tcL.push(n + '_' + (typeof r === 'object' ? 'object' : r)); }\n"
    "var tcF = tcS('return 5'); tcF.toString = function () { tcL.push('toString'); return 'return 6'; };\n"
    "tcC('direct', function () { var k = 7; return eval(tcS('k+1')); });\n"
    "tcC('indirect', function () { return (0, eval)(tcS('1+1')); });\n"
    "tcC('spread', function () { return eval(...[tcS('2+1')]); });\n"
    "tcC('string', function () { return eval('1+3'); });\n"
    "tcC('html', function () { return eval(tcP.createHTML('1')); });\n"
    "tcC('object', function () { return eval({}); });\n"
    "tcC('fn', function () { return new Function(tcS('a'), tcS('return a+4'))(1); });\n"
    "tcC('fnmix', function () { return new Function('a', tcS('return a+5'))(1); });\n"
    "tcC('fnstr', function () { return Function('return 7')(); });\n"
    "tcC('forged', function () { return Function(tcF)(); });\n"
    "tcC('forgedeval', function () { return eval(tcF); });\n"
    "tcC('gen', function () { return (function* () {}).constructor(tcS('yield 8'))().next().value; });\n"
    "tcC('syntax', function () { return eval(tcS('}')); });\n"
    "setTimeout(tcS('tcL.push(\"timer\")'), 0);\n"
    "setTimeout(function () { fetch('/api/tc-done-' + tcN + '?l=' + tcL.join('.')); }, 50);\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
