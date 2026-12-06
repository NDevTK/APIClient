/* The replaced flex item with a percentage cross size (`flexpctratio`): css-flexbox-1 §9.2's arm B and §4.5's
 * transferred size suggestion read the cross size where it is definite, and a percentage is definite where its
 * basis is (css-sizing-3 §2). Each item is a 300x150 canvas (2:1) in a `flex-start` container: a 50% height
 * under a 100px container (`a`) and an `auto` one (`b`, no basis, so its natural size), a calc() height (`c`),
 * a border-box one (`d`), §4.5's automatic minimum under a 50px-wide container (`e`), a percentage `max-height`
 * (`f`) and `min-height` (`g`), and a 50% width in a `column` container (`h`). Each row is the canvas's border
 * box, WxH. Chrome for Testing 155.0.8059.84 (FONTCONFIG_FILE=paint6-chrome/fonts.conf) gives every value
 * expected; no row reads a font. One of test_forced.c's exploring documents (its TF_DOCS table); it ends with
 * TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FLEXPCTRATIO_H
#define ENGINE_HOST_FIXTURE_FLEXPCTRATIO_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FLEXPCTRATIO[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>flexpctratio</title><style>body { margin: 0; } .r { di"
    "splay: flex; align-items: flex-start; width: 400px; } .k { display: flex; flex-direction: column; align-items: f"
    "lex-start; width: 200px; height: 400px; } canvas { display: block; }</style></head><body><div class=\"r\" style="
    "\"height:100px\"><canvas id=\"a\" style=\"height:50%\"></canvas></div><div class=\"r\"><canvas id=\"b\" style=\""
    "height:50%\"></canvas></div><div class=\"r\" style=\"height:100px\"><canvas id=\"c\" style=\"height:calc(50% + 1"
    "0px)\"></canvas></div><div class=\"r\" style=\"height:100px\"><canvas id=\"d\" style=\"height:50%;padding:5px;bo"
    "x-sizing:border-box\"></canvas></div><div class=\"r\" style=\"width:50px;height:100px\"><canvas id=\"e\" style="
    "\"height:50%\"></canvas></div><div class=\"r\" style=\"height:100px\"><canvas id=\"f\" style=\"height:80%;max-he"
    "ight:50%\"></canvas></div><div class=\"r\" style=\"height:100px\"><canvas id=\"g\" style=\"height:20%;min-height"
    ":50%\"></canvas></div><div class=\"k\"><canvas id=\"h\" style=\"width:50%\"></canvas></div><script>var q=[];['a'"
    ",'b','c','d','e','f','g','h'].forEach(function(k){var r=document.getElementById(k).getBoundingClientRect();q.pus"
    "h(k+'='+r.width+'x'+r.height);});fetch('/api/flexpctratio?'+q.join('&'));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
