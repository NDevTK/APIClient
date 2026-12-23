/* The anonymous table cell document: where Chrome 159.0.8154.112 puts every element of a table, row group or row that holds boxes
   that are no part of it (CSS 2.1 §17.2.1 "Anonymous table objects").
   - `table`: block-level boxes, a caption, a percentage width, inline boxes and a ::before directly in a table, under both border
     models.
   - `rows`: the same in a row and a row group, beside cells, with an inline box broken around a block-level one.
   - `flow`: floats, absolutely positioned boxes, `display: contents`, a misparented row and an inner table in the cell.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_TABLEANON_H
#define ENGINE_HOST_FIXTURE_TABLEANON_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TABLEANON[] =
    "<!doctype html><html><head><style>*{margin:0;padding:0}#r{width:400px;position:relative;font:16px/20px monospace}i,b,u{display:inline-block;width:30px;height:10px;vertica"
    "l-align:top}.t{display:table}.r{display:table-row}.g{display:table-row-group}.c{display:table-cell}.k{display:block;width:60px;height:20px}.f{float:left;width:20px;height"
    ":50px}.p{width:50%;height:15px}.a{position:absolute;width:5px;height:5px}.x{border-collapse:collapse}.q{display:table-caption;caption-side:bottom;height:12px}.w{width:200"
    "px}.e::before{content:'';display:block;height:7px;width:44px}.m{margin:10px 5px}.s{border-spacing:4px;border:3px solid}.n{display:inline}.o{display:contents}</style></hea"
    "d><body><div id=r></div><script>var D=document,r=D.getElementById('r'),o=[];function A(h){r.innerHTML=h;var z=r.getBoundingClientRect();o.push([].map.call(r.querySelector"
    "All('*'),function(e){var q=e.getBoundingClientRect();return[q.x-z.x,q.y-z.y,q.width,q.height].map(Math.round).join('-')}).join('_')+'_'+z.height)}function F(n){fetch('/ap"
    "i/tanon/'+n+'?v='+o.join('.'));o=[]}A('<div class=\"t\"><div class=\"k\"></div><div class=\"k m\"></div></div>');A('<div class=\"t x\"><div class=\"k\"></div><div class=\"q\"><i></i>"
    "</div></div>');A('<div class=\"t s\"><div class=\"k\"></div><i></i><div class=\"k\"></div></div>');A('<div class=\"t w\"><div class=\"p\"></div><div class=\"k m\"></div></div>');A('<"
    "div class=\"t\"><div class=\"k\"></div><div class=\"c\"><div class=\"k\"></div></div><div class=\"k\"></div><div class=\"k\"></div></div>');A('<div class=\"t e\"></div>');A('<div class"
    "=\"t w\"><i></i> <b></b><div class=\"p\"></div></div>');F('table');A('<div class=\"t\"><div class=\"r\"><div class=\"k\"></div><div class=\"c\"><div class=\"k\"></div></div><div class="
    "\"p m\"></div><div class=\"k\"></div></div></div>');A('<div class=\"t w\"><div class=\"g\"><div class=\"k\"></div><div class=\"p\"></div><div class=\"r\"><div class=\"c\"><div class=\"k\">"
    "</div></div></div><div class=\"k\"></div></div></div>');A('<div class=\"t w x\"><div class=\"r\"><div class=\"p\"></div><div class=\"c\"><div class=\"k\"></div></div></div></div>');A"
    "('<div class=\"t\"><div class=\"r e\"><div class=\"c\"><div class=\"k\"></div></div></div></div>');A('<div class=\"t\"><div class=\"r\"><span class=n><i></i><div class=\"k\"></div><b><"
    "/b></span><div class=\"c\"><div class=\"k\"></div></div></div></div>');F('rows');A('<div class=\"t w\"><div class=\"f\"></div><i></i><b></b><div class=\"p\"></div></div>');A('<div "
    "class=\"t w\"><div class=\"r\"><div class=\"f\"></div><div class=\"k\"></div><div class=\"c\"><div class=\"k\"></div></div></div></div>');A('<div class=\"t w\"><div class=\"k\"></div><u "
    "class=a></u><div class=\"k\"></div></div>');A('<div class=\"t w\"><i></i><u class=a></u></div>');A('<div class=\"t\"><div class=\"r\"><div class=\"o\"><div class=\"k\"></div><i></i><"
    "/div><div class=\"c\"><div class=\"k\"></div></div></div></div>');A('<div class=\"t\"><div class=\"r\"><div class=\"k\"></div><div class=\"r\"><div class=\"c\"><div class=\"k\"></div></d"
    "iv></div><div class=\"k\"></div></div></div>');A('<div class=\"t w\"><div class=\"t\"><div class=\"k\"></div></div><div class=\"p\"></div></div>');A('<div class=\"r\"><div class=\"k\">"
    "</div></div>');A('<div class=\"g\"><div class=\"p\"></div><div class=\"k\"></div></div>');F('flow');</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
