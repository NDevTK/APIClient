/* The browser chrome document in its editing state (`uichromeedit`): fixture/uichrome.h's markup with a loading
   tab whose title is wider than its tab and an omnibox being edited. The title is four fixed-width inline blocks,
   so its max-content width (400px) needs no glyph advance; it and the spinner both shrink (css-flexbox-1 §9.7),
   the title being a scroll container whose automatic minimum size is zero (§4.5). The editing omnibox gains a
   2px border and holds only its caret, top-aligned in its line. One of test_forced.c's exploring documents (its
   TF_DOCS table). Each row reports a box's border box and its offset in the viewport, WxH@X_Y; Chrome for
   Testing 155.0.8059.84 gives every value expected, none of which reads a font metric. It ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_UICHROMEEDIT_H
#define ENGINE_HOST_FIXTURE_UICHROMEEDIT_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_UICHROMEEDIT[] =
    "<!doctype html><html><head><meta charset=\"utf-8\"><title>APIClient</title><style>"
    "html, body { margin: 0; padding: 0; background: #dee1e6; font-family: sans-serif; font-size: 13px; color: #202124; }"
    "#strip { height: 34px; display: flex; align-items: flex-end; padding-left: 8px; }"
    "#tab { width: 240px; height: 28px; background: #ffffff; border-radius: 8px 8px 0 0; display: flex; align-items: center; padding: 0 10px; }"
    "#tab-title { overflow: hidden; white-space: nowrap; line-height: 10px; }"
    ".glyphs { display: inline-block; width: 100px; height: 10px; vertical-align: top; background: #5f6368; }"
    "#spinner { width: 10px; height: 10px; border-radius: 5px; background: #1a73e8; margin-right: 8px; }"
    "#spinner.idle { background: #9aa0a6; }"
    "#bar { height: 40px; background: #ffffff; display: flex; align-items: center; padding: 0 6px; border-bottom: 1px solid #dadce0; }"
    ".button { width: 32px; height: 32px; line-height: 32px; text-align: center; font-size: 18px; color: #3c4043; }"
    ".button.off { color: #bdc1c6; }"
    "#omnibox { flex-grow: 1; height: 30px; line-height: 30px; margin-left: 6px; padding: 0 14px; background: #f1f3f4; border-radius: 15px; white-space: nowrap; overflow: hidden; }"
    "#omnibox.editing { background: #ffffff; border: 2px solid #1a73e8; line-height: 26px; }"
    "#caret { display: inline-block; width: 1px; height: 16px; vertical-align: top; background: #1a73e8; }"
    "</style></head><body>"
    "<div id=\"strip\"><div id=\"tab\"><div id=\"spinner\"></div><div id=\"tab-title\"><span class=\"glyphs\"></span><span class=\"glyphs\"></span><span class=\"glyphs\"></span><span class=\"glyphs\"></span></div></div></div>"
    "<div id=\"bar\"><div id=\"back\" class=\"button\" data-intent=\"back\">&#x2190;</div><div id=\"forward\" class=\"button off\" data-intent=\"forward\">&#x2192;</div><div id=\"reload\" class=\"button\" data-intent=\"reload\">&#x21BB;</div><div id=\"omnibox\" class=\"editing\" data-intent=\"address\"><span id=\"caret\"></span></div></div>"
    "<script>"
    "function R(i){var r=document.getElementById(i).getBoundingClientRect();"
    "return r.width+'x'+r.height+'@'+r.left+'_'+r.top;}"
    "fetch('/api/uichromeedit?tab='+R('tab')+'&spinner='+R('spinner')+'&title='+R('tab-title')+"
    "'&bar='+R('bar')+'&omnibox='+R('omnibox')+'&caret='+R('caret'));"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
