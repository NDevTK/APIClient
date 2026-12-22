/* The accessor fork document: a branch over an unknown inside a getter that takes no arguments (ECMAScript §10.1.8.1
   OrdinaryGet step 7), and the same branch with no accessor as its control. Neither forks anew: both are decided
   inside the arms the boot branch made, so an arm missing from both never reached them.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ACCESSORFORK_H
#define ENGINE_HOST_FIXTURE_ACCESSORFORK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ACCESSORFORK[] =
    "<!doctype html><html>"
    "<body>"
    /* The branch forks here, so a later test of `cfg.admin` is decided inside the arm that holds it. */
    "<script>var cfg = { admin: state.admin }; if (cfg.admin) { cfg.arm = 'A'; } else { cfg.arm = 'P'; }</script>"
    "<script>"
    "var _gx = { get x(){ return cfg.admin ? 'gxADMIN' : 'gxPUBLIC'; } };"
    " fetch('/api/getfork?v=' + _gx.x);"
    " fetch('/api/getbase?v=' + (cfg.admin ? 'gbADMIN' : 'gbPUBLIC'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
