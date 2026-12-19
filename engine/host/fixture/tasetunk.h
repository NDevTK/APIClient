/* The typed-array unknown-value document: ECMAScript §10.4.5.18 TypedArraySetElement ( obj, index, value ) of an
   unknown, reached from C. %TypedArray%.prototype.set over an array-like (§23.2.3.26.1 step 8.d) and
   %TypedArray%.prototype.with (§23.2.3.36 step 10.d) each store an unknown number derived from location.search,
   and so does DataView.prototype.setFloat64 (§25.3.1.6 SetViewValue step 15); each reads the value back and
   branches on it. The store keeps the unknown under a span, so the read answers it and the branch forks;
   coercing it would decide one arm or abort. A DataView getter's isLittleEndian that is unknown forks
   §25.3.1.5 GetViewValue step 4's ToBoolean, so the two bytes read as 258 in one world and 513 in the other. One of test_forced.c's exploring documents (its
   TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_TASETUNK_H
#define ENGINE_HOST_FIXTURE_TASETUNK_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TASETUNK[] =
    "<!doctype html><html><body>"
    "<script>"
    "var tuU = Math.pow(location.search.length, 2);"
    "var tuF = new Float32Array(2); tuF.set([tuU, 1]);"
    "fetch('/api/tu-set?v=' + (tuF[0] > 4 ? 'big' : 'small'));"
    "var tuW = new Float64Array(2).with(1, tuU);"
    "fetch('/api/tu-with?v=' + (tuW[1] > 4 ? 'big' : 'small'));"
    "var tuD = new DataView(new ArrayBuffer(8)); tuD.setFloat64(0, tuU);"
    "fetch('/api/tu-dv?v=' + (tuD.getFloat64(0) > 4 ? 'big' : 'small'));"
    "var tuE = new DataView(new ArrayBuffer(2)); tuE.setUint16(0, 258);"
    "fetch('/api/tu-dvle?v=' + tuE.getUint16(0, location.search.length));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
