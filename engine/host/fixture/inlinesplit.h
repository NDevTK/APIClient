/* The split inline box document (`inlinesplit`): CSS 2.2 §9.2.1.1 "Anonymous block boxes" breaks an inline box
   around a block-level box "(and any block-level siblings that are consecutive or separated only by collapsible
   whitespace and/or out-of-flow elements), splitting the inline box into two boxes (even if either side is
   empty)". Each span below holds two consecutive `div`s, so it has a fragment before them and one after them and
   none between, and CSSOM View §6's getClientRects() reads its fragments (core/layout/line_box.c). Chrome
   155.0.8059.84 puts the first fragment at its container's top and the last one 36px below it (two 18px lines)
   where the span holds nothing else, and 54px below where it holds a line of text before them; it also reports
   the blocks between as a third rectangle, which this engine does not, so the rows read the first and last. It
   ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_INLINESPLIT_H
#define ENGINE_HOST_FIXTURE_INLINESPLIT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_INLINESPLIT[] =
    "<!doctype html><html><body style=\"margin:0\">"
    "<div id=c1><span id=s1><div>1</div><div>2</div></span></div>"
    "<div id=c2><span id=s2>a<div>1</div><div>2</div>b</span></div>"
    "<div id=c3><span id=s3>a<div>1</div> <div>2</div>b</span></div>"
    "<script>"
    "var q=[];[1,2,3].forEach(function(i){"
    "var r=document.getElementById('s'+i).getClientRects(),"
    "t=document.getElementById('c'+i).getBoundingClientRect().top;"
    "q.push('f'+i+'='+Math.round(r[0].top-t)+'&l'+i+'='+Math.round(r[r.length-1].top-t));});"
    "fetch('/api/inlinesplit?'+q.join('&'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
