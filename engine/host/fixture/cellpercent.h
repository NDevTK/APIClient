/* Percentage heights in table cells (`cellpercent`), css-tables-3 §3.10: a cell's and a row's of the table's height, and those of
 * a cell's content, which are of the cell's once its row is sized where the cell or its table has a height, and `auto` before.
 * A row is each box's top and height; Chrome 159.0.8154.112's.
 * One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c defines
 * before including it. */
#ifndef ENGINE_HOST_FIXTURE_CELLPERCENT_H
#define ENGINE_HOST_FIXTURE_CELLPERCENT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_CELLPERCENT[] =
    "<!doctype html><html><head><style>body{margin:0;font:10px/10px \"DejaVu Sans Mono\"}body>div{position:relative;width:3"
    "00px}table{border-spacing:0}td{padding:0}i,u{display:block}</style></head><body>"
    "<script>"
    "[['px','<table><tr><td style=\"height:50px\"><u style=\"height:50%\">a</u></table>'],['px-stretched','<table><tr><td s"
    "tyle=\"height:50px\"><u style=\"height:50%\">a</u><td><i style=\"height:100px\"></i></table>'],['px-over','<table><tr>"
    "<td style=\"height:20px\"><u style=\"height:50%\">a</u><i style=\"height:40px\"></i></table>'],['auto-td-tab200','<tab"
    "le style=\"height:200px\"><tr><td><u style=\"height:50%\">a</u></table>'],['auto-td-tab200-tall-child','<table style="
    "\"height:200px\"><tr><td><u style=\"height:100%\"><i style=\"height:300px\"></i></u></table>'],['tr-px','<table><tr st"
    "yle=\"height:60px\"><td><u style=\"height:50%\">a</u></table>'],['pct-tab200','<table style=\"height:200px\"><tr><td s"
    "tyle=\"height:50%\"><u style=\"height:50%\">a</u><tr><td>b</table>'],['pct-auto','<table><tr><td style=\"height:50%\">"
    "<u style=\"height:50%\">a</u></table>'],['pct-auto-stretched','<table><tr><td style=\"height:50%\"><u style=\"height:5"
    "0%\">a</u><td style=\"height:80px\"></table>'],['pct-tab-min','<table style=\"min-height:200px\"><tr><td style=\"heigh"
    "t:50%\"><u style=\"height:50%\">a</u><tr><td>b</table>'],['auto-tab-min','<table style=\"min-height:200px\"><tr><td><u"
    " style=\"height:50%\">a</u></table>'],['pct-over','<table style=\"height:200px\"><tr><td style=\"height:10%\"><u style"
    "=\"height:50%\">a</u><i style=\"height:40px\"></i><tr><td>b</table>'],['px-padded','<table><tr><td style=\"height:50px"
    ";padding:5px\"><u style=\"height:50%\">a</u></table>'],['px-borderbox','<table><tr><td style=\"height:50px;padding:5px"
    ";box-sizing:border-box\"><u style=\"height:50%\">a</u></table>'],['scroller','<table><tr><td style=\"height:50px\"><u "
    "style=\"height:100%;overflow:auto\"><i style=\"height:90px\"></i></u></table>'],['scroller-auto','<table style=\"heigh"
    "t:100px\"><tr><td><u style=\"height:100%;overflow:auto\"><i style=\"height:190px\"></i></u></table>'],['nested','<tabl"
    "e style=\"height:200px\"><tr><td><u style=\"height:100%\"><u style=\"height:50%\">a</u></u></table>'],['img','<table s"
    "tyle=\"height:200px\"><tr><td><canvas width=10 height=10 style=\"height:50%\"></canvas></table>'],['tab-in-td','<table"
    " style=\"height:200px\"><tr><td><table style=\"height:50%\"><tr><td>a</table></table>'],['tab-pct-of-auto','<div><tabl"
    "e style=\"height:50%\"><tr><td style=\"height:50%\"><u style=\"height:50%\">a</u></table></div>'],['rowspan','<table s"
    "tyle=\"height:200px\"><tr><td rowspan=2 style=\"height:50%\"><u style=\"height:50%\">a</u><td>b<tr><td>c</table>'],['m"
    "in-pct-in-td','<table style=\"height:200px\"><tr><td><u style=\"min-height:50%\">a</u></table>'],['anon-cell','<div st"
    "yle=\"display:table;height:200px\"><u style=\"display:table-cell\"><u style=\"height:50%\">a</u></u></div>'],['pct-cel"
    "l-css','<div style=\"display:table;height:100px\"><u style=\"display:table-cell;height:100%\"><u style=\"height:100%\""
    ">a</u></u></div>'],['scr-auto-auto','<table><tr><td><u style=\"height:100%;overflow:auto\"><i style=\"height:90px\"></"
    "i></u></table>'],['scr-tr-px','<table><tr style=\"height:50px\"><td><u style=\"height:100%;overflow:auto\"><i style=\""
    "height:90px\"></i></u></table>'],['scr-hidden-px','<table><tr><td style=\"height:50px\"><u style=\"height:100%;overflo"
    "w:hidden\"><i style=\"height:90px\"></i></u></table>'],['scr-nested-px','<table><tr><td style=\"height:50px\"><u style"
    "=\"height:100%\"><u style=\"height:100%;overflow:auto\"><i style=\"height:90px\"></i></u></u></table>'],['scr-minh-px'"
    ",'<table><tr><td style=\"height:50px\"><u style=\"height:100%;overflow:auto;min-height:70px\"><i style=\"height:90px\""
    "></i></u></table>'],['scr-pad-px','<table><tr><td style=\"height:20px\"><u style=\"height:100%;overflow:auto;padding:1"
    "5px;border:1px solid\"><i style=\"height:90px\"></i></u></table>'],['scr-calc-px','<table><tr><td style=\"height:50px"
    "\"><u style=\"height:calc(50% + 3px);overflow:auto\"><i style=\"height:90px\"></i></u></table>'],['scr-autoheight','<t"
    "able><tr><td style=\"height:50px\"><u style=\"overflow:auto\"><i style=\"height:90px\"></i></u></table>'],['canvas-px'"
    ",'<table><tr><td style=\"height:50px\"><canvas width=90 height=90 style=\"height:100%;display:block\"></canvas></table"
    ">'],['canvas-px-inline','<table><tr><td style=\"height:50px\"><canvas width=90 height=90 style=\"height:100%\"></canva"
    "s></table>'],['canvas-auto','<table><tr><td><canvas width=90 height=90 style=\"height:100%;display:block\"></canvas></"
    "table>'],['canvas-tab','<table style=\"height:50px\"><tr><td><canvas width=90 height=90 style=\"height:100%;display:bl"
    "ock\"></canvas></table>'],['canvas-maxh','<table style=\"height:50px\"><tr><td><canvas width=90 height=90 style=\"max-"
    "height:100%;display:block\"></canvas></table>'],['table-in-px','<table><tr><td style=\"height:50px\"><table style=\"he"
    "ight:100%\"><tr><td><i style=\"height:90px\"></i></table></table>'],['flex-in-px','<table><tr><td style=\"height:50px"
    "\"><u style=\"height:100%;display:flex\"><i style=\"height:90px\"></i></u></table>'],['grid-auto-in-tab','<table style"
    "=\"height:200px\"><tr><td><u style=\"height:100%;display:flex;align-items:center\"><u>a</u></u></table>'],['inline-blo"
    "ck','<table style=\"height:200px\"><tr><td><u style=\"height:50%;display:inline-block\">a</u></table>'],['textarea','<"
    "table style=\"height:100px\"><tr><td><textarea style=\"height:100%;box-sizing:border-box;display:block;margin:0\"></te"
    "xtarea></table>'],['two-cells','<table style=\"height:100px\"><tr><td><u style=\"height:100%\">a</u><td><i style=\"hei"
    "ght:120px\"></i></table>'],['maxh-child','<table style=\"height:100px\"><tr><td><u style=\"max-height:50%\"><i style="
    "\"height:80px\"></i></u></table>'],['div-tab-flex','<div style=\"display:flex;height:100px\"><table><tr><td><u style="
    "\"height:100%\">a</u></table></div>'],['collapse','<table style=\"height:100px;border-collapse:collapse\" border=2><tr"
    "><td><u style=\"height:100%\">a</u></table>']].forEach(function(c){var d=document.createElement('div');d.innerHTML=c[1"
    "];document.body.appendChild(d);var t=d.getBoundingClientRect().top;fetch('/api/cellpct/'+c[0]+'?v='+encodeURIComponent"
    "([].map.call(d.querySelectorAll('table,div,tr,td,u,i,canvas,textarea'),function(e){var r=e.getBoundingClientRect();ret"
    "urn r.top-t+'+'+r.height}).join(' ')));d.remove()});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
