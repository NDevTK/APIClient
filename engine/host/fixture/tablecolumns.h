/* The table columns document: the widths Chrome 159.0.8154.112 gives the cells of automatic tables (css-tables-3 §3.8 and §3.9).
   - `widths`, `declared`: columns of percentages, lengths, keywords, minima and maxima, in tables of no width and of one, with and
     without border spacing.
   - `spans`: cells that span columns, columns and column groups that declare a width.
   - `nested`: a table with a percentage column inside an inline-block and inside a cell.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_TABLECOLUMNS_H
#define ENGINE_HOST_FIXTURE_TABLECOLUMNS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TABLECOLUMNS[] =
    "<!doctype html><html><head><style>table{border-spacing:0;border-collapse:separate;box-sizing:content-box}td{padding:0;border:0}i{display:inline-block;height:5px}#r{width:"
    "600px;font:16px/20px monospace}</style></head><body><div id=r></div><script>var D=document,r=D.getElementById('r'),o=[];function T(s,w,c){r.innerHTML='<table style=\"'+s+'"
    "\">'+(c||'')+w.map(function(x){return'<tr>'+x.map(function(c){return'<td '+(c[2]||'')+' style=\"'+(c[0]||'')+'\">'+(c[1]?[].concat(c[1]).map(function(q){return'<i style=\"wid"
    "th:'+q+'px\"></i>'}).join(' '):'')+'</td>'}).join('')+'</tr>'}).join('')+'</table>';var t=r.firstChild;o.push([].map.call(t.rows,function(x){return[].map.call(x.cells,func"
    "tion(c){return Math.round(c.getBoundingClientRect().width)}).join('-')}).join('_'))}T('',[[['width:50%',40],['',30]]]);T('width:400px',[[['width:50%',40],['',30]]]);T('',"
    "[[['width:1%',40],['width:100%',30]]]);T('',[[['',40],['width:100%',30]]]);T('width:400px',[[['width:1%',40],['width:100%',30]]]);T('width:400px',[[['width:50%;padding:0 "
    "20px',40],['',30]]]);T('width:400px',[[['width:50%;padding:0 20px;box-sizing:border-box',40],['',30]]]);T('',[[['width:50%;padding:0 20px',40],['',30]]]);T('width:500px',"
    "[[['width:20%',[40,50]],['width:100px',30],['',[20,60]]]]);T('width:150px',[[['width:80%',[40,50]],['width:100px',30],['',[20,60]]]]);T('width:500px',[[['width:80%',40],["
    "'width:80%',30],['',20]]]);T('width:500px',[[['width:20%',40],['width:20%',30]]]);T('width:500px',[[['width:40px',4],['width:60px',30]]]);T('width:500px',[[['width:40px',"
    "4],['',30],['',60]]]);T('width:500px',[[['',[4,40]],['',30],['',[60,10]]]]);T('width:120px',[[['',[4,40]],['',30],['',[60,10]]]]);T('width:300px',[[['',0],['',0]]]);T('',"
    "[[['',40],['',20]],[['',100,'colspan=2']]]);T('',[[['width:40px',40],['',20]],[['',100,'colspan=2']]]);T('width:400px',[[['',40],['',20],['',10]],[['width:60%',100,'colsp"
    "an=2'],['',10]]]);fetch('/api/tcol/widths?v='+o.join('.'));o=[];T('',[[['width:40px',40],['width:20px',20]],[['',100,'colspan=2']]]);T('',[[['width:40px',40],['width:20px"
    "',20]],[['width:200px',100,'colspan=2']]]);T('width:50px',[[['',[40,20]],['',[20,60]]],[['',[100,30],'colspan=2']]]);T('width:400px',[[['',40],['',20]]],'<col style=\"widt"
    "h:30%\"><col>');T('',[[['',40],['',20]]],'<col style=\"width:30%\"><col>');T('width:400px',[[['width:calc(50% - 10px)',40],['',20]]]);T('width:400px',[[['width:min-content',"
    "[40,30]],['width:max-content',[20,50]],['width:fit-content',[20,50]]]]);T('',[[['width:min-content',[40,30]],['width:max-content',[20,50]],['',5]]]);T('width:400px',[[['m"
    "ax-width:50px',[40,30]],['min-width:100px',20],['',5]]]);T('',[[['max-width:50px',[40,30]],['min-width:100px',20],['',5]]]);T('width:200px',[[['max-width:0',[40,300]],[''"
    ",50]]]);T('width:400px;border-spacing:10px',[[['width:50%',40],['',30]]]);T('border-spacing:10px',[[['width:50%',40],['',30]]]);T('',[[['width:50%;white-space:nowrap',[40"
    "0,300]],['',[300,200]]]]);T('float:left',[[['width:50%',40],['',30]]]);T('float:left',[[['width:1%',40],['',30]]]);T('',[[['',10],['',20]]],'<col style=\"width:100px\"><col"
    ">');T('width:60px',[[['',10],['',20]]],'<col style=\"width:100px\"><col>');T('',[[['width:50px',10],['',20]]],'<col style=\"width:100px\"><col>');fetch('/api/tcol/declared?v="
    "'+o.join('.'));o=[];T('',[[['width:150px',10],['',20]]],'<col style=\"width:100px\"><col>');T('width:40px',[[['',10],['',20]]],'<col style=\"min-width:100px\"><col>');T('',[["
    "['',10],['',20],['',5]]],'<colgroup span=2 style=\"width:100px\"></colgroup>');T('',[[['',10],['',20],['',5]]],'<colgroup style=\"width:100px\"><col><col style=\"width:30px\"><"
    "/colgroup>');T('width:400px',[[['',10],['',20],['',5]]],'<colgroup span=2 style=\"width:30%\"></colgroup>');T('',[[['width:50px',10]],[['',100]],[['width:70px',10]]]);T('wi"
    "dth:400px',[[['width:10%',10],['',5]],[['width:30%',10]],[['width:70px',10]]]);T('width:60px',[[['width:100px',10],['',20]]]);T('',[[['width:20px',[10,60]],['',20]]]);T('"
    "border-spacing:10px',[[['',10],['',20],['',5]],[['',100,'colspan=2'],['',5]]]);T('width:300px;border-spacing:10px',[[['width:20px',10],['',20],['',5]],[['width:150px',100"
    ",'colspan=2'],['',5]]]);T('width:300px',[[['',10,'colspan=3'],['',5]],[['',20],['',5]]]);T('width:400px',[[['width:20%',10],['',20],['',5]],[['width:60%',100,'colspan=3']"
    "]]);T('',[[['',[10,10]],['',[20,40]],['width:30px',5]],[['',[200,100],'colspan=3']]]);T('width:100px',[[['width:50%;min-width:80px',10],['',20]]]);T('',[[['width:0',30],["
    "'',20]]]);T('width:300px',[[['',0],['',20]]]);T('width:300px',[[['width:0px',0],['',20],['width:0%',10]]]);fetch('/api/tcol/spans?v='+o.join('.'));o=[];function N(h){r.in"
    "nerHTML=h;o.push(D.getElementById('q').getBoundingClientRect().width)}N('<div style=\"display:inline-block\"><table id=q><tr><td style=\"width:50%\"><i style=\"width:40px\"></i"
    "><td><i style=\"width:30px\"></i></table></div>');N('<table><tr><td><table id=q><tr><td style=\"width:50%\"><i style=\"width:40px\"></i><td><i style=\"width:30px\"></i></table></"
    "table>');N('<table><tr><td><table id=q style=\"width:100%\"><tr><td style=\"width:50%\"><i style=\"width:40px\"></i><td><i style=\"width:30px\"></i></table></table>');fetch('/api"
    "/tcol/nested?v='+o.join('.'))</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
