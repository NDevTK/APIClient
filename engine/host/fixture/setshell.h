/* The Set shell document (`setshell`): a walk of a shared Set rests on a member its own path added, in a world that forks there. A
   switch takes the member out and leaves the walk its empty shell, and puts the member back behind it, under the ordinal both have
   (engine/qjs/quickjs-builtin-map.inc.h). Each world's walk visits every member once, in order. One of test_forced.c's exploring
   documents (its TF_DOCS table).
   It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SETSHELL_H
#define ENGINE_HOST_FIXTURE_SETSHELL_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SETSHELL[] =
    "<!doctype html><html><body><script>"
    "const s=new Set(['a']);\n"
    "async function walk(v){s.add('b');s.add('c');let t='';\n"
    "for(const x of s){t+=x;if(x==='b'){if(v==='1')t+='1';await 0;s.add('d')}}\n"
    "fetch('/api/setshell'+(v==='1'?'one':'')+'?t='+t+'&n='+s.size)}\n"
    "setTimeout(()=>walk(new URLSearchParams(location.search).get('q')),0)"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
