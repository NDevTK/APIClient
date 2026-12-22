/* Where each form of call stands in a stack, as V8 has it: the name just before the `(`, and the `(` itself after anything
   else, a name that is a keyword included. The values are Chrome 159.0.8154.112's on the same page. */
#ifndef ENGINE_HOST_FIXTURE_CALLPOS_H
#define ENGINE_HOST_FIXTURE_CALLPOS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CALLPOS[] =
    "<!doctype html><html><head></head><body><script>\n"
    "var cpR, cpE = function (k) { return new Error().stack.split('\\n')[k].replace(/^.*:(\\d+:\\d+)\\)*$/, '$1'); };\n"
    "var cpT = function () { cpR = cpE(3); return 1; }, o = { t: cpT, a: { t: cpT }, h: function () {} }, t = cpT;\n"
    "o.g = function () { return Object.assign(function () { cpR = cpE(3); }, { t: cpT }); };\n"
    "['catch', 'get', 'async', 'static', 'let', 'if', 'yield'].forEach(function (k) { o[k] = cpT; });\n"
    "var g = o.g, cpA = [\"o.t()\", \"o . t ()\", \"o['t']()\", \"(o.t)()\", \"o?.t()\", \"o.t?.()\", \"o.catch()\", \"o.get()\", \"o.async()\", \"o.static()\", \"o.let()\",\n"
    "  \"o.if()\", \"o.yield()\", \"t ()\", \"(t)()\", \"g()()\", \"o.g()()\", \"new t()\", \"new o.t()\", \"o.t``\", \"t``\", \"o.a.t()\", \"o.a['t']()\",\n"
    "  \"(function(){return t()})()\", \"o.g ( ) . t ( )\", \"o.h(o.t())\", \"o.t(\\n1)\", \"o\\n.t()\"];\n"
    "fetch('/api/cp-done?p=' + cpA.map(function (s) { cpR = 'none'; try { (0, eval)(s); } catch (e) { cpR = e.name; } return cpR; }).join(','));\n"
    "</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
