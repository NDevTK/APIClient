/* The FormData value document: XHR §4's two `append` and two `set` entries resolved by Web IDL §3.6 — a callable
   and an object with its own toString take the USVString entry (their ToString runs page code on the
   trampoline), a third argument leaves only the Blob entry (a String there is a TypeError), and a Blob with a
   filename becomes a File. One of test_forced.c's exploring documents (its TF_DOCS table). It ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FDVALUE_H
#define ENGINE_HOST_FIXTURE_FDVALUE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FDVALUE[] =
    "<!doctype html><html><body>"
    "<script>"
    "var fd = new FormData(), r = [], f;"
    "function named() { return 1; }"
    "fd.append('fn', named);"
    "r.push(fd.get('fn') === named.toString() ? 1 : 0);"
    "try { fd.append('x', 'y', 'z'); r.push(0); } catch (e) { r.push(e instanceof TypeError ? 1 : 0); }"
    "fd.append('b', new Blob(['hi']), 'n.txt');"
    "f = fd.get('b');"
    "r.push(f instanceof File && f.name === 'n.txt' ? 1 : 0);"
    "fd.set('o', { toString: function () { return 'ts'; } });"
    "r.push(fd.get('o') === 'ts' ? 1 : 0);"
    "fetch('/api/fdvalue?r=' + r.join(''));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
