/* A loop over a list of unknown length (solver/concolic.c's affine facet and pred_set_ordinal): the entries of a
   split cookie, counted down as a bootstrap reads them and then counted up. Both counters are the length and a
   constant, so every test of either is a question about the length's interval: under the page's own bound of four the
   loops end, and the second walks exactly as far as the first. The last loop steps a value with no affine form, whose
   display names the count and not the history. One of test_forced.c's exploring documents (its TF_DOCS table); it ends
   with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_LOOPLEN_H
#define ENGINE_HOST_FIXTURE_LOOPLEN_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_LOOPLEN[] =
    "<!doctype html><html><body><script>"
    "var lle = document.cookie.split('; '), lld = 0, llu = 0;"
    "if (lle.length < 4) {"
    "  for (var lli = lle.length - 1; lli >= 0; lli--) lld++;"
    "  for (var llj = 0; llj < lle.length; llj++) llu++;"
    "  fetch('/api/looplen?s=' + lld + '.' + llu);"
    "}"
    "var llq = +location.hash.slice(1);"
    "for (var llk = 0; llk < 50; llk++) llq--;"
    "fetch('/api/loopstep?q=' + llq);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
