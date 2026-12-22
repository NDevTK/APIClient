/* The binding worlds document: a script's own bindings read from both worlds of a branch. A top-level `const` is read
   by its own default parameter in a continuation (ECMAScript §10.2.11 FunctionDeclarationInstantiation evaluates the
   initializer at the call, after §14.3.1 Let and Const Declarations has initialised the cell), and a closure caches
   an object whose property its factory writes, the CommonJS shape of a bundle. The reach records read neither.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_BINDINGWORLDS_H
#define ENGINE_HOST_FIXTURE_BINDINGWORLDS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_BINDINGWORLDS[] =
    "<!doctype html><html>"
    "<body>"
    /* The branch forks here, so a later test of `cfg.admin` is decided inside the arm that holds it. */
    "<script>var cfg = { admin: state.admin }; if (cfg.admin) { cfg.arm = 'A'; } else { cfg.arm = 'P'; }</script>"
    "<script>"
    "const mdSelf = (i, m = mdSelf) => (m === mdSelf ? 'mdOK' : 'mdWRONG'); (async function(){ await 0; fetch('/api/selfdefault?w=' + mdSelf([0])); })();"
    "const mdFork = (i, m = mdFork) => (m === mdFork ? 'mdfOK' : 'mdfWRONG'); (async function(){ await 0; fetch('/api/mdforkreach?w=' + (cfg.admin ? 'A' : 'P')); fetch('/api/mdforkpath?w=' + (cfg.admin ? 'A' : 'P') + mdFork([0])); })();"
    "var _cjg = (function(){ var c; function f(m){ m.exports = { tag: 'cjHELD' }; }"
    " return function(){ return c || (f(c = { exports: {} }), c.exports); }; })();"
    "fetch('/api/cjreach?w=' + (cfg.admin ? 'A' : 'P'));"
    "var _cj = _cjg();"
    "fetch('/api/cjworld?w=' + (cfg.admin ? 'A' : 'P')"
    " + (_cj && _cj.tag === 'cjHELD' ? 'cjOK' : 'cjLOST'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
