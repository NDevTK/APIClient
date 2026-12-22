/* The Selection.modify() document: Selection API §3 Selection interface's modify() by each direction and granularity from two
   places of a page's text, three times over, moving and extending; and from a range, in another case, of an empty selection and
   with an argument that is no keyword. Each statement's value is Chrome 159.0.8154.112's for this page's own bytes.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_SELECTIONMODIFY_H
#define ENGINE_HOST_FIXTURE_SELECTIONMODIFY_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_SELECTIONMODIFY[] =
    "<!doctype html><html><meta charset=utf-8><style>body{margin:0;font:16px/20px Arial}p{margin:0;width:150px}</style><body>"
    "<p id=a>One two. Three four five six seven. Eight nine</p><p id=b>Second one here. And two</p><p id=c>last</p>"
    "<script>addEventListener('load',function(){var s=getSelection(),A=document.getElementById('a').firstChild,"
    "B=document.getElementById('b').firstChild;"
    "function I(n){return n?(n.nodeType===3?'#'+n.parentNode.id:n.id||n.nodeName):'null'}"
    "function S(){return I(s.anchorNode)+s.anchorOffset+(s.isCollapsed?'':'-'+I(s.focusNode)+s.focusOffset+s.direction[0])}"
    "['character','word','sentence','line','paragraph','lineboundary','sentenceboundary','paragraphboundary','documentboundary']"
    ".forEach(function(g){['forward','backward'].forEach(function(d){var o=['move','extend'].map(function(l){"
    "return [[A,12],[B,3]].map(function(p){var t=[];s.collapse(p[0],p[1]);for(var i=0;i<3;i++){s.modify(l,d,g);t.push(S())}"
    "return t.join('.')}).join('_')}).join('!');fetch('/api/smod/'+g+'-'+d+'?v='+encodeURIComponent(o))})});"
    "var o=[];s.setBaseAndExtent(A,3,A,9);s.modify('move','forward','character');o.push(S());"
    "s.setBaseAndExtent(A,9,A,3);s.modify('extend','forward','character');o.push(S());"
    "s.setBaseAndExtent(A,3,A,9);s.modify('MOVE','Backward','Word');o.push(S());s.collapse(A,5);s.modify('move','left','character');"
    "o.push(S());s.modify('move','right','character');o.push(S());"
    "s.removeAllRanges();s.modify('move','forward','character');o.push(S());s.collapse(A,2);s.modify();s.modify('x','forward','word');"
    "s.modify('move');o.push(S()+'.'+Selection.prototype.modify.length);fetch('/api/smod/other?v='+encodeURIComponent(o.join('_')))})"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
