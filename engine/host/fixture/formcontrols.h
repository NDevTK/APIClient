/* The form controls document (`formcontrols`): form controls laid out and painted with Chrome 155's UA rows and
   Blink's control sizes, beside the four 3-D border styles. Every expected value is Chrome for Testing
   155.0.8059.84's (FONTCONFIG_FILE=paint6-chrome/fonts.conf; lane scratchpad paint10-chrome/forms-chrome155.png,
   types-chrome155.txt, paint11-chrome/tick-chrome155.txt, paint12-chrome/pcth- and meter-chrome155.txt). The
   document fetches /api/formcontrols after a frame with `f`, a default field's size (185x21), `b`, a button's
   (64.17x21), `dy`, the field's top less the button's (0), `t`, a checkbox's and a radio's sizes, their tops in
   their paragraph and its height, `a`, the computed `appearance` of a checkbox and of a radio styled
   `-webkit-appearance: none` and the sizes of two styled `appearance: none`, `x`, two textareas' sizes, the
   first's `overflow-y` and its top in its paragraph, `p`, four fields with `line-height: 30px` (`height` 50%,
   calc(50% + 4px), auto, min-content) as width x height @ baseline, and `g`, a meter, a progress and a 24px
   meter as width x height @ top in their paragraph / its height. The probe table states each value. One of
   test_forced.c's exploring documents (its TF_DOCS table). It ends with TF_CANVAS_INK, which test_forced.c
   defines before including it. */
#ifndef ENGINE_HOST_FIXTURE_FORMCONTROLS_H
#define ENGINE_HOST_FIXTURE_FORMCONTROLS_H
#ifndef TF_CANVAS_INK
#error "a fixture document is included before TF_CANVAS_INK, the page ink every document ends with"
#endif

static const char HTML_FORMCONTROLS[] =
    "<!doctype html><html><head><style>"
    "body { margin: 0; padding: 10px; font-family: sans-serif; font-size: 16px }"
    ".b { display: inline-block; width: 20px; height: 20px; border: 4px #767676 }"
    ".bl { display: inline-block; width: 1px; height: 0 }"
    "</style></head><body>"
    "<p>H <button id=\"btn\">a button</button> <input id=\"inp\" value=\"an input\"></p>"
    "<p><span class=\"b\" style=\"border-style: groove\"></span><span class=\"b\" style=\"border-style: ridge\"></span>"
    "<span class=\"b\" style=\"border-style: inset\"></span><span class=\"b\" style=\"border-style: outset\"></span></p>"
    "<p id=\"tp\">H<input id=\"cb\" type=\"checkbox\"><input id=\"rb\" type=\"radio\">x</p>"
    "<p>H<input id=\"cn\" type=\"checkbox\" style=\"appearance: none\">"
    "<input id=\"rn\" type=\"radio\" style=\"-webkit-appearance: none\">x</p>"
    "<p id=\"xp\">H<textarea id=\"xa\"></textarea><textarea id=\"xb\" cols=\"10\" rows=\"3\" "
    "style=\"overflow: hidden\"></textarea>x</p>"
    "<p>H<input class=\"ph\" style=\"height: 50%; line-height: 30px\"><span class=\"bl\"></span>x</p>"
    "<p>H<input class=\"ph\" style=\"height: calc(50% + 4px); line-height: 30px\"><span class=\"bl\"></span>x</p>"
    "<p>H<input class=\"ph\" style=\"line-height: 30px\"><span class=\"bl\"></span>x</p>"
    "<p>H<input class=\"ph\" style=\"height: min-content; line-height: 30px\"><span class=\"bl\"></span>x</p>"
    "<p class=\"mp\">H<meter class=\"mg\" value=\"0.5\"></meter>x</p>"
    "<p class=\"mp\">H<progress class=\"mg\" value=\"0.5\"></progress>x</p>"
    "<p class=\"mp\" style=\"font-size: 24px\">H<meter class=\"mg\" value=\"0.5\"></meter>x</p>"
    "<script>"
    "function ap(id) { return getComputedStyle(document.getElementById(id)).appearance; }"
    "function ph() {"
    "  var e = document.getElementsByClassName('ph'), b = document.getElementsByClassName('bl'), m = [];"
    "  for (var i = 0; i < e.length; i++) {"
    "    var r = e[i].getBoundingClientRect();"
    "    m.push(r.width + 'x' + r.height + '@' + (b[i].getBoundingClientRect().top - r.top));"
    "  }"
    "  return m.join(',');"
    "}"
    "function mg() {"
    "  var e = document.getElementsByClassName('mg'), p = document.getElementsByClassName('mp'), m = [];"
    "  for (var i = 0; i < e.length; i++) {"
    "    var r = e[i].getBoundingClientRect(), q = p[i].getBoundingClientRect();"
    "    m.push(r.width + 'x' + r.height + '@' + (r.top - q.top) + '/' + q.height);"
    "  }"
    "  return m.join(',');"
    "}"
    "function sz(id) { var q = document.getElementById(id).getBoundingClientRect(); return q.width + 'x' + q.height; }"
    "requestAnimationFrame(function () {"
    "  setTimeout(function () {"
    "    var f = document.getElementById('inp').getBoundingClientRect();"
    "    var b = document.getElementById('btn').getBoundingClientRect();"
    "    var p = document.getElementById('tp').getBoundingClientRect();"
    "    var c = document.getElementById('cb').getBoundingClientRect();"
    "    var r = document.getElementById('rb').getBoundingClientRect();"
    "    fetch('/api/formcontrols?f=' + f.width + 'x' + f.height + '&b=' + b.width.toFixed(2) + 'x' + b.height +"
    "          '&dy=' + (f.top - b.top) + '&t=' + c.width + 'x' + c.height + ',' + r.width + 'x' + r.height + ',' +"
    "          (c.top - p.top) + ',' + (r.top - p.top) + ',' + p.height + '&a=' + ap('cb') + ',' + ap('rn') + ',' +"
    "          sz('cn') + ',' + sz('rn') + '&x=' + sz('xa') + ',' + sz('xb') + ',' +"
    "          getComputedStyle(document.getElementById('xa')).overflowY + ',' +"
    "          (document.getElementById('xa').getBoundingClientRect().top -"
    "           document.getElementById('xp').getBoundingClientRect().top) + '&p=' + ph() + '&g=' + mg());"
    "  }, 0);"
    "});"
    "</script>"
    TF_CANVAS_INK
    "</body></html>";

#endif
