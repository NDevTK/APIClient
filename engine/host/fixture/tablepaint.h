/* The table painting document: CSS 2.1 §17.5.1 "Table layers and transparency" and §17.6's two border models. `marks` is pixels of
   the page's own last frame (`paintedFramePixel`) as Chrome 159.0.8154.112 paints this page's bytes: the backgrounds of columns,
   column groups, row groups and rows over the cells that originate in them, a table's and its cells' own borders, and collapsed
   borders: which border wins an edge and a joint, a spanning cell, a caption and a right to left table. Four bits of each
   component, 0f0 the page's canvas.
   One of test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which
   test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_TABLEPAINT_H
#define ENGINE_HOST_FIXTURE_TABLEPAINT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TABLEPAINT[] =
    "<!doctype html><html><head><style>"
    "html{background:#0f0}body{margin:0;font:20px/20px Arial}.r{position:absolute;width:200px;height:72px;overflow:clip}table{b"
    "order-spacing:0}td{padding:0}.c{border-collapse:collapse}i{display:block;width:20px;height:20px}#q td{border:2px solid red"
    "}"
    "</style></head><body>"
    "<div class=r style=\"left:0px;top:0px\"><table style=\"border:4px solid blue;border-spacing:4px;background:white\"><tr><td><i>"
    "</i><td><i></i></table></div><div class=r style=\"left:200px;top:0px\"><table ><tr><td style=\"border:4px solid red\"><i></i><"
    "td style=\"border:4px solid blue\"><i></i></table></div><div class=r style=\"left:400px;top:0px\"><table style=\"border-spacing"
    ":4px;background:white\"><tr style=\"background:red\"><td><i></i><td><i></i><tr><td><i></i></table></div><div class=r style=\"l"
    "eft:600px;top:0px\"><table ><col style=\"background:blue\"><col style=\"background:red\"><tr><td><i></i><td><i></i><tr><td cols"
    "pan=2><i></i></table></div><div class=r style=\"left:800px;top:0px\"><table ><colgroup style=\"background:blue\"><col><col sty"
    "le=\"background:red\"></colgroup><tbody style=\"background:yellow\"><tr><td><i></i><td><i></i><tbody><tr><td><i></i><td><i></i"
    "></table></div><div class=r style=\"left:1000px;top:0px\"><table ><tr style=\"background:red\"><td rowspan=2><i></i><td><i></i"
    "><tr style=\"background:blue\"><td><i></i></table></div><div class=r style=\"left:0px;top:76px\"><table class=c border=4 style"
    "=\"border:4px solid blue\"><tr><td><i></i><td><i></i><tr><td><i></i><td><i></i></table></div><div class=r style=\"left:200px;"
    "top:76px\"><table class=c id=q><tr><td><i></i><td><i></i><tr><td><i></i><td><i></i></table></div><div class=r style=\"left:4"
    "00px;top:76px\"><table class=c><tr><td style=\"border:4px solid blue\"><i></i><td style=\"border:8px solid red\"><i></i></table"
    "></div><div class=r style=\"left:600px;top:76px\"><table class=c><tr><td style=\"border:4px solid blue\"><i></i><td style=\"bor"
    "der:4px solid red\"><i></i></table></div><div class=r style=\"left:800px;top:76px\"><table class=c dir=rtl><tr><td style=\"bor"
    "der:4px solid blue\"><i></i><td style=\"border:4px solid red\"><i></i></table></div><div class=r style=\"left:1000px;top:76px\""
    "><table class=c><tr><td style=\"border:4px solid blue\"><i></i><td style=\"border:4px hidden\"><i></i></table></div><div class"
    "=r style=\"left:0px;top:152px\"><table class=c><tr><td colspan=2 style=\"border:2px solid red\"><i></i><tr><td style=\"border:2"
    "px solid blue\"><i></i><td><i></i></table></div><div class=r style=\"left:200px;top:152px\"><table class=c><tr style=\"border-"
    "bottom:4px solid red\"><td><i></i><td><i></i><tr><td><i></i><td><i></i></table></div><div class=r style=\"left:400px;top:152"
    "px\"><table style=\"border:4px solid blue;background:red\"><caption style=\"height:20px\"></caption><tr><td><i></i></table></di"
    "v><div class=r style=\"left:600px;top:152px\"><table class=c><tr><td style=\"border:3px double red\"><i></i></table></div><div"
    " class=r style=\"left:800px;top:152px\"><div style=\"display:table-cell;border:4px solid red;background:blue\"><i></i></div></"
    "div><div class=r style=\"left:1000px;top:152px\"><div style=\"display:table\"><div style=\"display:table-row;background:blue\"><"
    "div style=\"display:table-cell\"><i></i></div></div></div></div>"
    "<script>"
    "var P=[[[1,1],[6,6],[30,30],[60,2]],[[202,2],[214,14],[226,10],[230,10]],[[410,10],[402,2],[426,10],[440,10],[410,40]],[[6"
    "10,10],[630,10],[630,30]],[[810,10],[810,30],[830,30]],[[1010,30],[1030,30],[1030,10]],[[1,77],[26,86],[12,88],[3,106]],[["
    "201,86],[202,78],[212,86],[223,86],[224,86],[225,86],[212,100],[246,100]],[[401,88],[422,88],[429,88],[412,79],[440,79]],["
    "[625,88],[640,77],[624,77],[648,88]],[[825,88],[840,77],[801,88],[848,88]],[[1001,88],[1025,88],[1040,77],[1012,77]],[[23,"
    "164],[12,175],[24,186],[1,186]],[[210,172],[210,162],[230,173],[210,186]],[[402,162],[402,174],[412,186]],[[600,164],[601,"
    "164],[602,164]],[[801,153],[810,162]],[[1010,162],[1030,162]]],i,j,k;onload=function(){requestAnimationFrame(function(){se"
    "tTimeout(function(){var o=[],r;for(i=0;i<P.length;i++){r=[];for(j=0;j<P[i].length;j++){k=paintedFramePixel(P[i][j][0],P[i]"
    "[j][1]);r.push(k[0]+k[2]+k[4])}o.push(r.join(' '))}fetch('/api/tpt/marks?v='+encodeURIComponent(o.join('|')))},0)})}"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
