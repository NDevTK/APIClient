/* The counterscope document (css-counter-styles-3 §2.2 "Generating a Counter String", css-lists-3 §4 "Automatic
   Numbering With Counters"): the widths of inline-blocks whose ::before is a counter's text, for counters set, reset
   and incremented by elements, by a display:none and a display:contents element, by ::before and ::after and through
   nested resets, and HTML's list-item counter of `ol`, `ul` and `li`, each value written as symbols(symbolic "x") so
   its width counts it. An item after `li value=10` or of a reversed `ol` with no `start` is in the page and not
   measured (class `qx`): Chrome 155 read those differently from one load to the next. Each value is Chrome
   159.0.8154.112's for this page's own bytes.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_COUNTERSCOPE_H
#define ENGINE_HOST_FIXTURE_COUNTERSCOPE_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_COUNTERSCOPE[] =
    "<!doctype html><html><meta charset=utf-8><style>body { margin: 0; font: 16px/20px sans-serif } .q { display:"
    " inline-block } .x::before { content: \"[\" counter(c, symbols(symbolic \"x\")) \"]\" } .xs::before { content: \"[\""
    " counters(c, \"-\", symbols(symbolic \"x\")) \"]\" } .r { counter-reset: c } .i { counter-increment: c } .s5 { cou"
    "nter-set: c 5 } .n { display: none } .dc { display: contents } .vh { visibility: hidden } .bi::before { cont"
    "ent: \"[\" counter(c, symbols(symbolic \"x\")) \"]\"; counter-increment: c 3 } .ai::after { content: \"[\" counter(c"
    ", symbols(symbolic \"x\")) \"]\"; counter-increment: c 4 } .cr::before { content: \"[\" counter(c, symbols(symboli"
    "c \"x\")) \"]\"; counter-reset: c 7 } .nb::before { content: none; counter-increment: c 9 } .l::before { content"
    ": \"[\" counter(list-item, symbols(symbolic \"x\")) \"]\" } .ls::before { content: \"[\" counters(list-item, \".\", sy"
    "mbols(symbolic \"x\")) \"]\" }</style><body><div class=r><span class=\"q i x\"></span><span class=\"q i x\"></span><"
    "span class=\"n i\"></span><span class=\"q i x\"></span></div><div class=r><div class=\"dc i\"><span class=\"q x\"></"
    "span></div><span class=\"q i x\"></span></div><div class=r><span class=\"vh i\"></span><span class=\"q x\"></span>"
    "</div><div class=r><span class=\"q i xs\"></span><div class=r><span class=\"q i xs\"></span><span class=\"q i xs\""
    "></span></div><span class=\"q i xs\"></span></div><div class=r><span class=\"q i x\"></span><span class=\"q s5 x\""
    "></span><span class=\"q i x\"></span></div><div class=r><span class=\"q bi\"></span><span class=\"q x\"></span><sp"
    "an class=\"q ai\"></span><span class=\"q x\"></span></div><div class=r><span class=\"q cr\"></span><span class=\"q "
    "x\"></span></div><div><span class=\"q x\"></span><span class=\"q i x\"></span></div><div class=r><span class=\"q n"
    "b\">v</span><span class=\"q x\"></span></div><ol><li><span class=\"q l\"></span>a<li><span class=\"q l\"></span>b<l"
    "i value=10><span class=\"qx l\"></span>c<li><span class=\"qx l\"></span>d</ol><ol start=5 reversed><li><span cla"
    "ss=\"q l\"></span>e<li><span class=\"q l\"></span>f</ol><ol reversed><li><span class=\"qx l\"></span>g<li><span cl"
    "ass=\"qx l\"></span>g2</ol><ol><li><span class=\"q ls\"></span>h<ol><li><span class=\"q ls\"></span>i<li><span cla"
    "ss=\"q ls\"></span>j</ol><li><span class=\"q ls\"></span>k</ol><ul><li><span class=\"q l\"></span>l<li><span class"
    "=\"q l\"></span>m</ul><ol start=-2><li><span class=\"q l\"></span>n<li><span class=\"q l\"></span>o<li style=\"disp"
    "lay:block\"><span class=\"q l\"></span>p<li><span class=\"q l\"></span>r</ol><ol><li style=\"counter-increment: li"
    "st-item 5\"><span class=\"q l\"></span>s<li style=\"counter-increment: none\"><span class=\"q l\"></span>t</ol><div"
    "><div style=\"display:list-item\"><span class=\"q l\"></span>u</div></div><script>function W(a){return [].map.ca"
    "ll(a,function(e){return Math.round(e.getBoundingClientRect().width*2)/2}).join('_')}fetch('/api/ctr/scope?v="
    "'+W(document.querySelectorAll('.q')))</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
