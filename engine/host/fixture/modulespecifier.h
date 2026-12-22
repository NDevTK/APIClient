/* The module specifier document: HTML §8.1.5.1 The resolution algorithm and §8.1.4.2 Fetching scripts under import(). A
   module served as JSON is refused though its body parses, a bare specifier is step 14's TypeError though the address
   it spells is served, two spellings of one URL are one module, and a specifier the page does not know is answered
   both ways. An event handler and a dynamic function name no script, so theirs resolve against the API base URL.
   The first promise is resolved with a thenable whose `then` is a getter over a rest parameter (ECMAScript §27.5.1.3).
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_MODULESPECIFIER_H
#define ENGINE_HOST_FIXTURE_MODULESPECIFIER_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_MODULESPECIFIER[] =
    "<!doctype html><html>"
    "<body>"
    "<script>"
    "(async function(){ fetch('/api/modtypeask?w=mtASK'); try { var bad = await import('/chunk/mdbad.js'); fetch('/api/modtype?w=' + (bad ? 'mtLOADED' : 'mtEMPTY')); } catch (e) { fetch('/api/modtype?w=' + e.name); } })();"
    "(async function(){ fetch('/api/modbareask?w=msASK'); try { await import('chunk/mdmod.js'); fetch('/api/modbare?w=msLOADED'); } catch (e) { fetch('/api/modbare?w=' + e.name); } })();"
    "(async function(){ fetch('/api/modsameask?w=muASK'); try { var a = await import('/chunk/mdmod.js'), b = await import('./chunk/../chunk/mdmod.js'); fetch('/api/modsame?w=' + (a === b ? 'muSAME' : 'muTWO')); } catch (e) { fetch('/api/modsame?w=' + e.name); } })();"
    "var mdh = document.createElement('div');"
    "mdh.setAttribute('onclick', `fetch('/api/modhandlerask?w=ehASK'); import('./chunk/mdmod.js').then(function(n){ fetch('/api/modhandler?w=' + (n.default && n.default.tag === 'mmDEF' ? 'ehDEF' : 'ehNODEF')); }, function(e){ fetch('/api/modhandler?w=' + e.name); });`);"
    "mdh.dispatchEvent(new Event('click'));"
    "(async function(){ fetch('/api/modevalask?w=meASK'); try { var f = await (new Function('return import(\"./chunk/mdmod.js\")'))(); fetch('/api/modeval?w=' + (f.default && f.default.tag === 'mmDEF' ? 'meDEF' : 'meNODEF')); } catch (e) { fetch('/api/modeval?w=' + e.name); } })();"
    "</script>"
    "<script>"
    "new Promise(function (r) { r({ get then() { return function (...cb) { cb[0]('tgOK'); }; } }); })"
    ".then(function (v) { fetch('/api/tgetter?w=' + v); });"
    "import(window.__tfImportSpec).then(function () { fetch('/api/impunk?w=iuRES'); },"
    " function (e) { fetch('/api/impunk?w=' + e.name); });"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
