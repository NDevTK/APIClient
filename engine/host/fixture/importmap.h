/* The import map document: HTML §8.1.5.3 Import map processing model. The first map's invalid address and empty key are
   null entries and skipped, its unknown top-level key is ignored, and its scope holds for referrers under `/chunk/`
   alone. The script between the maps resolves `/chunk/mdlate.js`, served as JSON so that its load rejects, which puts
   it in the resolved module set: the merge drops the second map's rule for it, and its rule for `mdlib`, which the
   first map has. The third map does not parse and is reported at the global.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_IMPORTMAP_H
#define ENGINE_HOST_FIXTURE_IMPORTMAP_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_IMPORTMAP[] =
    "<!doctype html><html>"
    "<body>"
    "<script type=importmap>{\"imports\": {\"mdlib\": \"/chunk/mdmod.js\", \"mdbadaddr\": \"not a url\","
    " \"\": \"/chunk/mdmod.js\", \"mdgood\": \"/chunk/mdmod.js\"},"
    " \"scopes\": {\"/chunk/\": {\"mdscoped\": \"/chunk/mdmod.js\"}}, \"bogus\": 1}</script>"
    "<script>var imErr = null; window.addEventListener('error', function(e){ imErr = e.error; });"
    " import('/chunk/mdlate.js').then(function(){ fetch('/api/imlate1?w=ilLOADED'); }, function(e){ fetch('/api/imlate1?w=' + e.name); });</script>"
    "<script type=importmap>{\"imports\": {\"mdlib2\": \"/chunk/mdmod.js\", \"mdlib\": \"/chunk/mdbad.js\","
    " \"/chunk/mdlate.js\": \"/chunk/mdmod.js\"}}</script>"
    "<script type=importmap>{not json</script>"
    "<script>"
    "fetch('/api/imerr?w=' + (imErr instanceof SyntaxError ? 'imSYNTAX' : 'imNONE'));"
    "(async function(){ fetch('/api/imask?w=imASK');"
    " try { var ima = await import('mdlib'); fetch('/api/immap?w=' + (ima.default && ima.default.tag === 'mmDEF' ? 'imDEF' : 'imNODEF')); } catch (e) { fetch('/api/immap?w=' + e.name); }"
    " try { var imb = await import('mdlib2'); fetch('/api/immerge?w=' + (imb.default && imb.default.tag === 'mmDEF' ? 'imgDEF' : 'imgNODEF')); } catch (e) { fetch('/api/immerge?w=' + e.name); }"
    " try { await import('mdgood'); fetch('/api/imskip?w=isGOOD'); } catch (e) { fetch('/api/imskip?w=' + e.name); }"
    " try { await import('mdbadaddr'); fetch('/api/imnull?w=inLOADED'); } catch (e) { fetch('/api/imnull?w=' + e.name); }"
    " try { await import('mdscoped'); fetch('/api/imscopeout?w=soLOADED'); } catch (e) { fetch('/api/imscopeout?w=' + e.name); }"
    " try { await import('/chunk/mdscope.js'); } catch (e) { fetch('/api/imscopein?w=' + e.name); }"
    " try { await import('/chunk/mdlate.js'); fetch('/api/imlate2?w=ilLOADED'); } catch (e) { fetch('/api/imlate2?w=' + e.name); }"
    " })();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
