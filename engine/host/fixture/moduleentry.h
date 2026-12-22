/* The module entry document: HTML §8.1.4.4 Calling scripts' module arm. The first inline module holds a top-level
   `await`, so it compiles through the module entry alone, and reads §8.1.6.7.1 HostGetImportMetaProperties' two
   members. The second reads its own function declaration, bound before the body runs (ECMAScript §16.2.1.7.3.1
   InitializeEnvironment), two closures below the body. The script imports a module that statically imports another.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_MODULEENTRY_H
#define ENGINE_HOST_FIXTURE_MODULEENTRY_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_MODULEENTRY[] =
    "<!doctype html><html>"
    "<body>"
    "<script type=module>"
    " fetch('/api/modreach?d=ok');"
    " await Promise.resolve('r');"
    " fetch('/api/modtla?w=resumed');"
    " try { fetch('/api/mmetain?u=' + (import.meta.url === document.baseURI ? 'miURL' : 'miBADURL')"
    " + '&r=' + (import.meta.resolve('./chunk/mdmod.js') === new URL('./chunk/mdmod.js', document.baseURI).href"
    " ? 'miRES' : 'miBADRES') + '&p=' + (Object.getPrototypeOf(import.meta) === null ? 'miNULL' : 'miPROTO'));"
    " } catch (e) { fetch('/api/mmetain?u=' + e.name); }"
    " import('/chunk/mdmeta.js');"
    "</script>"
    "<script type=module>"
    " function mfd(x){ return 'F' + x; }"
    " fetch('/api/mfdtop?d=' + (typeof mfd === 'function' ? 'ok' : typeof mfd));"
    " var mfdlazy = (function(fac){ return fac; })(function(a, b){"
    "   (function(c, d){ d(); })(b, function(){"
    "     fetch('/api/mfdnest?d=' + (typeof mfd === 'function' ? mfd('ok') : typeof mfd)); });"
    " });"
    " mfdlazy(1, 2);"
    "</script>"
    "<script>"
    "(async function(){ fetch('/api/mhask?w=mhASK');"
    " try { await import('/chunk/mdhost.js'); fetch('/api/mhdone?w=mhDONE'); }"
    " catch (mhE) { fetch('/api/mhfail?w=' + mhE.name); } })();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
