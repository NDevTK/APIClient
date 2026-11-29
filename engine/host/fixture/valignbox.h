/* The vertical-align keyword document (`valignbox`): css-inline-3 §4.2.2 "Alignment Baseline Type: the
   alignment-baseline longhand"'s `text-top`, `text-bottom` and `middle` for inline boxes and atomic inlines, as
   Chrome applies them: the box's aligned subtree on its line, descendants included, against its parent's ascent,
   descent or x-height. It also covers every enclosing box's strut on a continuation line, a shifted span's own
   rectangle, a line-relative box inside a shifted one, and a declared `alignment-baseline` having no effect. One
   of test_forced.c's exploring documents (its TF_DOCS table). Each `d` row is a line's height and each other row
   a box's border box height and its offset from a reference box's top, H_Y. Chrome for Testing 155.0.8059.84
   gives every value expected; the `middle` rows are ones whose numbers this engine's assumed x-height does not
   move. It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_VALIGNBOX_H
#define ENGINE_HOST_FIXTURE_VALIGNBOX_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_VALIGNBOX[] =
    "<!doctype html><html>"
    "<body style=\"margin:0;font:16px/20px serif\">"
    "<div id=d1><span>x</span><span id=a1 style=\"vertical-align:text-top;font-size:32px;line-height:40px;\">X</span></div>"
    "<div id=d2><span>x</span><span id=a2 style=\"vertical-align:text-bottom;font-size:32px;line-height:40px;\">X</span></div>"
    "<div id=d3><span>x</span><span id=a3 style=\"vertical-align:middle;font-size:32px;line-height:40px;\">X</span></div>"
    "<div id=d4>x<span id=a4 style=\"vertical-align:text-top\">y<span style=\"display:inline-block;width:5px;height:50px\"></span></span></div>"
    "<div id=d5>x<span id=a5 style=\"vertical-align:text-bottom\">y<span style=\"display:inline-block;width:5px;height:50px\"></span></span></div>"
    "<div id=d6>x<span id=a6 style=\"vertical-align:middle\">y<span style=\"display:inline-block;width:5px;height:50px\"></span></span></div>"
    "<div id=d7>x<span id=a7 style=\"display:inline-block;width:5px;vertical-align:text-top;height:50px\"></span></div>"
    "<div id=d8>x<span id=a8 style=\"display:inline-block;width:5px;vertical-align:text-bottom;height:50px\"></span></div>"
    "<div id=d9>x<span id=a9 style=\"vertical-align:middle;font-size:32px;line-height:40px;\">y<span id=b9 style=\"vertical-align:text-top;font-size:10px;line-height:12px;\">z</span></span></div>"
    "<div id=d10>x<span id=a10 style=\"alignment-baseline:central;font-size:32px;line-height:40px;\">y</span></div>"
    "<div id=d11>x<span style=\"font-size:32px;line-height:40px;\">y<span id=a11 style=\"vertical-align:text-top;font-size:10px;line-height:12px;\">z</span></span></div>"
    "<div id=d12>x<span style=\"font-size:32px;line-height:40px;\">y<span id=a12 style=\"vertical-align:text-bottom;font-size:10px;line-height:12px;\">z</span></span></div>"
    "<div id=d13>x<span id=a13 style=\"vertical-align:text-top;font-size:32px;line-height:40px;padding:3px;border:2px solid;margin:4px\">X</span></div>"
    "<div id=d14>x<img id=a14 style=\"vertical-align:text-bottom;width:5px;height:30px;margin:2px 0 6px\"></div>"
    "<div id=d15>x<span id=a15 style=\"vertical-align:text-top;line-height:0\">y</span></div>"
    "<div id=d16>x<span id=a16 style=\"vertical-align:text-top;font-size:32px;line-height:40px;\">X<span style=\"vertical-align:-10px;font-size:10px;line-height:12px;\">z</span></span></div>"
    "<div id=d17>x<span id=a17 style=\"vertical-align:text-bottom\"><span id=b17 style=\"vertical-align:10px\">y</span></span></div>"
    "<div id=d18>x<span id=a18 style=\"vertical-align:middle;font-size:24px;line-height:30px\"><span id=b18 style=\"display:inline-block;width:5px;vertical-align:text-top;height:40px\"></span></span></div>"
    "<div id=d19>x<span id=a19 style=\"vertical-align:text-top\"><span id=b19 style=\"display:inline-block;width:5px;vertical-align:top;height:60px\"></span></span></div>"
    "<div id=d20>x<span id=a20 style=\"vertical-align:text-bottom\"></span></div>"
    "<div id=d21>x<span style=\"line-height:40px\"><span style=\"line-height:12px\">a<br>b<br>c</span></span></div>"
    "<div id=d22>x<span id=a22 style=\"vertical-align:5px\">y</span></div>"
    "<div id=d23>x<span id=a23 style=\"display:inline-block;width:5px;vertical-align:middle;height:30px;margin:3px 0 7px\"></span></div>"
    "<div id=d24>x<span id=a24 style=\"vertical-align:text-top;font-size:32px;line-height:40px;\">y<br>z</span></div>"
    "<div id=d25 style=\"width:60px\">x<span id=a25 style=\"vertical-align:text-top\">y<span style=\"display:inline-block;width:5px;width:50px;height:50px\"></span> z</span></div>"
    "<script>"
    "function E(i){return document.getElementById(i).getBoundingClientRect();}function H(i){return E(i).height;}function T(i,r){var a=E(i);return a.height+'_'+(a.top-E(r).top);}var q='d1='+H('d1')+'&'+'a1='+T('a1','d1')+'&'+'d2='+H('d2')+'&'+'a2='+T('a2','d2')+'&'+'d3='+H('d3')+'&'+'a3='+T('a3','d3')+'&'+'d4='+H('d4')+'&'+'a4='+T('a4','d4')+'&'+'d5='+H('d5')+'&'+'a5='+T('a5','d5')+'&'+'d6='+H('d6')+'&'+'a6='+T('a6','d6')+'&'+'d7='+H('d7')+'&'+'a7='+T('a7','d7')+'&'+'d8='+H('d8')+'&'+'a8='+T('a8','d8')+'&'+'d9='+H('d9')+'&'+'a9='+T('a9','d9')+'&'+'b9='+T('b9','a9')+'&'+'d10='+H('d10')+'&'+'a10='+T('a10','d10')+'&'+'d11='+H('d11')+'&'+'a11='+T('a11','d11')+'&'+'d12='+H('d12')+'&'+'a12='+T('a12','d12')+'&'+'d13='+H('d13')+'&'+'a13='+T('a13','d13')+'&'+'d14='+H('d14')+'&'+'a14='+T('a14','d14')+'&'+'d15='+H('d15')+'&'+'a15='+T('a15','d15')+'&'+'d16='+H('d16')+'&'+'a16='+T('a16','d16')+'&'+'d17='+H('d17')+'&'+'a17='+T('a17','d17')+'&'+'b17='+T('b17','d17')+'&'+'d18='+H('d18')+'&'+'a18='+T('a18','d18')+'&'+'b18='+T('b18','d18')+'&'+'d19='+H('d19')+'&'+'a19='+T('a19','d19')+'&'+'b19='+T('b19','d19')+'&'+'d20='+H('d20')+'&'+'a20='+T('a20','d20')+'&'+'d21='+H('d21')+'&'+'d22='+H('d22')+'&'+'a22='+T('a22','d22')+'&'+'d23='+H('d23')+'&'+'a23='+T('a23','d23')+'&'+'d24='+H('d24')+'&'+'a24='+T('a24','d24')+'&'+'d25='+H('d25')+'&'+'a25='+T('a25','d25');"
    "fetch('/api/valignbox?'+q);"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
