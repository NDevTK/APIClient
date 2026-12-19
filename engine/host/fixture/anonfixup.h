/* The anonymous table objects document (`anonfixup`): CSS 2.1 §17.2.1's three stages over generated and text
   members. A float cleared by an `::after` table whose `content` is one collapsible space (the clearfix), and an
   `::before` one above it; white space between two cells under `normal` and under `pre`, which the first stage
   removes; an `::before` row whose only content is a collapsible space; a `display: contents` `::before` whose
   space is a text sequence in a row's own sequence; and an `::before` cell beside an element cell. Each row
   reports a box's border box in the viewport, X_Y_W_H; Chrome for Testing 155.0.8059.84 (paint6 profile) gives
   every value expected. One of test_forced.c's exploring documents (its TF_DOCS table). It ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_ANONFIXUP_H
#define ENGINE_HOST_FIXTURE_ANONFIXUP_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_ANONFIXUP[] =
    "<!doctype html><html><head><style>\nbody{margin:0}\n.cf::before,.cf::after{content:\" \";display:tab"
    "le}\n.cf::after{clear:both}\n.t{display:table;border-spacing:0}\n.c{display:table-cell;padding:0}\n."
    "r{display:table-row}\n.rb::before{content:\" \";display:table-row}\n.rc::before{content:\" \";displa"
    "y:contents}\n.gc::before{content:\"\";display:table-cell;width:13px}\n</style></head><body>\n<div id"
    "=\"cf\" class=\"cf\"><div style=\"float:left;width:30px;height:25px\"></div></div>\n<div id=\"t1\" c"
    "lass=\"t\"> <div id=\"a1\" class=\"c\"><div style=\"width:20px;height:8px\"></div></div>\n <div id=\""
    "a2\" class=\"c\"><div style=\"width:15px;height:6px\"></div></div> </div>\n<div id=\"t2\" class=\"t\""
    " style=\"white-space:pre\"> <div id=\"b1\" class=\"c\"><div style=\"width:20px;height:8px\"></div></"
    "div>\n <div id=\"b2\" class=\"c\"><div style=\"width:15px;height:6px\"></div></div> </div>\n<div id="
    "\"t3\" class=\"t rb\"><div id=\"r3\" class=\"r\"><div id=\"d1\" class=\"c\"><div style=\"width:22px;"
    "height:9px\"></div></div></div></div>\n<div id=\"t4\" class=\"t\"><div id=\"r4\" class=\"r rc\"><div"
    " id=\"e1\" class=\"c\"><div style=\"width:24px;height:7px\"></div></div></div></div>\n<div id=\"t5\""
    " class=\"t gc\"><div id=\"f1\" class=\"c\"><div style=\"width:11px;height:5px\"></div></div></div>\n"
    "<div id=\"z\" style=\"height:4px\"></div>\n<script>function R(k){var r=document.getElementById(k).ge"
    "tBoundingClientRect();return k+'='+r.left+'_'+r.top+'_'+r.width+'_'+r.height;}\nvar Q=['cf','t1','a1"
    "','a2','t2','b1','b2','t3','r3','d1','t4','r4','e1','t5','f1','z'].map(R).join('&');fetch('/api/anon"
    "fixup?'+Q);</script>\n"
    TF_CANVAS_INK
    "</body></html>";

#endif
