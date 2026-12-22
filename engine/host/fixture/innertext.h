/* The innerText document: HTML §3.2.7 "The innerText and outerText properties", read over a table, blocks, a
   collapsed run across two inline boxes, a hidden block and a `display: none` one, a preformatted block and a
   `select`; then the setters' `br` elements and outerText's merged text; then a fork on the fragment, each arm
   setting an element's innerText to a string of its own and reading it back, and an unknown assigned as text and
   read back. Chrome for Testing 159.0.8154.112 gives every known value expected.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_INNERTEXT_H
#define ENGINE_HOST_FIXTURE_INNERTEXT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_INNERTEXT[] =
    "<!doctype html><html><head><style>#itB::before{content:'x '}</style></head><body>"
    "<div id=itA> <p>one</p>\n<p>two <b> three</b></p><span style='display:none'>no</span>"
    "<table><tr><td>a<td>b<tr><td>c<td>d</table><i style='visibility:hidden'>hid</i>"
    "<pre>p  q\nr</pre><select><option> s  t<option>u</select></div>"
    "<div id=itB>  before  after </div>"
    "<div id=itC style='display:none'>raw  text</div>"
    "<div id=itD></div><div id=itE>l<b id=itF>m</b>n</div><div id=itG></div><div id=itH></div>"
    "<script>"
    "function $(i){return document.getElementById(i);}"
    "function put(u,v){fetch(u+'?v='+encodeURIComponent(v));}"
    "put('/api/itA',$('itA').innerText);"
    "put('/api/itB',$('itB').innerText);"
    "put('/api/itC',$('itC').innerText);"
    "$('itD').innerText='1\\r\\n2\\n\\n3';put('/api/itD',$('itD').innerHTML);"
    "$('itF').outerText='-';put('/api/itF',$('itE').childNodes.length+$('itE').innerHTML);"
    "if(location.hash.length>4)$('itG').innerText='long';else $('itG').innerText='short';"
    "put('/api/itG/'+$('itG').innerText.length,$('itG').innerText);"
    "$('itH').innerText=location.hash;fetch('/api/itH/'+$('itH').innerText);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
