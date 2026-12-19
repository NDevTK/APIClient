/* The anonymous cell document (`anoncell`): CSS 2.1 §17.2.1's anonymous 'table-cell' box around text a table
   part did not wrap, laid out as one inline formatting context over its range. Text directly in a table (`t1`);
   text either side of an element cell in a row (`t2`); text wrapped at a declared table width (`t3`); text in a
   row group (`t4`); an anonymous cell's first-line baseline aligned with an element cell's under two
   `line-height`s (`t5`); and anonymous rows either side of an element row under `border-spacing` (`t6`). Each
   row reports a box's border box in the viewport, X_Y_W_H; Chrome for Testing 155.0.8059.84 (paint6 profile)
   gives every value expected. One of test_forced.c's exploring documents (its TF_DOCS table). It ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ANONCELL_H
#define ENGINE_HOST_FIXTURE_ANONCELL_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ANONCELL[] =
    "<!doctype html><html><head><style>\nbody{margin:0;font:10px/20px sans-serif}\n.t{display:table;borde"
    "r-spacing:0}\n.r{display:table-row}\n.c{display:table-cell;padding:0}\n.g{display:table-row-group}\n"
    "</style></head><body>\n<div id=\"t1\" class=\"t\">abc def</div>\n<div id=\"t2\" class=\"t\"><div id="
    "\"r2\" class=\"r\">ab<div id=\"c2\" class=\"c\">x</div>cd</div></div>\n<div id=\"t3\" class=\"t\" st"
    "yle=\"width:20px\">aa bb cc</div>\n<div id=\"t4\" class=\"t\"><div id=\"g4\" class=\"g\">abc</div></"
    "div>\n<div id=\"t5\" class=\"t\"><div id=\"r5\" class=\"r\" style=\"line-height:40px\">ab<div id=\"c"
    "5\" class=\"c\" style=\"line-height:20px\">x</div></div></div>\n<div id=\"t6\" class=\"t\" style=\"b"
    "order-spacing:3px 2px\">ab<div id=\"r6\" class=\"r\"><div id=\"c6\" class=\"c\">x</div></div>cd</div"
    ">\n<div id=\"z\" style=\"height:4px\"></div>\n<script>function R(k){var r=document.getElementById(k)"
    ".getBoundingClientRect();return k+'='+r.left+'_'+r.top+'_'+r.width+'_'+r.height;}\nvar Q=['t1','t2',"
    "'r2','c2','t3','t4','g4','t5','r5','c5','t6','r6','c6','z'].map(R).join('&');fetch('/api/anoncell?'+"
    "Q);</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
