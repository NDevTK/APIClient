/* The script element `text` document: HTML §4.12.1 The script element's `text` IDL attribute, whose getter
   returns the element's child text content and whose setter performs string replace all (jQuery's globalEval
   shape: create a script, set `text`, append it). `run` is whether the set text ran on the append, `get` whether
   the getter answers the set text, `child` the getter over Text children around an element child (child text
   content, not descendant), and `kids` the child count and text after a set over three children. Chrome
   153.0.8010.12 (Playwright): `run=yes&get=same&child=ac&kids=1:z`. One of test_forced.c's exploring documents (its TF_DOCS
   table); it ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SCRIPTTEXT_H
#define ENGINE_HOST_FIXTURE_SCRIPTTEXT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SCRIPTTEXT[] =
    "<!doctype html><html><body>"
    "<script>var stx = 'no';"
    "var s = document.createElement('script'); s.text = \"stx = 'yes'\"; var stg = s.text;"
    "document.body.appendChild(s);"
    "var t = document.createElement('script'); t.type = 'text/plain';"
    "t.appendChild(document.createTextNode('a')); t.appendChild(document.createElement('b')).textContent = 'x';"
    "t.appendChild(document.createTextNode('c')); var stc = t.text;"
    "t.text = 'z'; var stk = t.childNodes.length + ':' + t.text;"
    "fetch('/api/scripttext?run=' + stx + '&get=' + (stg === \"stx = 'yes'\" ? 'same' : 'diff') + '&child=' + stc +"
    " '&kids=' + stk);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
