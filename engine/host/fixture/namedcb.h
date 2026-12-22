/* A script whose address names the function its reply hands data to (solver/named_callback.h), beside a library told whom
   to call and a script whose address names no function. */
#ifndef ENGINE_HOST_FIXTURE_NAMEDCB_H
#define ENGINE_HOST_FIXTURE_NAMEDCB_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_NAMEDCB[] =
    "<!doctype html><html><head></head><body>\n"
    "<script>var ncN = 0; function ncTake(v) { ncN += v.n; } var ncIn = { go: function (v) { ncN += v[0]; } };\n"
    "function ncReady(v) { ncN += v; }</script>\n"
    "<script src='/nc/rows?of=7&cb=ncTake'></script><script src='/nc/more?cb=ncIn.go'></script>\n"
    "<script src='/nc/lib?onload=ncReady'></script><script src='/nc/plain?v=ncMissing'></script>\n"
    "<script>fetch('/nc/sum/' + ncN);</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
