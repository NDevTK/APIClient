/* The button layout document (`buttonlayout`): HTML §15.5.3 "Button layout" makes a button establish a formatting
   context for its contents, and Chrome starts a flow-root or inline-block button's content
   max(0, (content box height - content height) / 2) below its top content edge, the half truncated to 1/64 px
   (core/layout/button_layout.h). Cases: inline-block, block, flex, `align-content: start` and `end`, overflowing
   content, padding and border, two blocks, `height: auto`, `min-height`, grid, an absolutely positioned child's
   static position, a float, a 10.015625px child, a block child's top margin, an odd slack, `overflow: hidden`,
   `contain: size` and `contain: layout`, a sibling aligned to the button's baseline with an inline-block control,
   a flex container's baseline, and the "Load profile" button of ui6's click page, whose row is its label's
   offset from the button's top and its height. One of test_forced.c's exploring documents (its TF_DOCS table).
   Each other row is a box's border box in the viewport, WxH@X_Y. Chrome for Testing 155.0.8059.84
   (FONTCONFIG_FILE=paint6-chrome/fonts.conf) gives every value expected; only the label row reads a font.
   It ends with TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_BUTTONLAYOUT_H
#define ENGINE_HOST_FIXTURE_BUTTONLAYOUT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_BUTTONLAYOUT[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>buttonlayout</title><style>"
    "body { margin: 0; }"
    ".c { height: 100px; line-height: 0; font-size: 10px; }"
    "button { margin: 0; padding: 0; border: 0; box-sizing: content-box; font-size: 10px; line-height: 10px; "
    "width: 100px; height: 50px; vertical-align: top; }"
    "i { display: inline-block; width: 20px; height: 10px; vertical-align: top; }"
    "b { display: block; width: 20px; height: 10px; }"
    "#go { display: block; width: 220px; height: 48px; font-size: 18px; line-height: normal; padding: 1px 6px; "
    "box-sizing: border-box; }"
    "</style></head><body>"
    "<div class=\"c\"><button><i id=\"a\"></i></button></div>"
    "<div class=\"c\"><button style=\"display: block\"><i id=\"b\"></i></button></div>"
    "<div class=\"c\"><button style=\"display: flex\"><i id=\"c\"></i></button></div>"
    "<div class=\"c\"><button style=\"align-content: start\"><i id=\"d\"></i></button></div>"
    "<div class=\"c\"><button style=\"align-content: end\"><i id=\"e\"></i></button></div>"
    "<div class=\"c\"><button style=\"height: 20px\"><i id=\"f\" style=\"height: 40px\"></i></button></div>"
    "<div class=\"c\"><button id=\"g\" style=\"padding: 5px; border: 2px solid\"><i id=\"gi\"></i></button></div>"
    "<div class=\"c\"><button><b id=\"h\"></b><b></b></button></div>"
    "<div class=\"c\"><button id=\"i\" style=\"height: auto\"><i id=\"ii\"></i></button></div>"
    "<div class=\"c\"><button style=\"height: auto; min-height: 50px\"><i id=\"j\"></i></button></div>"
    "<div class=\"c\"><button style=\"display: grid\"><i id=\"k\"></i></button></div>"
    "<div class=\"c\"><button style=\"position: relative\"><b id=\"l\" style=\"position: absolute\"></b></button></div>"
    "<div class=\"c\"><button><b id=\"m\" style=\"float: left\"></b></button></div>"
    "<div class=\"c\"><button><i id=\"n\" style=\"height: 10.015625px\"></i></button></div>"
    "<div class=\"c\"><button style=\"display: block\"><b id=\"o\" style=\"margin-top: 10px\"></b></button></div>"
    "<div class=\"c\"><button style=\"height: 51px\"><i id=\"p\"></i></button></div>"
    "<div class=\"c\"><button style=\"overflow: hidden\"><i id=\"q\"></i></button></div>"
    "<div class=\"c\"><button style=\"contain: size\"><i id=\"r\"></i></button></div>"
    "<div class=\"c\"><button style=\"display: block; contain: layout\"><i id=\"s\"></i></button></div>"
    "<div class=\"c\"><button style=\"vertical-align: baseline; line-height: 0\">"
    "<i style=\"vertical-align: baseline\"></i></button><i id=\"t\" style=\"vertical-align: baseline\"></i></div>"
    "<div class=\"c\"><span style=\"display: inline-block; height: 50px; width: 100px; vertical-align: baseline; "
    "line-height: 0\"><i style=\"vertical-align: baseline\"></i></span>"
    "<i id=\"u\" style=\"vertical-align: baseline\"></i></div>"
    "<div class=\"c\" style=\"display: flex; align-items: baseline\"><button style=\"line-height: 0\">"
    "<i style=\"vertical-align: baseline\"></i></button><i id=\"v\" style=\"vertical-align: baseline\"></i></div>"
    "<div class=\"c\"><button id=\"go\">Load profile</button></div>"
    "<script>"
    "function R(i){var r=document.getElementById(i).getBoundingClientRect();"
    "return r.width+'x'+r.height+'@'+r.left+'_'+r.top;}"
    "var go=document.getElementById('go'),rg=document.createRange();rg.selectNodeContents(go);"
    "var lr=rg.getBoundingClientRect();"
    "var q=[];['a','b','c','d','e','f','g','gi','h','i','ii','j','k','l','m','n','o','p','q','r','s','t','u','v']"
    ".forEach(function(k){q.push(k+'='+R(k));});"
    "q.push('z='+(lr.top-go.getBoundingClientRect().top)+'x'+lr.height);"
    "fetch('/api/buttonlayout?'+q.join('&'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
