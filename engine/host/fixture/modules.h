/* The modules document: a module's top-level bindings read through a dynamic import(), by the program that evaluated it
   and by both worlds of a branch taken before the import, and by the tool's drive of the module's own functions. A
   module is linked once, and the cells its body writes are each flow's. The reach records read no binding.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_MODULES_H
#define ENGINE_HOST_FIXTURE_MODULES_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_MODULES[] =
    "<!doctype html><html>"
    "<body>"
    /* The branch forks here, so a later test of `cfg.admin` is decided inside the arm that holds it. */
    "<script>var cfg = { admin: state.admin }; if (cfg.admin) { cfg.arm = 'A'; } else { cfg.arm = 'P'; }</script>"
    "<script>"
    "(async function(){ fetch('/api/modentered?w=mmENTER'); var ns = await import('/chunk/mdmod.js'); fetch('/api/modconst?w=' + ns.mmProbe()); fetch('/api/moddefault?w=' + (ns.default && ns.default.tag ? ns.default.tag : 'mmNODEF')); })();"
    "(async function(){ var mw = await import('/chunk/mdmod.js'); fetch('/api/modworldreach?w=' + (cfg.admin ? 'A' : 'P')); fetch('/api/modworld?w=' + (cfg.admin ? 'A' : 'P') + mw.mmProbe()); })();"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
