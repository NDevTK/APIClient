/* The text whose flat-tree parent generates no box (`textcontents`): css-cascade-5 §7.2 gives a text node its
 * flat-tree parent's computed values, and where css-display-3 §2.5 splices that parent out of the box tree (a
 * `contents` element, or a slot) Chrome wraps the text in an anonymous inline box with the parent's inherited
 * style: its `line-height` raises the line (`a`, `e`, `h`, the innermost of two in `j`), its `vertical-align`
 * moves nothing (`b`), its `white-space` keeps a newline (`c`, `i`), and a smaller one leaves the root strut
 * (`f`). `g` is a shadow root's own text, styled by the host. Each row is the block's height. Chrome for Testing
 * 155.0.8059.84 (FONTCONFIG_FILE=paint6-chrome/fonts.conf) gives every value expected; a 10px font fits every
 * line height, so no row depends on its metrics. One of test_forced.c's exploring documents (its TF_DOCS
 * table); it ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_TEXTCONTENTS_H
#define ENGINE_HOST_FIXTURE_TEXTCONTENTS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_TEXTCONTENTS[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>textcontents</title><style>body { margin: 0; font: 10p"
    "x/20px sans-serif; } div { width: 300px; }</style></head><body><div id=\"a\"><span style=\"display:contents;line"
    "-height:50px\">x</span></div><div id=\"b\"><span style=\"display:contents;line-height:50px;vertical-align:20px\""
    ">x</span></div><div id=\"c\"><span style=\"display:contents;white-space:pre\">a\nb</span></div><div id=\"e\"><sp"
    "an style=\"display:contents;line-height:50px\">x<i style=\"line-height:20px\">y</i>z</span></div><div id=\"f\">w"
    "<span style=\"display:contents;line-height:5px\">x</span></div><div id=\"g\" style=\"line-height:30px\"></div><d"
    "iv id=\"h\">x</div><div id=\"i\">a\nb</div><div id=\"j\"><b style=\"display:contents\"><span style=\"display:con"
    "tents;line-height:40px\">x</span></b></div><script>document.getElementById('g').attachShadow({mode:'open'}).inne"
    "rHTML='x';document.getElementById('h').attachShadow({mode:'open'}).innerHTML='<slot style=\"line-height:50px\"><"
    "/slot>';document.getElementById('i').attachShadow({mode:'open'}).innerHTML='<slot style=\"white-space:pre\"></sl"
    "ot>';var q=[];['a','b','c','e','f','g','h','i','j'].forEach(function(k){q.push(k+'='+document.getElementById(k)."
    "getBoundingClientRect().height);});fetch('/api/textcontents?'+q.join('&'));</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
