/* The drop-down box document (`menulist`): selects that are drop-down boxes, each between two letters of a
   paragraph, sized and placed by Blink's MenuListIntrinsicInlineSize and BlockSize and their inner element's
   baseline. Chrome for Testing 155.0.8059.84 (FONTCONFIG_FILE=paint6-chrome/fonts.conf; paint12-chrome/
   select-chrome155.txt in the lane scratchpad, over paint7-pages/paint12-select.html) reads each as width x
   height and its baseline below its top: two options, the wider "longer option text", 125x19 at 14; none 22x19;
   "W" 35x19; `appearance: none` 24x17 at 13; 24px 61x31 at 24; an option in an optgroup 59x19; a `label`
   attribute 112x19; collapsed whitespace 41x19; `line-height: 30px` 44x19 at 14, and with `appearance: none`
   24x32 at 20; `multiple size=1` 83x19. The document fetches /api/menulist with `m`, the eleven readings in
   that order, after a frame. One of test_forced.c's exploring documents (its TF_DOCS table). It ends with
   TF_CANVAS_INK, which test_forced.c defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_MENULIST_H
#define ENGINE_HOST_FIXTURE_MENULIST_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_MENULIST[] =
    "<!doctype html><html><head><style>"
    "body { margin: 0; padding: 10px; font-family: sans-serif; font-size: 16px }"
    ".bl { display: inline-block; width: 1px; height: 0 }"
    "</style></head><body>"
    "<p>H<select><option>a</option><option>longer option text</option></select><span class=\"bl\"></span>x</p>"
    "<p>H<select></select><span class=\"bl\"></span>x</p>"
    "<p>H<select><option>W</option></select><span class=\"bl\"></span>x</p>"
    "<p>H<select style=\"appearance: none\"><option>abc</option></select><span class=\"bl\"></span>x</p>"
    "<p>H<select style=\"font-size: 24px\"><option>abc</option></select><span class=\"bl\"></span>x</p>"
    "<p>H<select><optgroup label=\"g\"><option>abc</option></optgroup></select><span class=\"bl\"></span>x</p>"
    "<p>H<select><option label=\"wide label here\">a</option><option label=\"\">abcdef</option></select>"
    "<span class=\"bl\"></span>x</p>"
    "<p>H<select><option>  a\n   b  </option></select><span class=\"bl\"></span>x</p>"
    "<p>H<select style=\"line-height: 30px\"><option>abc</option></select><span class=\"bl\"></span>x</p>"
    "<p>H<select style=\"line-height: 30px; appearance: none\"><option>abc</option></select>"
    "<span class=\"bl\"></span>x</p>"
    "<p>H<select size=\"1\" multiple><option>abc</option></select><span class=\"bl\"></span>x</p>"
    "<script>"
    "requestAnimationFrame(function () {"
    "  setTimeout(function () {"
    "    var s = document.getElementsByTagName('select'), b = document.getElementsByClassName('bl'), m = [];"
    "    for (var i = 0; i < s.length; i++) {"
    "      var r = s[i].getBoundingClientRect();"
    "      m.push(r.width + 'x' + r.height + '@' + (b[i].getBoundingClientRect().top - r.top));"
    "    }"
    "    fetch('/api/menulist?m=' + m.join(','));"
    "  }, 0);"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
